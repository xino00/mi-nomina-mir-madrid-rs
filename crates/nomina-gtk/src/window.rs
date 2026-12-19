use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita as adw;
use nomina_core::format::format_grade_text;
use nomina_core::receipt::ReceiptInput;
use nomina_core::state::{load_state, save_state, AppState};
use nomina_core::{calculate, validate};

use crate::monthly_panel::{build_monthly_panel, MonthlyWidgets};
use crate::profile_panel::{build_profile_panel, ProfileWidgets};
use crate::receipt_panel::{
    build_receipt_panel, build_sources_section, ReceiptWidgets, SourcesWidgets,
};

pub struct SharedContext {
    pub state: RefCell<AppState>,
    pub storage_error: Cell<bool>,
    pub updating: Cell<bool>,
    pub document_mode: Cell<bool>,
    pub last_special_worked: RefCell<Option<String>>,
    pub last_receipt_text: RefCell<String>,
    pub toast_overlay: adw::ToastOverlay,
    pub window: adw::ApplicationWindow,
    pub profile: RefCell<Option<ProfileWidgets>>,
    pub monthly: RefCell<Option<MonthlyWidgets>>,
    pub receipt: RefCell<Option<ReceiptWidgets>>,
    pub sources: RefCell<Option<SourcesWidgets>>,
    pub storage_label: gtk4::Label,
}

impl SharedContext {
    pub fn show_toast(&self, msg: &str) {
        self.toast_overlay.add_toast(adw::Toast::new(msg));
    }

    pub fn document_input(&self) -> ReceiptInput {
        let m_ref = self.monthly.borrow();
        let Some(m) = m_ref.as_ref() else {
            return ReceiptInput::default();
        };
        m.read_document_input()
    }

    pub fn refresh(self: &Rc<Self>, persist: bool) {
        if self.updating.get() {
            return;
        }
        self.updating.set(true);

        let from_document = self.document_mode.get();
        if let Some(p) = self.profile.borrow().as_ref() {
            p.expander.set_visible(!from_document);
        }
        self.storage_label.set_visible(!from_document);
        if let Some(s) = self.sources.borrow().as_ref() {
            s.root.set_visible(!from_document);
        }
        if let Some(m) = self.monthly.borrow().as_ref() {
            m.estimate_box.set_visible(!from_document);
            m.document_box.set_visible(from_document);
        }

        if from_document {
            let input = self.document_input();
            if let Some(r) = self.receipt.borrow().as_ref() {
                let text = r.render_document(&input);
                *self.last_receipt_text.borrow_mut() = text;
            }
            self.updating.set(false);
            return;
        }

        let state = self.state.borrow().clone();
        let valid_errors = validate(&state);
        if persist && valid_errors.is_empty() {
            match save_state(&state) {
                Ok(()) => {
                    self.storage_error.set(false);
                    self.storage_label
                        .set_text("Guardado solo en este equipo (XDG). Sin historial anual.");
                }
                Err(_) => {
                    self.storage_label
                        .set_text("No se pudo guardar en disco. El cálculo funciona en memoria.");
                }
            }
        }
        if self.storage_error.get() {
            self.storage_label.set_text(
                "No se pudo recuperar la configuración anterior. Revisa los datos antes de guardar.",
            );
        }

        let result = calculate(&state);

        if let Some(p) = self.profile.borrow().as_ref() {
            let summary = if state.configured {
                format!(
                    "{}, situación fiscal {}",
                    format_grade_text(&state),
                    state.profile.situation
                )
            } else {
                "Empieza aquí".to_string()
            };
            p.summary_label.set_text(&summary);
            p.sync(&state);
        }

        if let Some(m) = self.monthly.borrow().as_ref() {
            m.sync(&state, &mut self.last_special_worked.borrow_mut());
        }

        if let Some(r) = self.receipt.borrow().as_ref() {
            let text = r.render_estimate(&state, &result);
            *self.last_receipt_text.borrow_mut() = text;
        }

        if let Some(s) = self.sources.borrow().as_ref() {
            s.update_warnings(&result.warnings);
        }

        self.updating.set(false);
    }
}

