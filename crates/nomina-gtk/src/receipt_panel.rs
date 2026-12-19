use std::collections::BTreeSet;

use gtk4::prelude::*;
use nomina_core::engine::CalculationResult;
use nomina_core::format::{
    format_eur, format_grade_text, format_month_label, format_number, format_receipt_text,
    format_review_date,
};
use nomina_core::receipt::reconcile_receipt;
use nomina_core::receipt::ReceiptInput;
use nomina_core::rules::{mode_label, source_by_key, REVIEWED, SOURCES, SPECIAL_MODES};
use nomina_core::state::AppState;

use crate::helpers::{clear_box, hsep};

pub struct ReceiptWidgets {
    pub root: gtk4::Box,
    pub meta_label: gtk4::Label,
    pub stamp_label: gtk4::Label,
    pub error_box: gtk4::Box,
    pub rows_box: gtk4::Box,
    pub net_label: gtk4::Label,
    pub note_label: gtk4::Label,
    pub detail_box: gtk4::Box,
}

impl ReceiptWidgets {
    fn show_errors(&self, errors: &[String]) {
        clear_box(&self.error_box);
        self.error_box.set_visible(!errors.is_empty());
        for err in errors {
            let lbl = gtk4::Label::new(Some(err));
            lbl.set_xalign(0.0);
            lbl.set_wrap(true);
            self.error_box.append(&lbl);
        }
    }

    fn append_line(
        &self,
        index: usize,
        concept: &str,
        origin: &str,
        amount: f64,
        is_deduction: bool,
    ) {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row.set_margin_top(4);
        row.set_margin_bottom(4);
        row.set_margin_start(6);
        row.set_margin_end(6);
        if index.is_multiple_of(2) {
            row.add_css_class("recibo-row-alt");
        }

        let left = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
        left.set_hexpand(true);
        let c_lbl = gtk4::Label::new(Some(concept));
        c_lbl.set_xalign(0.0);
        c_lbl.set_wrap(true);
        left.append(&c_lbl);
        if !origin.is_empty() {
            let o_lbl = gtk4::Label::new(Some(origin));
            o_lbl.set_xalign(0.0);
            o_lbl.set_wrap(true);
            o_lbl.add_css_class("muted");
            if origin.starts_with("Manual") {
                o_lbl.add_css_class("origen-manual");
            } else if origin.starts_with("Provisional") || origin.starts_with("Estim") {
                o_lbl.add_css_class("origen-provisional");
            }
            left.append(&o_lbl);
        }

        let amt = format_eur(amount);
        let dev = gtk4::Label::new(Some(if is_deduction { "" } else { &amt }));
        dev.set_width_chars(12);
        dev.set_xalign(1.0);
        dev.add_css_class("mono");

        let ded = gtk4::Label::new(Some(if is_deduction { &amt } else { "" }));
        ded.set_width_chars(12);
        ded.set_xalign(1.0);
        ded.add_css_class("mono");

        row.append(&left);
        row.append(&dev);
        row.append(&ded);
        self.rows_box.append(&row);
    }

    fn append_totals(&self, gross: f64, deductions: f64) {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row.add_css_class("recibo-total-row");
        row.set_margin_start(6);
        row.set_margin_end(6);

        let title = gtk4::Label::new(Some("Totales"));
        title.set_hexpand(true);
        title.set_xalign(0.0);

        let dev = gtk4::Label::new(Some(&format_eur(gross)));
        dev.set_width_chars(12);
        dev.set_xalign(1.0);
        dev.add_css_class("mono");

        let ded = gtk4::Label::new(Some(&format_eur(deductions)));
        ded.set_width_chars(12);
        ded.set_xalign(1.0);
        ded.add_css_class("mono");

        row.append(&title);
        row.append(&dev);
        row.append(&ded);
        self.rows_box.append(&row);
    }

