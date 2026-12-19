use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use nomina_core::engine::{days_in_year_month, grade_on, valid_date, validate};
use nomina_core::state::{clear_state, default_state, AppState};

use crate::helpers::{
    format_opt_num, hsep, labeled_box, make_nullable_field, parse_entry,
    set_entry_text_if_unfocused, update_badge, NullableField,
};
use crate::window::SharedContext;

pub struct ProfileWidgets {
    pub expander: gtk4::Expander,
    pub summary_label: gtk4::Label,
    pub anchor_grade: gtk4::DropDown,
    pub anchor_date: gtk4::Entry,
    pub grade_entries: [gtk4::Entry; 5],
    pub situation: gtk4::DropDown,
    pub supported: gtk4::CheckButton,
    pub forecast_entries: [gtk4::Entry; 6],
    pub forecast_gross_ov: NullableField,
    pub forecast_ss_ov: NullableField,
    pub accum_enabled: gtk4::CheckButton,
    pub accum_box: gtk4::Box,
    pub accum_year: gtk4::DropDown,
    pub accum_gross: gtk4::Entry,
    pub accum_withheld: gtk4::Entry,
    pub end_date: gtk4::Entry,
    pub unemployment: gtk4::DropDown,
}

impl ProfileWidgets {
    pub fn fill_initial(&self, state: &AppState) {
        let g = grade_on(&format!("{}-01", state.month), &state.profile).max(1) as u32;
        self.anchor_grade.set_selected(g - 1);
        self.anchor_date
            .set_text(&state.profile.grade_dates[(g - 1) as usize]);
        for (i, entry) in self.grade_entries.iter().enumerate() {
            entry.set_text(&state.profile.grade_dates[i]);
        }
        self.situation
            .set_selected(if state.profile.situation == "2" { 1 } else { 0 });
        self.supported.set_active(state.profile.supported);
        let f = &state.profile.forecast;
        let vals = [
            f.labour,
            f.holiday,
            f.located_labour,
            f.located_holiday,
            f.special_gross,
            f.other_gross,
        ];
        for (entry, val) in self.forecast_entries.iter().zip(vals) {
            entry.set_text(&format_opt_num(Some(val)));
        }
        self.forecast_gross_ov
            .entry
            .set_text(&format_opt_num(f.gross_override));
        self.forecast_ss_ov
            .entry
            .set_text(&format_opt_num(f.ss_override));
        self.accum_enabled
            .set_active(state.profile.accumulated.enabled);
        self.accum_year
            .set_selected(if state.profile.accumulated.year == 2027 {
                1
            } else {
                0
            });
        self.accum_gross
            .set_text(&format_opt_num(Some(state.profile.accumulated.gross)));
        self.accum_withheld
            .set_text(&format_opt_num(Some(state.profile.accumulated.withheld)));
        self.end_date.set_text(&state.profile.end_date);
        self.unemployment
            .set_selected(if state.profile.unemployment_rate == 1.55 {
                1
            } else {
                0
            });
        self.expander.set_expanded(!state.configured);
    }

    pub fn sync(&self, state: &AppState) {
        self.accum_box
            .set_visible(state.profile.accumulated.enabled);
        update_badge(
            &self.forecast_gross_ov.badge,
            state.profile.forecast.gross_override.is_some(),
        );
        update_badge(
            &self.forecast_ss_ov.badge,
            state.profile.forecast.ss_override.is_some(),
        );
        for (i, entry) in self.grade_entries.iter().enumerate() {
            set_entry_text_if_unfocused(entry, &state.profile.grade_dates[i]);
        }
    }
}