pub fn build_window(app: &adw::Application) {
    let loaded = load_state();
    let toast_overlay = adw::ToastOverlay::new();

    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new("Mi nómina MIR Madrid", "Nativo Linux · 2026–2027");
    header.set_title_widget(Some(&title));

    let copy_btn = gtk4::Button::from_icon_name("edit-copy-symbolic");
    copy_btn.set_tooltip_text(Some("Copiar resumen del recibo"));
    header.pack_end(&copy_btn);

    let theme_btn = gtk4::Button::from_icon_name("weather-clear-night-symbolic");
    theme_btn.set_tooltip_text(Some("Cambiar tema: sistema / claro / oscuro"));
    header.pack_end(&theme_btn);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&toast_overlay));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Mi nómina MIR Madrid")
        .default_width(1180)
        .default_height(840)
        .content(&toolbar)
        .build();
    window.set_size_request(420, 560);

    let storage_label = gtk4::Label::new(Some(
        "Tus datos se guardan solo en este equipo (XDG). Sin envíos de red.",
    ));
    storage_label.set_xalign(0.0);
    storage_label.set_wrap(true);
    storage_label.add_css_class("status-banner");

    let ctx = Rc::new(SharedContext {
        state: RefCell::new(loaded.state),
        storage_error: Cell::new(loaded.error),
        updating: Cell::new(false),
        document_mode: Cell::new(false),
        last_special_worked: RefCell::new(None),
        last_receipt_text: RefCell::new(String::new()),
        toast_overlay: toast_overlay.clone(),
        window: window.clone(),
        profile: RefCell::new(None),
        monthly: RefCell::new(None),
        receipt: RefCell::new(None),
        sources: RefCell::new(None),
        storage_label: storage_label.clone(),
    });

    // Botón de tema: sistema → claro → oscuro
    let theme_step = Cell::new(0u8);
    theme_btn.connect_clicked(move |btn| {
        let next = (theme_step.get() + 1) % 3;
        theme_step.set(next);
        let style_mgr = adw::StyleManager::default();
        match next {
            0 => {
                style_mgr.set_color_scheme(adw::ColorScheme::Default);
                btn.set_tooltip_text(Some("Tema: sistema (clic para claro)"));
            }
            1 => {
                style_mgr.set_color_scheme(adw::ColorScheme::ForceLight);
                btn.set_tooltip_text(Some("Tema: claro (clic para oscuro)"));
            }
            _ => {
                style_mgr.set_color_scheme(adw::ColorScheme::ForceDark);
                btn.set_tooltip_text(Some("Tema: oscuro (clic para sistema)"));
            }
        }
    });

    // Copiar resumen al portapapeles
    let ctx_copy = Rc::clone(&ctx);
    copy_btn.connect_clicked(move |_| {
        let text = ctx_copy.last_receipt_text.borrow().clone();
        if text.is_empty() {
            ctx_copy.show_toast("Completa el cálculo antes de copiar.");
            return;
        }
        if let Some(display) = gtk4::gdk::Display::default() {
            display.clipboard().set_text(&text);
            ctx_copy.show_toast("Resumen del recibo copiado al portapapeles.");
        }
    });

    // Contenido principal desplazable
    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 18);
    outer.set_margin_top(18);
    outer.set_margin_bottom(28);
    outer.set_margin_start(20);
    outer.set_margin_end(20);

    let clamp = adw::Clamp::new();
    clamp.set_maximum_size(1160);
    clamp.set_child(Some(&outer));
    scroll.set_child(Some(&clamp));
    toast_overlay.set_child(Some(&scroll));

    let profile_widgets = build_profile_panel(&ctx);
    let monthly_widgets = build_monthly_panel(&ctx);
    let receipt_widgets = build_receipt_panel();
    let sources_widgets = build_sources_section();

    outer.append(&profile_widgets.expander);
    outer.append(&storage_label);

    let workspace = gtk4::Box::new(gtk4::Orientation::Horizontal, 28);
    workspace.set_homogeneous(false);
    monthly_widgets.root.set_hexpand(true);
    receipt_widgets.root.set_width_request(380);
    receipt_widgets.root.set_hexpand(false);
    receipt_widgets.root.set_valign(gtk4::Align::Start);

    workspace.append(&monthly_widgets.root);
    workspace.append(&receipt_widgets.root);
    outer.append(&workspace);
    outer.append(&sources_widgets.root);

    *ctx.profile.borrow_mut() = Some(profile_widgets);
    *ctx.monthly.borrow_mut() = Some(monthly_widgets);
    *ctx.receipt.borrow_mut() = Some(receipt_widgets);
    *ctx.sources.borrow_mut() = Some(sources_widgets);

    let initial_state = ctx.state.borrow().clone();
    ctx.updating.set(true);
    if let Some(p) = ctx.profile.borrow().as_ref() {
        p.fill_initial(&initial_state);
    }
    if let Some(m) = ctx.monthly.borrow().as_ref() {
        m.fill_initial(&initial_state);
    }
    ctx.updating.set(false);

    ctx.refresh(false);
    window.present();
}