    pub fn render_document(&self, input: &ReceiptInput) -> String {
        let res = reconcile_receipt(input);
        self.stamp_label.set_text("Conciliación");
        self.meta_label.set_text("Importes del recibo");
        self.show_errors(&res.errors);
        clear_box(&self.rows_box);
        clear_box(&self.detail_box);

        if let Some(net) = res.net {
            let gross = input.gross.unwrap_or(0.0);
            let ss = input.ss.unwrap_or(0.0);
            let withheld = input.withheld.unwrap_or(0.0);
            let other = input.other_deductions.unwrap_or(0.0);
            self.append_line(0, "Total devengado", "Manual", gross, false);
            self.append_line(1, "Seguridad Social", "Manual", ss, true);
            self.append_line(2, "IRPF retenido", "Manual", withheld, true);
            self.append_line(3, "Demás descuentos", "Manual", other, true);
            self.append_totals(gross, ss + withheld + other);
            self.net_label.set_text(&format_eur(net));
            let note = match res.difference {
                Some(0.0) => "Coincide al céntimo con el líquido del recibo.".to_string(),
                Some(diff) => format!(
                    "Líquido declarado: {}. Diferencia (calculado menos declarado): {}.",
                    format_eur(input.declared_net.unwrap_or(0.0)),
                    format_eur(diff)
                ),
                None => "El origen de los importes es la nómina que has transcrito.".to_string(),
            };
            self.note_label.set_text(&note);
            let calc = gtk4::Label::new(Some(&format!(
                "{} − ({}) − ({}) − ({}) = {}",
                format_eur(gross),
                format_eur(ss),
                format_eur(withheld),
                format_eur(other),
                format_eur(net)
            )));
            calc.set_xalign(0.0);
            calc.set_wrap(true);
            calc.add_css_class("muted");
            self.detail_box.append(&calc);
            format!(
                "Conciliación de nómina emitida\nDevengado: {}\nSS: {}\nIRPF: {}\nOtros: {}\nLíquido: {}",
                format_eur(gross),
                format_eur(ss),
                format_eur(withheld),
                format_eur(other),
                format_eur(net)
            )
        } else {
            self.net_label.set_text("—");
            self.note_label
                .set_text("Introduce los cuatro totales del recibo.");
            String::new()
        }
    }

    pub fn render_estimate(&self, state: &AppState, result: &CalculationResult) -> String {
        self.stamp_label.set_text("Estimación");
        self.meta_label.set_text(&format!(
            "{}  ·  {}",
            format_month_label(&state.month),
            format_grade_text(state)
        ));
        self.show_errors(&result.errors);
        clear_box(&self.rows_box);
        clear_box(&self.detail_box);

        if !result.has_value || !result.errors.is_empty() {
            self.net_label.set_text("—");
            self.note_label
                .set_text("El desglose aparecerá aquí cuando los datos estén completos.");
            return String::new();
        }

        let o = &state.overrides;
        let is_2027 = state.month.as_str() >= "2027-01";
        let salary_origin = if o.salary.is_some() {
            "Manual"
        } else if is_2027 {
            "Provisional · sueldo 2026 × 1,045"
        } else {
            "Publicado · tabla SERMAS 2026"
        };
        let training_origin = if o.training.is_some() {
            "Manual"
        } else if is_2027 {
            if o.salary.is_none() {
                "Provisional · mínimo 2027 × sueldo estimado"
            } else {
                "Publicado · mínimo 2027 × sueldo manual"
            }
        } else {
            "Publicado · tabla SERMAS 2026"
        };
        let ordinary_rows: Vec<_> = result
            .rows
            .iter()
            .filter(|r| !SPECIAL_MODES.contains(&r.mode.as_str()))
            .collect();
        let ordinary_origin = if ordinary_rows.iter().any(|r| r.status == "manual") {
            "Manual · incluye tarifas manuales"
        } else if ordinary_rows.iter().any(|r| r.status == "provisional") {
            "Provisional · proyección +4,5 % sobre tabla 2027"
        } else {
            "Tarifa y curso según fecha trabajada"
        };

        let mut i = 0;
        self.append_line(i, "Sueldo", salary_origin, result.fixed.salary, false);
        i += 1;
        self.append_line(
            i,
            "Complemento formativo",
            training_origin,
            result.fixed.training,
            false,
        );
        i += 1;
        self.append_line(
            i,
            "Guardias",
            ordinary_origin,
            result.ordinary_guards,
            false,
        );
        i += 1;

        let special_rows: Vec<_> = result
            .rows
            .iter()
            .filter(|r| SPECIAL_MODES.contains(&r.mode.as_str()))
            .collect();
        if !special_rows.is_empty() {
            let sp_origin = if special_rows.iter().any(|r| r.status == "manual") {
                "Incluye tarifa del centro"
            } else if special_rows.iter().all(|r| r.status == "publicada") {
                "Publicado · guardia completa de 24 h"
            } else if special_rows.iter().any(|r| r.status == "provisional") {
                "Provisional · doble de la hora festiva"
            } else {
                "Derivada · doble de la hora festiva"
            };
            self.append_line(
                i,
                "Guardias de días especiales",
                sp_origin,
                result.special_guards,
                false,
            );
            i += 1;
        }
        if result.extra > 0.0 || o.extra.is_some() {
            let ex_origin = if o.extra.is_some() {
                "Manual"
            } else {
                "Provisional · ponderada por curso"
            };
            self.append_line(i, "Paga extra", ex_origin, result.extra, false);
            i += 1;
        }
        if state.vacation.enabled {
            self.append_line(
                i,
                "Compensación vacacional",
                "Manual · media y fracción introducidas",
                result.vacation,
                false,
            );
            i += 1;
        }
        if state.other_gross > 0.0 {
            self.append_line(
                i,
                "Otros devengos",
                "Manual · sujetos a IRPF y cotización",
                state.other_gross,
                false,
            );
            i += 1;
        }
        let irpf_origin = if o.tax.is_some() {
            "Manual".to_string()
        } else {
            format!("Estimación · algoritmo AEAT {}", &state.month[0..4])
        };
        self.append_line(
            i,
            &format!("IRPF {} %", format_number(result.rate)),
            &irpf_origin,
            result.withheld,
            true,
        );
        i += 1;
        let ss_origin = if o.ss.is_some() {
            "Manual · cuota total"
        } else {
            "Estimadas · bases por mes de devengo"
        };
        self.append_line(i, "Cotizaciones", ss_origin, result.ss, true);
        i += 1;
        if state.other_deductions > 0.0 {
            self.append_line(
                i,
                "Otros descuentos",
                "Manual",
                state.other_deductions,
                true,
            );
        }
        self.append_totals(
            result.gross,
            result.ss + result.withheld + result.other_deductions,
        );
        self.net_label.set_text(&format_eur(result.net));
        self.note_label.set_text(if is_2027 {
            "Estimación 2027 con sueldo y bases mínimas provisionales; tope máximo y algoritmo AEAT publicados."
        } else {
            "Estimación con supuestos. Revisa su origen debajo."
        });

        self.render_details(state, result);
        format_receipt_text(result, state)
    }