pub fn build_profile_panel(ctx: &Rc<SharedContext>) -> ProfileWidgets {
    let header_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    let title = gtk4::Label::new(Some("Tu configuración"));
    title.add_css_class("heading");
    let summary_label = gtk4::Label::new(Some("Empieza aquí"));
    summary_label.add_css_class("muted");
    header_box.append(&title);
    header_box.append(&summary_label);

    let expander = gtk4::Expander::new(None);
    expander.set_label_widget(Some(&header_box));
    expander.add_css_class("section-card");

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
    body.set_margin_top(12);
    expander.set_child(Some(&body));

    let lead = gtk4::Label::new(Some(
        "Indica tu curso y la fecha en que empezó (AAAA-MM-DD). Las demás fechas se proponen solas; revisa que coincidan con las reales.",
    ));
    lead.set_xalign(0.0);
    lead.set_wrap(true);
    lead.add_css_class("muted");
    body.append(&lead);

    let anchor_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    let anchor_grade = gtk4::DropDown::from_strings(&["R1", "R2", "R3", "R4", "R5"]);
    let anchor_date = gtk4::Entry::new();
    anchor_date.set_placeholder_text(Some("2026-01-01"));
    anchor_date.set_hexpand(true);
    let suggest_btn = gtk4::Button::with_label("Proponer fechas de curso");
    suggest_btn.set_valign(gtk4::Align::End);
    anchor_row.append(&labeled_box("Curso de referencia", &anchor_grade));
    anchor_row.append(&labeled_box("Fecha de inicio", &anchor_date));
    anchor_row.append(&suggest_btn);
    body.append(&anchor_row);

    let grades_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    grades_row.set_homogeneous(true);
    let grade_entries: [gtk4::Entry; 5] = std::array::from_fn(|i| {
        let entry = gtk4::Entry::new();
        entry.set_placeholder_text(Some("AAAA-MM-DD"));
        grades_row.append(&labeled_box(&format!("Inicio de R{}", i + 1), &entry));
        entry
    });
    body.append(&grades_row);

    let situation = gtk4::DropDown::from_strings(&[
        "Situación 3: sin hijos; soltero/a o cónyuge con rentas > 1.500 €",
        "Situación 2: casado/a, cónyuge con rentas ≤ 1.500 €",
    ]);
    body.append(&labeled_box("Situación familiar para IRPF", &situation));

    let supported = gtk4::CheckButton::with_label(
        "Mi situación fiscal es la ordinaria que cubre el cálculo automático",
    );
    body.append(&supported);

    let info_exp = gtk4::Expander::new(Some("Qué situaciones cubre"));
    let info_lbl = gtk4::Label::new(Some(
        "Menor de 65 años, sin hijos ni ascendientes a cargo, discapacidad, movilidad geográfica, pensiones compensatorias, anualidades, deducción de vivienda anterior a 2013 ni rendimientos irregulares; residente fiscal en territorio común, fuera de Ceuta, Melilla y La Palma. En 2027 presupone trabajo efectivo. Mínimo del 15 % por relación laboral especial.",
    ));
    info_lbl.set_xalign(0.0);
    info_lbl.set_wrap(true);
    info_lbl.add_css_class("muted");
    info_exp.set_child(Some(&info_lbl));
    body.append(&info_exp);

    body.append(&hsep());

    // Previsión anual
    let forecast_exp =
        gtk4::Expander::new(Some("Previsión anual de guardias, para afinar el IRPF"));
    let forecast_body = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    forecast_body.set_margin_top(8);
    let forecast_grid = gtk4::Grid::new();
    forecast_grid.set_column_spacing(12);
    forecast_grid.set_row_spacing(10);
    forecast_grid.set_column_homogeneous(true);
    let labels = [
        "Horas laborables al año",
        "Horas festivas al año",
        "Horas localizadas laborables",
        "Horas localizadas festivas",
        "Importe anual especiales (€)",
        "Otros ingresos anuales (€)",
    ];
    let forecast_entries: [gtk4::Entry; 6] = std::array::from_fn(|i| {
        let entry = gtk4::Entry::new();
        entry.set_input_purpose(gtk4::InputPurpose::Number);
        let col = (i % 2) as i32;
        let row = (i / 2) as i32;
        forecast_grid.attach(&labeled_box(labels[i], &entry), col, row, 1, 1);
        entry
    });
    forecast_body.append(&forecast_grid);

    let ov_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    ov_row.set_homogeneous(true);
    let forecast_gross_ov = make_nullable_field("Bruto anual total previsto (€)");
    let forecast_ss_ov = make_nullable_field("Cotizaciones anuales previstas (€)");
    ov_row.append(&forecast_gross_ov.container);
    ov_row.append(&forecast_ss_ov.container);
    forecast_body.append(&ov_row);

    let accum_enabled = gtk4::CheckButton::with_label(
        "Afinar con bruto y retenciones ya acumulados antes de esta nómina",
    );
    forecast_body.append(&accum_enabled);
    let accum_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    accum_box.set_homogeneous(true);
    let accum_year = gtk4::DropDown::from_strings(&["2026", "2027"]);
    let accum_gross = gtk4::Entry::new();
    accum_gross.set_input_purpose(gtk4::InputPurpose::Number);
    let accum_withheld = gtk4::Entry::new();
    accum_withheld.set_input_purpose(gtk4::InputPurpose::Number);
    accum_box.append(&labeled_box("Año de los acumulados", &accum_year));
    accum_box.append(&labeled_box("Bruto ya cobrado (€)", &accum_gross));
    accum_box.append(&labeled_box("IRPF ya retenido (€)", &accum_withheld));
    forecast_body.append(&accum_box);
    forecast_exp.set_child(Some(&forecast_body));
    body.append(&forecast_exp);

    // Fin de residencia y desempleo
    let end_exp = gtk4::Expander::new(Some("Fin de residencia y tipo de desempleo"));
    let end_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    end_row.set_homogeneous(true);
    end_row.set_margin_top(8);
    let end_date = gtk4::Entry::new();
    end_date.set_placeholder_text(Some("AAAA-MM-DD (opcional)"));
    let unemployment = gtk4::DropDown::from_strings(&[
        "1,60 % · MIR temporal ordinario",
        "1,55 % · discapacidad ≥ 33 % o ajuste",
    ]);
    end_row.append(&labeled_box("Fin de residencia (opcional)", &end_date));
    end_row.append(&labeled_box("Desempleo aplicado", &unemployment));
    end_exp.set_child(Some(&end_row));
    body.append(&end_exp);

    let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    let save_btn = gtk4::Button::with_label("Guardar configuración");
    save_btn.add_css_class("suggested-action");
    let erase_btn = gtk4::Button::with_label("Borrar mis datos");
    erase_btn.add_css_class("destructive-action");
    actions.append(&save_btn);
    actions.append(&erase_btn);
    body.append(&actions);

    // Señales
    let apply_suggested = {
        let ctx = Rc::clone(ctx);
        let anchor_grade = anchor_grade.clone();
        let anchor_date = anchor_date.clone();
        let grade_entries = grade_entries.clone();
        Rc::new(move || {
            let date = anchor_date.text().to_string();
            if !valid_date(&date) {
                return;
            }
            let Ok(y) = date[0..4].parse::<i32>() else {
                return;
            };
            let Ok(m) = date[5..7].parse::<u32>() else {
                return;
            };
            let Ok(d) = date[8..10].parse::<u32>() else {
                return;
            };
            let grade = anchor_grade.selected() as i32 + 1;
            {
                let mut state = ctx.state.borrow_mut();
                for (i, slot) in state.profile.grade_dates.iter_mut().enumerate() {
                    let target_year = y + i as i32 - grade + 1;
                    let max_d = days_in_year_month(target_year, m);
                    let day = d.min(max_d);
                    *slot = format!("{target_year:04}-{m:02}-{day:02}");
                }
            }
            let proposed = ctx.state.borrow().profile.grade_dates.clone();
            ctx.updating.set(true);
            for (i, entry) in grade_entries.iter().enumerate() {
                entry.set_text(&proposed[i]);
            }
            ctx.updating.set(false);
            ctx.refresh(true);
        })
    };
    {
        let f = Rc::clone(&apply_suggested);
        suggest_btn.connect_clicked(move |_| f());
    }

    for (i, entry) in grade_entries.iter().enumerate() {
        let ctx = Rc::clone(ctx);
        entry.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.grade_dates[i] = e.text().to_string();
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        situation.connect_selected_notify(move |dd| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.situation =
                if dd.selected() == 1 { "2" } else { "3" }.to_string();
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        supported.connect_toggled(move |cb| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.supported = cb.is_active();
            ctx.refresh(true);
        });
    }
    for (i, entry) in forecast_entries.iter().enumerate() {
        let ctx = Rc::clone(ctx);
        entry.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            let val = parse_entry(e, false).unwrap_or(f64::NAN);
            let mut s = ctx.state.borrow_mut();
            match i {
                0 => s.profile.forecast.labour = val,
                1 => s.profile.forecast.holiday = val,
                2 => s.profile.forecast.located_labour = val,
                3 => s.profile.forecast.located_holiday = val,
                4 => s.profile.forecast.special_gross = val,
                _ => s.profile.forecast.other_gross = val,
            }
            drop(s);
            ctx.refresh(true);
        });
    }
    {
        let ctx1 = Rc::clone(ctx);
        let ctx2 = Rc::clone(ctx);
        forecast_gross_ov.entry.connect_changed(move |e| {
            if ctx1.updating.get() {
                return;
            }
            ctx1.state.borrow_mut().profile.forecast.gross_override = parse_entry(e, true);
            ctx1.refresh(true);
        });
        let entry2 = forecast_gross_ov.entry.clone();
        forecast_gross_ov.reset_btn.connect_clicked(move |_| {
            entry2.set_text("");
            ctx2.state.borrow_mut().profile.forecast.gross_override = None;
            ctx2.refresh(true);
        });
    }
    {
        let ctx1 = Rc::clone(ctx);
        let ctx2 = Rc::clone(ctx);
        forecast_ss_ov.entry.connect_changed(move |e| {
            if ctx1.updating.get() {
                return;
            }
            ctx1.state.borrow_mut().profile.forecast.ss_override = parse_entry(e, true);
            ctx1.refresh(true);
        });
        let entry2 = forecast_ss_ov.entry.clone();
        forecast_ss_ov.reset_btn.connect_clicked(move |_| {
            entry2.set_text("");
            ctx2.state.borrow_mut().profile.forecast.ss_override = None;
            ctx2.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        accum_enabled.connect_toggled(move |cb| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.accumulated.enabled = cb.is_active();
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        accum_year.connect_selected_notify(move |dd| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.accumulated.year =
                if dd.selected() == 1 { 2027 } else { 2026 };
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        accum_gross.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.accumulated.gross =
                parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        accum_withheld.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.accumulated.withheld =
                parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        end_date.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.end_date = e.text().to_string();
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        unemployment.connect_selected_notify(move |dd| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().profile.unemployment_rate =
                if dd.selected() == 1 { 1.55 } else { 1.6 };
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        let expander = expander.clone();
        save_btn.connect_clicked(move |_| {
            let errors = validate(&ctx.state.borrow());
            if !errors.is_empty() {
                ctx.refresh(false);
                ctx.show_toast("Revisa los errores de configuración.");
                return;
            }
            ctx.state.borrow_mut().configured = true;
            expander.set_expanded(false);
            ctx.refresh(true);
            ctx.show_toast("Configuración guardada.");
        });
    }
    {
        let ctx = Rc::clone(ctx);
        erase_btn.connect_clicked(move |_| {
            let dialog = adw::AlertDialog::new(
                Some("¿Borrar tus datos?"),
                Some("Se eliminará la configuración y el escenario guardados por esta aplicación en este equipo."),
            );
            dialog.add_response("cancel", "Cancelar");
            dialog.add_response("erase", "Borrar");
            dialog.set_response_appearance("erase", adw::ResponseAppearance::Destructive);
            dialog.set_default_response(Some("cancel"));
            let ctx2 = Rc::clone(&ctx);
            dialog.connect_response(None, move |_, resp| {
                if resp != "erase" {
                    return;
                }
                let err = clear_state().is_err();
                *ctx2.state.borrow_mut() = default_state();
                ctx2.storage_error.set(err);
                *ctx2.last_special_worked.borrow_mut() = None;
                let s = ctx2.state.borrow().clone();
                if let Some(p) = ctx2.profile.borrow().as_ref() {
                    ctx2.updating.set(true);
                    p.fill_initial(&s);
                    ctx2.updating.set(false);
                }
                if let Some(m) = ctx2.monthly.borrow().as_ref() {
                    ctx2.updating.set(true);
                    m.fill_initial(&s);
                    m.clear_document_fields();
                    ctx2.updating.set(false);
                }
                ctx2.refresh(false);
                ctx2.show_toast(if err {
                    "No se pudo borrar el archivo de configuración."
                } else {
                    "Datos borrados."
                });
            });
            dialog.present(Some(&ctx.window));
        });
    }

    ProfileWidgets {
        expander,
        summary_label,
        anchor_grade,
        anchor_date,
        grade_entries,
        situation,
        supported,
        forecast_entries,
        forecast_gross_ov,
        forecast_ss_ov,
        accum_enabled,
        accum_box,
        accum_year,
        accum_gross,
        accum_withheld,
        end_date,
        unemployment,
    }
}