    fn render_details(&self, state: &AppState, result: &CalculationResult) {
        let add_para = |text: &str| {
            let l = gtk4::Label::new(Some(text));
            l.set_xalign(0.0);
            l.set_wrap(true);
            l.add_css_class("muted");
            self.detail_box.append(&l);
        };
        let add_heading = |text: &str| {
            let l = gtk4::Label::new(Some(text));
            l.set_xalign(0.0);
            l.add_css_class("heading");
            l.set_margin_top(8);
            self.detail_box.append(&l);
        };

        add_heading("Del bruto al líquido");
        add_para(&format!(
            "{} × {} % = {} de IRPF. {} − {} − {} − {} = {}.",
            format_eur(result.gross),
            format_number(result.rate),
            format_eur(result.withheld),
            format_eur(result.gross),
            format_eur(result.ss),
            format_eur(result.withheld),
            format_eur(result.other_deductions),
            format_eur(result.net)
        ));

        if let Some(tax) = &result.tax {
            if state.overrides.tax.is_none() {
                add_heading(&format!("Retención del año {}", &state.month[0..4]));
                add_para(&format!(
                    "Bruto previsto: {}. Cotizaciones previstas: {}. Gastos: {}. Reducción: {}. Base: {}. Cuota: {}. Tipo antes de límites: {} %. Tipo aplicado: {} %.",
                    format_eur(tax.gross),
                    format_eur(tax.contributions),
                    format_eur(tax.expenses),
                    format_eur(tax.reduction),
                    format_eur(tax.base),
                    format_eur(tax.quota),
                    format_number(tax.rate_before_limits),
                    format_number(tax.rate)
                ));
            }
        }

        if state.overrides.ss.is_none() {
            add_heading("Cotizaciones del trabajador");
            let c = &result.contributions;
            add_para(&format!(
                "CC: {} · Desempleo: {} · FP: {} · MEI: {} · Solidaridad: {} · Prorrata: {}",
                format_eur(c.common),
                format_eur(c.unemployment),
                format_eur(c.training),
                format_eur(c.mei),
                format_eur(c.solidarity),
                format_eur(result.prorata)
            ));
            for part in &result.parts {
                let p = &part.parameters;
                add_para(&format!(
                    "{} ({}): {} días · Base CC {} · Base CP {} · Tope {} · Cuota {}",
                    part.kind,
                    format_month_label(&part.month),
                    p.contribution_days,
                    format_eur(part.cc_base),
                    format_eur(part.at_base),
                    format_eur(p.maximum),
                    format_eur(part.total)
                ));
            }
        }

        if !result.rows.is_empty() {
            add_heading("Guardias por fecha");
            for r in &result.rows {
                let basis = if r.shift_amount.is_some() {
                    "Guardia completa de 24 h".to_string()
                } else {
                    format!(
                        "{} h × {} €/h",
                        format_number(r.hours),
                        format_number(r.rate.unwrap_or(0.0))
                    )
                };
                add_para(&format!(
                    "• {} · R{} · {}: {} = {} ({})",
                    r.date,
                    r.grade,
                    mode_label(&r.mode).unwrap_or(&r.mode),
                    basis,
                    format_eur(r.gross.unwrap_or(0.0)),
                    r.status
                ));
            }
        }

        // Fuentes aplicadas
        let mut refs: BTreeSet<&str> = BTreeSet::new();
        let o = &state.overrides;
        if result.fixed.active_days > 0 {
            if o.salary.is_none() {
                refs.insert("salary");
                if state.month.as_str() >= "2027-01" {
                    refs.insert("salary2027");
                    refs.insert("estatutario");
                }
            }
            if o.training.is_none() {
                refs.insert(if state.month.as_str() >= "2027-01" {
                    "training"
                } else {
                    "salary"
                });
            }
        }
        if result.extra > 0.0 && o.extra.is_none() {
            refs.insert("salary");
            refs.insert("residence");
        }
        if state.vacation.enabled {
            refs.insert("salary");
        }
        for row in &result.rows {
            if let Some(src) = row.source {
                refs.insert(src);
            }
            if let Some(sr) = row.special_rule {
                refs.insert(sr);
            }
            if let Some(pr) = row.projection_rule {
                refs.insert(pr);
                refs.insert("salary2027");
            }
        }
        if o.ss.is_none() {
            refs.insert("mirContract");
            if result.parts.iter().any(|p| p.parameters.year == 2026) {
                refs.insert("ss");
            }
            if result.parts.iter().any(|p| p.parameters.year == 2027) {
                refs.insert("ss2027");
                refs.insert("ss");
                refs.insert("lgss");
                refs.insert("smi2027");
            }
            if result
                .parts
                .iter()
                .any(|p| p.parameters.contribution_days < 30)
            {
                refs.insert("partialBases");
            }
        }
        if o.tax.is_none() {
            refs.insert(if state.month.as_str() >= "2027-01" {
                "aeat2027"
            } else {
                "aeat"
            });
            refs.insert("irpf");
            if state.month.as_str() >= "2027-01" {
                refs.insert("tax2027");
            }
        }
        if !refs.is_empty() {
            add_heading("Fuentes aplicadas al recibo");
            for key in refs {
                if let Some(s) = source_by_key(key) {
                    let link = gtk4::LinkButton::with_label(s.url, s.title);
                    link.set_halign(gtk4::Align::Start);
                    self.detail_box.append(&link);
                }
            }
        }
    }
}

pub fn build_receipt_panel() -> ReceiptWidgets {
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    root.add_css_class("recibo-card");

    let head = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    let left = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    left.set_hexpand(true);
    let title = gtk4::Label::new(Some("Recibo de nómina"));
    title.set_xalign(0.0);
    title.add_css_class("recibo-title");
    let meta_label = gtk4::Label::new(Some(""));
    meta_label.set_xalign(0.0);
    meta_label.add_css_class("recibo-meta");
    left.append(&title);
    left.append(&meta_label);

    let stamp_label = gtk4::Label::new(Some("Estimación"));
    stamp_label.add_css_class("sello-badge");
    stamp_label.set_valign(gtk4::Align::Start);
    head.append(&left);
    head.append(&stamp_label);
    root.append(&head);

    let error_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    error_box.add_css_class("error-box");
    error_box.set_visible(false);
    root.append(&error_box);

    let table_head = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    table_head.add_css_class("recibo-header-row");
    table_head.set_margin_start(6);
    table_head.set_margin_end(6);
    let h_c = gtk4::Label::new(Some("Concepto"));
    h_c.set_hexpand(true);
    h_c.set_xalign(0.0);
    let h_dev = gtk4::Label::new(Some("Devengos"));
    h_dev.set_width_chars(12);
    h_dev.set_xalign(1.0);
    let h_ded = gtk4::Label::new(Some("Deducciones"));
    h_ded.set_width_chars(12);
    h_ded.set_xalign(1.0);
    table_head.append(&h_c);
    table_head.append(&h_dev);
    table_head.append(&h_ded);
    root.append(&table_head);

    let rows_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    root.append(&rows_box);

    let net_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    net_box.add_css_class("recibo-net-box");
    let net_title = gtk4::Label::new(Some("Líquido a percibir"));
    net_title.set_xalign(0.0);
    net_title.set_hexpand(true);
    let net_label = gtk4::Label::new(Some("—"));
    net_label.add_css_class("recibo-net");
    net_box.append(&net_title);
    net_box.append(&net_label);
    root.append(&net_box);

    let note_label = gtk4::Label::new(Some("Estimación con supuestos. Revisa su origen debajo."));
    note_label.set_xalign(0.0);
    note_label.set_wrap(true);
    note_label.add_css_class("muted");
    root.append(&note_label);

    root.append(&hsep());
    let detail_exp = gtk4::Expander::new(Some("Cómo se ha calculado"));
    let detail_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    detail_box.set_margin_top(6);
    detail_exp.set_child(Some(&detail_box));
    root.append(&detail_exp);

    ReceiptWidgets {
        root,
        meta_label,
        stamp_label,
        error_box,
        rows_box,
        net_label,
        note_label,
        detail_box,
    }
}

pub struct SourcesWidgets {
    pub root: gtk4::Box,
    pub notice_count: gtk4::Label,
    pub warnings_box: gtk4::Box,
}

impl SourcesWidgets {
    pub fn update_warnings(&self, warnings: &[String]) {
        clear_box(&self.warnings_box);
        self.notice_count.set_text(&if warnings.is_empty() {
            "Alcance de la estimación".to_string()
        } else {
            format!("{} aspectos a revisar", warnings.len())
        });
        for w in warnings {
            let lbl = gtk4::Label::new(Some(&format!("• {w}")));
            lbl.set_xalign(0.0);
            lbl.set_wrap(true);
            lbl.add_css_class("muted");
            self.warnings_box.append(&lbl);
        }
    }
}

pub fn build_sources_section() -> SourcesWidgets {
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 8);

    let n_head = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    let n_title = gtk4::Label::new(Some("Supuestos y límites"));
    n_title.add_css_class("heading");
    let notice_count = gtk4::Label::new(Some("Alcance de la estimación"));
    notice_count.add_css_class("muted");
    n_head.append(&n_title);
    n_head.append(&notice_count);

    let notices_exp = gtk4::Expander::new(None);
    notices_exp.set_label_widget(Some(&n_head));
    let notices_body = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    notices_body.set_margin_top(6);
    let warnings_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    let limit_lbl = gtk4::Label::new(Some(
        "Solo meses ordinarios de 2026–2027, jornada completa. Bajas, jornada parcial, finiquitos y atrasos complejos no tienen liquidación automática. No se certifica el cumplimiento de jornada.",
    ));
    limit_lbl.set_xalign(0.0);
    limit_lbl.set_wrap(true);
    limit_lbl.add_css_class("muted");
    notices_body.append(&warnings_box);
    notices_body.append(&limit_lbl);
    notices_exp.set_child(Some(&notices_body));
    root.append(&notices_exp);

    root.append(&hsep());

    let s_head = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    let s_title = gtk4::Label::new(Some("Fuentes y reglas"));
    s_title.add_css_class("heading");
    let rev_lbl = gtk4::Label::new(Some(&format!("Revisión: {}", format_review_date(REVIEWED))));
    rev_lbl.add_css_class("muted");
    s_head.append(&s_title);
    s_head.append(&rev_lbl);

    let sources_exp = gtk4::Expander::new(None);
    sources_exp.set_label_widget(Some(&s_head));
    let s_body = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    s_body.set_margin_top(8);
    for s in SOURCES {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        let left = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        left.set_hexpand(true);
        let link = gtk4::LinkButton::with_label(s.url, s.title);
        link.set_halign(gtk4::Align::Start);
        let loc = gtk4::Label::new(Some(s.location));
        loc.set_xalign(0.0);
        loc.set_wrap(true);
        loc.add_css_class("muted");
        left.append(&link);
        left.append(&loc);

        let right = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let badge = gtk4::Label::new(Some(if s.status == "provisional" {
            "Provisional"
        } else {
            "Publicada"
        }));
        badge.add_css_class("tag-badge");
        if s.status == "provisional" {
            badge.add_css_class("tag-provisional");
        }
        let from_lbl = gtk4::Label::new(Some(&format!("Efectos: {}", s.from)));
        from_lbl.add_css_class("muted");
        right.append(&badge);
        right.append(&from_lbl);

        row.append(&left);
        row.append(&right);
        s_body.append(&row);
        s_body.append(&hsep());
    }
    sources_exp.set_child(Some(&s_body));
    root.append(&sources_exp);

    SourcesWidgets {
        root,
        notice_count,
        warnings_box,
    }
}
