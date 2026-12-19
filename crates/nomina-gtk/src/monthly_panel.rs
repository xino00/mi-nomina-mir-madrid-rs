use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use nomina_core::engine::{
    active_grades_in, add_month, grade_on, is_valid_month, rate_for, special_day_label,
    special_days_in, weekday_es,
};
use nomina_core::format::{format_eur, format_month_label, format_number};
use nomina_core::money::round_checked;
use nomina_core::receipt::ReceiptInput;
use nomina_core::rules::{default_special_hours, ROW_MODES, SPECIAL_DAYS, SPECIAL_MODES};
use nomina_core::state::{default_state, AppState, GuardRowInput};

use crate::helpers::{
    clear_box, format_opt_num, hsep, labeled_box, make_nullable_field, parse_entry, update_badge,
    NullableField, ALL_MONTHS,
};
use crate::window::SharedContext;

type SpecialRowWidgets = (
    String,
    gtk4::ToggleButton,
    gtk4::ToggleButton,
    gtk4::ToggleButton,
    gtk4::Entry,
    gtk4::Label,
);

pub struct MonthlyWidgets {
    pub root: gtk4::Box,
    pub estimate_box: gtk4::Box,
    pub document_box: gtk4::Box,
    pub doc_entries: [gtk4::Entry; 5],
    pub month_dropdown: gtk4::DropDown,
    pub delay_dropdown: gtk4::DropDown,
    pub worked_label: gtk4::Label,
    pub project_2027: gtk4::CheckButton,
    pub hours_labour: gtk4::Entry,
    pub hours_holiday: gtk4::Entry,
    pub rate_labour_lbl: gtk4::Label,
    pub rate_holiday_lbl: gtk4::Label,
    pub special_frame: gtk4::Box,
    pub special_title: gtk4::Label,
    pub special_rows_box: gtk4::Box,
    pub special_row_cache: RefCell<Vec<SpecialRowWidgets>>,
    pub special_rates_exp: gtk4::Expander,
    pub special_ov: NullableField,
    pub located_special_ov: NullableField,
    pub rows_box: gtk4::Box,
    pub overrides: [NullableField; 8],
    pub other_gross: gtk4::Entry,
    pub other_deductions: gtk4::Entry,
    pub vacation_enabled: gtk4::CheckButton,
    pub vacation_average: gtk4::Entry,
    pub vacation_fraction: gtk4::Entry,
    ctx: Rc<SharedContext>,
}

const OV_LABELS: [&str; 8] = [
    "IRPF (%)",
    "Cotizaciones totales (€)",
    "Sueldo mensual (€)",
    "Complemento formativo mensual (€)",
    "Paga extra (€)",
    "Prorrata mensual para cotización (€)",
    "Tarifa presencial laborable (€/h)",
    "Tarifa presencial festiva (€/h)",
];

fn delay_from_index(idx: u32) -> i32 {
    match idx {
        1 => 0,
        2 => 2,
        _ => 1,
    }
}

fn index_from_delay(delay: i32) -> u32 {
    match delay {
        0 => 1,
        2 => 2,
        _ => 0,
    }
}

impl MonthlyWidgets {
    pub fn read_document_input(&self) -> ReceiptInput {
        let parse_doc = |entry: &gtk4::Entry| -> Option<f64> {
            let text = entry.text();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                entry.remove_css_class("error");
                return None;
            }
            match trimmed.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => {
                    entry.remove_css_class("error");
                    Some(v)
                }
                _ => {
                    entry.add_css_class("error");
                    Some(f64::NAN)
                }
            }
        };
        ReceiptInput {
            gross: parse_doc(&self.doc_entries[0]),
            ss: parse_doc(&self.doc_entries[1]),
            withheld: parse_doc(&self.doc_entries[2]),
            other_deductions: parse_doc(&self.doc_entries[3]),
            declared_net: parse_doc(&self.doc_entries[4]),
        }
    }

    pub fn clear_document_fields(&self) {
        for e in &self.doc_entries {
            e.set_text("");
            e.remove_css_class("error");
        }
    }

    pub fn fill_initial(&self, state: &AppState) {
        let m_idx = ALL_MONTHS
            .iter()
            .position(|m| *m == state.month)
            .unwrap_or(10) as u32;
        self.month_dropdown.set_selected(m_idx);
        self.delay_dropdown
            .set_selected(index_from_delay(state.delay));
        self.project_2027
            .set_active(state.project_guard_increase_2027);
        self.hours_labour
            .set_text(&format_opt_num(Some(state.hours.labour)));
        self.hours_holiday
            .set_text(&format_opt_num(Some(state.hours.holiday)));
        self.special_ov
            .entry
            .set_text(&format_opt_num(state.overrides.special));
        self.located_special_ov
            .entry
            .set_text(&format_opt_num(state.overrides.located_special));
        self.special_rates_exp.set_expanded(
            state.overrides.special.is_some() || state.overrides.located_special.is_some(),
        );

        let ov_vals = [
            state.overrides.tax,
            state.overrides.ss,
            state.overrides.salary,
            state.overrides.training,
            state.overrides.extra,
            state.overrides.prorata,
            state.overrides.labour,
            state.overrides.holiday,
        ];
        for (field, val) in self.overrides.iter().zip(ov_vals) {
            field.entry.set_text(&format_opt_num(val));
        }
        self.other_gross
            .set_text(&format_opt_num(Some(state.other_gross)));
        self.other_deductions
            .set_text(&format_opt_num(Some(state.other_deductions)));
        self.vacation_enabled.set_active(state.vacation.enabled);
        self.vacation_average
            .set_text(&format_opt_num(Some(state.vacation.average)));
        self.vacation_fraction
            .set_text(&format_opt_num(Some(state.vacation.fraction)));
        self.special_row_cache.borrow_mut().clear();
        self.rebuild_rows(state);
    }

    pub fn sync(&self, state: &AppState, last_special_worked: &mut Option<String>) {
        self.vacation_average.set_sensitive(state.vacation.enabled);
        self.vacation_fraction.set_sensitive(state.vacation.enabled);

        let ov_flags = [
            state.overrides.tax.is_some(),
            state.overrides.ss.is_some(),
            state.overrides.salary.is_some(),
            state.overrides.training.is_some(),
            state.overrides.extra.is_some(),
            state.overrides.prorata.is_some(),
            state.overrides.labour.is_some(),
            state.overrides.holiday.is_some(),
        ];
        for (field, manual) in self.overrides.iter().zip(ov_flags) {
            update_badge(&field.badge, manual);
        }
        update_badge(&self.special_ov.badge, state.overrides.special.is_some());
        update_badge(
            &self.located_special_ov.badge,
            state.overrides.located_special.is_some(),
        );

        let worked = if is_valid_month(&state.month) {
            Some(add_month(&state.month, -state.delay))
        } else {
            None
        };

        if let Some(w) = &worked {
            self.worked_label.set_markup(&format!(
                "Cobras las guardias trabajadas en <b>{}</b>.",
                format_month_label(w)
            ));
            let active = active_grades_in(w, &state.profile);
            let eff_date = active
                .first_active_date
                .clone()
                .unwrap_or_else(|| format!("{w}-01"));
            let grade = grade_on(&eff_date, &state.profile);
            for (mode, lbl) in [
                ("labour", &self.rate_labour_lbl),
                ("holiday", &self.rate_holiday_lbl),
            ] {
                if active.grades.len() > 1 {
                    lbl.set_text("Cambio de curso: usa tramos con fecha");
                } else {
                    let r = rate_for(
                        &eff_date,
                        grade,
                        mode,
                        state.overrides.by_mode(mode),
                        0.0,
                        state.project_guard_increase_2027,
                    );
                    if let Some(rate) = r.rate.filter(|v| v.is_finite()) {
                        lbl.set_text(&format!(
                            "{} €/h, R{grade}, {}",
                            format_number(rate),
                            r.status
                        ));
                    } else if r.rate.is_some() {
                        lbl.set_text("Revisa la tarifa manual");
                    } else {
                        lbl.set_text("Tarifa pendiente");
                    }
                }
            }
        } else {
            self.worked_label.set_text("Selecciona un mes válido.");
            self.rate_labour_lbl.set_text("Tarifa pendiente");
            self.rate_holiday_lbl.set_text("Tarifa pendiente");
        }

        // Días especiales
        let worked_changed = *last_special_worked != worked;
        *last_special_worked = worked.clone();
        let special_dates = worked
            .as_deref()
            .map(|w| special_days_in(w, &state.profile))
            .unwrap_or_default();
        self.special_frame.set_visible(!special_dates.is_empty());
        if !special_dates.is_empty() {
            let w = worked.as_deref().unwrap();
            self.special_title
                .set_text(&format!("Días especiales de {}", format_month_label(w)));
            let needs_rebuild = {
                let cache = self.special_row_cache.borrow();
                cache.len() != special_dates.len()
                    || cache
                        .iter()
                        .zip(&special_dates)
                        .any(|((d, ..), sd)| d != sd)
            };
            if needs_rebuild {
                self.rebuild_special_rows(state, &special_dates);
            } else {
                let cache = self.special_row_cache.borrow();
                for (date, btn_none, btn_pres, btn_loc, hours_entry, res_lbl) in cache.iter() {
                    let entry = state.special_days.get(date);
                    let mode = entry.map(|e| e.mode.as_str()).unwrap_or("");
                    btn_none.set_active(mode.is_empty());
                    btn_pres.set_active(mode == "special");
                    btn_loc.set_active(mode == "locatedSpecial");
                    hours_entry.set_sensitive(!mode.is_empty());
                    if !hours_entry.has_focus() {
                        let hours = entry
                            .map(|e| e.hours)
                            .unwrap_or(default_special_hours(date));
                        hours_entry.set_text(&format_opt_num(Some(hours)));
                    }
                    res_lbl.set_text(&special_day_result_text(state, date));
                }
            }

            let chosen_missing = special_dates.iter().any(|date| {
                let Some(entry) = state.special_days.get(date) else {
                    return false;
                };
                !entry.mode.is_empty()
                    && rate_for(
                        date,
                        grade_on(date, &state.profile),
                        &entry.mode,
                        state.overrides.by_mode(&entry.mode),
                        entry.hours,
                        state.project_guard_increase_2027,
                    )
                    .rate
                    .is_none()
            });
            let table_missing = worked_changed
                && special_dates.iter().any(|date| {
                    SPECIAL_MODES.iter().all(|mode| {
                        rate_for(
                            date,
                            grade_on(date, &state.profile),
                            mode,
                            state.overrides.by_mode(mode),
                            default_special_hours(date),
                            state.project_guard_increase_2027,
                        )
                        .rate
                        .is_none()
                    })
                });
            if table_missing || chosen_missing {
                self.special_rates_exp.set_expanded(true);
            }
        }

        // Actualizar resúmenes de tramos existentes si no se reconstruyen
        self.update_row_summaries(state);
    }

    fn rebuild_special_rows(&self, state: &AppState, dates: &[String]) {
        clear_box(&self.special_rows_box);
        let mut cache = Vec::with_capacity(dates.len());
        for date in dates {
            let mmdd = &date[5..];
            let day_name = SPECIAL_DAYS
                .iter()
                .find(|(k, _)| *k == mmdd)
                .map(|(_, v)| *v)
                .unwrap_or("Especial");
            let entry = state.special_days.get(date).cloned().unwrap_or_else(|| {
                nomina_core::state::SpecialDayEntry {
                    mode: String::new(),
                    hours: default_special_hours(date),
                }
            });

            let row_box = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
            let top = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);

            let date_box = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
            date_box.set_width_request(145);
            let name_lbl = gtk4::Label::new(Some(day_name));
            name_lbl.set_xalign(0.0);
            name_lbl.add_css_class("heading");
            let sub_lbl = gtk4::Label::new(Some(&format!(
                "{}, {}",
                weekday_es(date),
                special_day_label(date)
            )));
            sub_lbl.set_xalign(0.0);
            sub_lbl.add_css_class("muted");
            date_box.append(&name_lbl);
            date_box.append(&sub_lbl);
            top.append(&date_box);

            let btn_none = gtk4::ToggleButton::with_label("Sin guardia");
            let btn_pres = gtk4::ToggleButton::with_label("Presencial");
            let btn_loc = gtk4::ToggleButton::with_label("Localizada");
            btn_pres.set_group(Some(&btn_none));
            btn_loc.set_group(Some(&btn_none));
            btn_none.set_active(entry.mode.is_empty());
            btn_pres.set_active(entry.mode == "special");
            btn_loc.set_active(entry.mode == "locatedSpecial");

            let toggle_group = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
            toggle_group.set_hexpand(true);
            toggle_group.set_homogeneous(true);
            toggle_group.append(&btn_none);
            toggle_group.append(&btn_pres);
            toggle_group.append(&btn_loc);
            top.append(&toggle_group);

            let hours_entry = gtk4::Entry::new();
            hours_entry.set_width_chars(6);
            hours_entry.set_input_purpose(gtk4::InputPurpose::Number);
            hours_entry.set_text(&format_opt_num(Some(entry.hours)));
            hours_entry.set_sensitive(!entry.mode.is_empty());
            top.append(&labeled_box("Horas", &hours_entry));

            let res_lbl = gtk4::Label::new(Some(&special_day_result_text(state, date)));
            res_lbl.set_xalign(0.0);
            res_lbl.set_wrap(true);
            res_lbl.add_css_class("muted");

            row_box.append(&top);
            row_box.append(&res_lbl);
            row_box.append(&hsep());
            self.special_rows_box.append(&row_box);

            for (btn, mode_str) in [
                (&btn_none, ""),
                (&btn_pres, "special"),
                (&btn_loc, "locatedSpecial"),
            ] {
                let ctx = Rc::clone(&self.ctx);
                let date_owned = date.clone();
                let mode_owned = mode_str.to_string();
                btn.connect_toggled(move |b| {
                    if ctx.updating.get() || !b.is_active() {
                        return;
                    }
                    if let Some(e) = ctx.state.borrow_mut().special_days.get_mut(&date_owned) {
                        e.mode = mode_owned.clone();
                    }
                    ctx.refresh(true);
                });
            }

            let ctx_h = Rc::clone(&self.ctx);
            let date_h = date.clone();
            hours_entry.connect_changed(move |e| {
                if ctx_h.updating.get() {
                    return;
                }
                let val = parse_entry(e, false).unwrap_or(f64::NAN);
                if let Some(entry_mut) = ctx_h.state.borrow_mut().special_days.get_mut(&date_h) {
                    entry_mut.hours = val;
                }
                ctx_h.refresh(true);
            });

            cache.push((
                date.clone(),
                btn_none,
                btn_pres,
                btn_loc,
                hours_entry,
                res_lbl,
            ));
        }
        *self.special_row_cache.borrow_mut() = cache;
    }

    pub fn rebuild_rows(&self, state: &AppState) {
        clear_box(&self.rows_box);
        for (i, row) in state.rows.iter().enumerate() {
            let card = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
            card.add_css_class("section-card");

            let head = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
            let title = gtk4::Label::new(Some(&format!("Tramo {}", i + 1)));
            title.add_css_class("heading");
            title.set_hexpand(true);
            title.set_xalign(0.0);
            let del_btn = gtk4::Button::with_label("Eliminar");
            del_btn.add_css_class("flat");
            head.append(&title);
            head.append(&del_btn);
            card.append(&head);

            let mut modes: Vec<&str> = ROW_MODES.to_vec();
            if !modes.contains(&row.mode.as_str()) {
                modes.push(&row.mode);
            }
            let mode_labels: Vec<&str> = modes
                .iter()
                .map(|m| nomina_core::rules::mode_label(m).unwrap_or(m))
                .collect();
            let mode_dd = gtk4::DropDown::from_strings(&mode_labels);
            let selected = modes.iter().position(|m| *m == row.mode).unwrap_or(0) as u32;
            mode_dd.set_selected(selected);

            let date_entry = gtk4::Entry::new();
            date_entry.set_placeholder_text(Some("AAAA-MM-DD"));
            date_entry.set_text(&row.date);

            let hours_entry = gtk4::Entry::new();
            hours_entry.set_input_purpose(gtk4::InputPurpose::Number);
            hours_entry.set_text(&format_opt_num(Some(row.hours)));

            let rate_field = make_nullable_field("Tarifa final (€/h)");
            rate_field.entry.set_text(&format_opt_num(row.rate));
            update_badge(&rate_field.badge, row.rate.is_some());

            let grid = gtk4::Grid::new();
            grid.set_column_spacing(10);
            grid.set_row_spacing(8);
            grid.set_column_homogeneous(true);
            grid.attach(&labeled_box("Modalidad", &mode_dd), 0, 0, 1, 1);
            grid.attach(&labeled_box("Fecha trabajada", &date_entry), 1, 0, 1, 1);
            grid.attach(&labeled_box("Horas", &hours_entry), 0, 1, 1, 1);
            grid.attach(&rate_field.container, 1, 1, 1, 1);
            card.append(&grid);

            let summary = gtk4::Label::new(Some(&row_summary_text(state, row)));
            summary.set_xalign(0.0);
            summary.set_wrap(true);
            summary.add_css_class("muted");
            card.append(&summary);

            self.rows_box.append(&card);

            let mode_keys: Vec<String> = modes.into_iter().map(str::to_string).collect();
            {
                let ctx = Rc::clone(&self.ctx);
                mode_dd.connect_selected_notify(move |dd| {
                    if ctx.updating.get() {
                        return;
                    }
                    if let Some(m) = mode_keys.get(dd.selected() as usize) {
                        if let Some(r) = ctx.state.borrow_mut().rows.get_mut(i) {
                            r.mode = m.clone();
                        }
                        ctx.refresh(true);
                    }
                });
            }
            {
                let ctx = Rc::clone(&self.ctx);
                date_entry.connect_changed(move |e| {
                    if ctx.updating.get() {
                        return;
                    }
                    if let Some(r) = ctx.state.borrow_mut().rows.get_mut(i) {
                        r.date = e.text().to_string();
                    }
                    ctx.refresh(true);
                });
            }
            {
                let ctx = Rc::clone(&self.ctx);
                hours_entry.connect_changed(move |e| {
                    if ctx.updating.get() {
                        return;
                    }
                    let val = parse_entry(e, false).unwrap_or(f64::NAN);
                    if let Some(r) = ctx.state.borrow_mut().rows.get_mut(i) {
                        r.hours = val;
                    }
                    ctx.refresh(true);
                });
            }
            {
                let ctx = Rc::clone(&self.ctx);
                let badge = rate_field.badge.clone();
                rate_field.entry.connect_changed(move |e| {
                    if ctx.updating.get() {
                        return;
                    }
                    let val = parse_entry(e, true);
                    update_badge(&badge, val.is_some());
                    if let Some(r) = ctx.state.borrow_mut().rows.get_mut(i) {
                        r.rate = val;
                    }
                    ctx.refresh(true);
                });
                let ctx2 = Rc::clone(&self.ctx);
                let entry2 = rate_field.entry.clone();
                let badge2 = rate_field.badge.clone();
                rate_field.reset_btn.connect_clicked(move |_| {
                    entry2.set_text("");
                    update_badge(&badge2, false);
                    if let Some(r) = ctx2.state.borrow_mut().rows.get_mut(i) {
                        r.rate = None;
                    }
                    ctx2.refresh(true);
                });
            }
            {
                let ctx = Rc::clone(&self.ctx);
                del_btn.connect_clicked(move |_| {
                    let mut st = ctx.state.borrow_mut();
                    if i < st.rows.len() {
                        st.rows.remove(i);
                    }
                    let snapshot = st.clone();
                    drop(st);
                    if let Some(m) = ctx.monthly.borrow().as_ref() {
                        ctx.updating.set(true);
                        m.rebuild_rows(&snapshot);
                        ctx.updating.set(false);
                    }
                    ctx.refresh(true);
                });
            }
        }
    }

    fn update_row_summaries(&self, state: &AppState) {
        let mut child = self.rows_box.first_child();
        let mut idx = 0usize;
        while let Some(card) = child {
            if let Some(row) = state.rows.get(idx) {
                if let Some(last) = card.last_child() {
                    if let Some(lbl) = last.downcast_ref::<gtk4::Label>() {
                        lbl.set_text(&row_summary_text(state, row));
                    }
                }
            }
            child = card.next_sibling();
            idx += 1;
        }
    }
}

fn special_day_result_text(state: &AppState, date: &str) -> String {
    let grade = grade_on(date, &state.profile);
    let entry = state.special_days.get(date);
    let chosen = entry.map(|e| e.mode.as_str()).unwrap_or("");
    let hours = if !chosen.is_empty() {
        entry
            .map(|e| e.hours)
            .unwrap_or(default_special_hours(date))
    } else {
        default_special_hours(date)
    };
    let valid_hours = hours.is_finite() && (0.0..=24.0).contains(&hours);

    let mut parts = Vec::new();
    let mut missing_reason = None;
    let mut auto_status = None;
    for mode in SPECIAL_MODES {
        if !chosen.is_empty() && chosen != *mode {
            continue;
        }
        let label_base = if *mode == "special" {
            "Presencial"
        } else {
            "Localizada"
        };
        let label = if state.overrides.by_mode(mode).is_some() {
            format!("{label_base} (centro)")
        } else {
            label_base.to_string()
        };
        let r = rate_for(
            date,
            grade,
            mode,
            state.overrides.by_mode(mode),
            if valid_hours { hours } else { 0.0 },
            state.project_guard_increase_2027,
        );
        if r.status != "manual" && auto_status.is_none() {
            auto_status = Some(r.status);
        }
        let Some(rate) = r.rate else {
            missing_reason = r.reason;
            parts.push(format!("{label} sin tarifa"));
            continue;
        };
        if !rate.is_finite() {
            parts.push(format!("{label}: revisa la tarifa del centro"));
            continue;
        }
        if !valid_hours {
            parts.push(format!("{label}: revisa las horas (0–24)"));
            continue;
        }
        let amount = match r.shift_amount {
            Some(shift) if shift.is_finite() => shift,
            _ => match round_checked(hours * rate) {
                Ok(a) => a,
                Err(_) => {
                    parts.push(format!("{label}: revisa la tarifa del centro"));
                    continue;
                }
            },
        };
        if chosen.is_empty() {
            parts.push(format!("{label} {}", format_eur(amount)));
        } else if let Some(shift) = r.shift_amount {
            parts.push(format!(
                "{label}: guardia completa de 24 h = {}",
                format_eur(shift)
            ));
        } else {
            parts.push(format!(
                "{label}: {} h × {} €/h = {}",
                format_number(hours),
                format_number(rate),
                format_eur(amount)
            ));
        }
    }

    let suffix = if chosen.is_empty() && missing_reason.is_none() {
        format!(" por guardia de {} h", format_number(hours))
    } else {
        String::new()
    };
    let tail = if let Some(reason) = missing_reason {
        reason
    } else if let Some(st) = auto_status {
        format!("R{grade}, {st}.")
    } else {
        format!("R{grade}.")
    };
    format!("{}{suffix}. {tail}", parts.join(" · "))
}

fn row_summary_text(state: &AppState, row: &GuardRowInput) -> String {
    let grade = grade_on(&row.date, &state.profile);
    let r = rate_for(
        &row.date,
        grade,
        &row.mode,
        row.rate,
        row.hours,
        state.project_guard_increase_2027,
    );
    if let Some(shift) = r.shift_amount.filter(|v| v.is_finite()) {
        format!(
            "{} por guardia completa de 24 h, R{grade}",
            format_eur(shift)
        )
    } else if let Some(rate) = r.rate.filter(|v| v.is_finite()) {
        if row.hours.is_finite() {
            format!(
                "{} €/h × {} h, R{grade}, {}",
                format_number(rate),
                format_number(row.hours),
                r.status
            )
        } else {
            format!("{} €/h, revisa las horas (0–744)", format_number(rate))
        }
    } else if r.rate.is_some() {
        "Revisa la tarifa manual.".to_string()
    } else {
        r.reason.unwrap_or_else(|| "Tarifa pendiente".to_string())
    }
}

pub fn build_monthly_panel(ctx: &Rc<SharedContext>) -> MonthlyWidgets {
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
    let title = gtk4::Label::new(Some("Este mes"));
    title.set_xalign(0.0);
    title.add_css_class("title-2");
    root.append(&title);

    let mode_dropdown =
        gtk4::DropDown::from_strings(&["Estimar la nómina MIR", "Comprobar una nómina emitida"]);
    root.append(&labeled_box("Modo de cálculo", &mode_dropdown));

    // Modo documento (nómina emitida)
    let document_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    let doc_intro = gtk4::Label::new(Some(
        "Copia los totales del recibo, incluidos los devengos exentos. Deducciones en positivo y devoluciones en negativo.",
    ));
    doc_intro.set_xalign(0.0);
    doc_intro.set_wrap(true);
    doc_intro.add_css_class("muted");
    document_box.append(&doc_intro);
    let doc_labels = [
        "Total devengado (€)",
        "Cuotas del trabajador a la SS (€)",
        "IRPF retenido (€)",
        "Demás descuentos (€)",
        "Líquido declarado (€), opcional",
    ];
    let doc_grid = gtk4::Grid::new();
    doc_grid.set_column_spacing(12);
    doc_grid.set_row_spacing(10);
    doc_grid.set_column_homogeneous(true);
    let doc_entries: [gtk4::Entry; 5] = std::array::from_fn(|i| {
        let entry = gtk4::Entry::new();
        entry.set_input_purpose(gtk4::InputPurpose::Number);
        doc_grid.attach(
            &labeled_box(doc_labels[i], &entry),
            (i % 2) as i32,
            (i / 2) as i32,
            1,
            1,
        );
        entry
    });
    document_box.append(&doc_grid);
    root.append(&document_box);

    // Modo estimación
    let estimate_box = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
    let month_labels: Vec<String> = ALL_MONTHS.iter().map(|m| format_month_label(m)).collect();
    let month_refs: Vec<&str> = month_labels.iter().map(String::as_str).collect();
    let month_dropdown = gtk4::DropDown::from_strings(&month_refs);
    let delay_dropdown =
        gtk4::DropDown::from_strings(&["A mes vencido", "En el mismo mes", "Dos meses después"]);
    let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    top_row.set_homogeneous(true);
    top_row.append(&labeled_box("Mes de cobro", &month_dropdown));
    top_row.append(&labeled_box("Pago de guardias", &delay_dropdown));
    estimate_box.append(&top_row);

    let worked_label = gtk4::Label::new(None);
    worked_label.set_xalign(0.0);
    worked_label.set_wrap(true);
    worked_label.add_css_class("muted");
    estimate_box.append(&worked_label);

    let project_2027 =
        gtk4::CheckButton::with_label("Proyectar el 4,5 % general en guardias trabajadas en 2027");
    estimate_box.append(&project_2027);

    let hours_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
    hours_row.set_homogeneous(true);
    let hours_labour = gtk4::Entry::new();
    hours_labour.add_css_class("hours-entry");
    hours_labour.set_input_purpose(gtk4::InputPurpose::Number);
    let rate_labour_lbl = gtk4::Label::new(Some("Tarifa pendiente"));
    rate_labour_lbl.set_xalign(0.0);
    rate_labour_lbl.add_css_class("muted");
    let lab_box = labeled_box("Horas laborables", &hours_labour);
    lab_box.append(&rate_labour_lbl);

    let hours_holiday = gtk4::Entry::new();
    hours_holiday.add_css_class("hours-entry");
    hours_holiday.set_input_purpose(gtk4::InputPurpose::Number);
    let rate_holiday_lbl = gtk4::Label::new(Some("Tarifa pendiente"));
    rate_holiday_lbl.set_xalign(0.0);
    rate_holiday_lbl.add_css_class("muted");
    let hol_box = labeled_box("Horas sábados, domingos y festivos", &hours_holiday);
    hol_box.append(&rate_holiday_lbl);
    hours_row.append(&lab_box);
    hours_row.append(&hol_box);
    estimate_box.append(&hours_row);

    // Bloque de días especiales
    let special_frame = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    special_frame.add_css_class("special-frame");
    let special_title = gtk4::Label::new(Some("Días especiales"));
    special_title.set_xalign(0.0);
    special_title.add_css_class("heading");
    let special_hint = gtk4::Label::new(Some(
        "Al doble de la hora festiva; la localizada, a la mitad. Por defecto 24 h (17 h desde septiembre de 2027 por el RD 951/2026), editable por día.",
    ));
    special_hint.set_xalign(0.0);
    special_hint.set_wrap(true);
    special_hint.add_css_class("muted");
    let special_rows_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    let special_rates_exp = gtk4::Expander::new(Some("Tarifa especial de tu centro"));
    let special_ov_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    special_ov_row.set_homogeneous(true);
    special_ov_row.set_margin_top(6);
    let special_ov = make_nullable_field("Presencial (€/h)");
    let located_special_ov = make_nullable_field("Localizada (€/h)");
    special_ov_row.append(&special_ov.container);
    special_ov_row.append(&located_special_ov.container);
    special_rates_exp.set_child(Some(&special_ov_row));

    special_frame.append(&special_title);
    special_frame.append(&special_hint);
    special_frame.append(&special_rows_box);
    special_frame.append(&special_rates_exp);
    estimate_box.append(&special_frame);

    // Localizadas y tramos con fecha
    let rows_exp = gtk4::Expander::new(Some("Localizadas y tramos con fecha"));
    let rows_body = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    rows_body.set_margin_top(8);
    let rows_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    let add_row_btn = gtk4::Button::with_label("Añadir tramo");
    add_row_btn.set_halign(gtk4::Align::Start);
    rows_body.append(&rows_box);
    rows_body.append(&add_row_btn);
    rows_exp.set_child(Some(&rows_body));
    estimate_box.append(&rows_exp);

    // Ajustes de esta nómina
    let adv_exp = gtk4::Expander::new(Some("Ajustes de esta nómina"));
    let adv_body = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
    adv_body.set_margin_top(8);
    let ov_grid = gtk4::Grid::new();
    ov_grid.set_column_spacing(12);
    ov_grid.set_row_spacing(10);
    ov_grid.set_column_homogeneous(true);
    let overrides: [NullableField; 8] = std::array::from_fn(|i| {
        let f = make_nullable_field(OV_LABELS[i]);
        ov_grid.attach(&f.container, (i % 2) as i32, (i / 2) as i32, 1, 1);
        f
    });
    adv_body.append(&ov_grid);

    let other_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    other_row.set_homogeneous(true);
    let other_gross = gtk4::Entry::new();
    other_gross.set_input_purpose(gtk4::InputPurpose::Number);
    let other_deductions = gtk4::Entry::new();
    other_deductions.set_input_purpose(gtk4::InputPurpose::Number);
    other_row.append(&labeled_box("Otros devengos sujetos (€)", &other_gross));
    other_row.append(&labeled_box(
        "Otros descuentos tras IRPF (€)",
        &other_deductions,
    ));
    adv_body.append(&other_row);

    let vacation_enabled = gtk4::CheckButton::with_label("Añadir compensación vacacional");
    let vac_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    vac_row.set_homogeneous(true);
    let vacation_average = gtk4::Entry::new();
    vacation_average.set_input_purpose(gtk4::InputPurpose::Number);
    let vacation_fraction = gtk4::Entry::new();
    vacation_fraction.set_input_purpose(gtk4::InputPurpose::Number);
    vac_row.append(&labeled_box(
        "Media guardias 6 meses (€)",
        &vacation_average,
    ));
    vac_row.append(&labeled_box(
        "Fracción mes vacaciones (0–1)",
        &vacation_fraction,
    ));
    adv_body.append(&vacation_enabled);
    adv_body.append(&vac_row);

    let reset_month_btn = gtk4::Button::with_label("Restablecer ajustes automáticos");
    reset_month_btn.set_halign(gtk4::Align::Start);
    adv_body.append(&reset_month_btn);
    adv_exp.set_child(Some(&adv_body));
    estimate_box.append(&adv_exp);

    root.append(&estimate_box);

    // Señales
    {
        let ctx = Rc::clone(ctx);
        mode_dropdown.connect_selected_notify(move |dd| {
            ctx.document_mode.set(dd.selected() == 1);
            ctx.refresh(false);
        });
    }
    for entry in &doc_entries {
        let ctx = Rc::clone(ctx);
        entry.connect_changed(move |_| {
            if !ctx.updating.get() {
                ctx.refresh(false);
            }
        });
    }
    {
        let ctx = Rc::clone(ctx);
        month_dropdown.connect_selected_notify(move |dd| {
            if ctx.updating.get() {
                return;
            }
            if let Some(m) = ALL_MONTHS.get(dd.selected() as usize) {
                ctx.state.borrow_mut().month = (*m).to_string();
                ctx.refresh(true);
            }
        });
    }
    {
        let ctx = Rc::clone(ctx);
        delay_dropdown.connect_selected_notify(move |dd| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().delay = delay_from_index(dd.selected());
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        project_2027.connect_toggled(move |cb| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().project_guard_increase_2027 = cb.is_active();
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        hours_labour.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().hours.labour = parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        hours_holiday.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().hours.holiday = parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    for (field, is_located) in [(&special_ov, false), (&located_special_ov, true)] {
        let ctx1 = Rc::clone(ctx);
        let ctx2 = Rc::clone(ctx);
        field.entry.connect_changed(move |e| {
            if ctx1.updating.get() {
                return;
            }
            let val = parse_entry(e, true);
            let mut s = ctx1.state.borrow_mut();
            if is_located {
                s.overrides.located_special = val;
            } else {
                s.overrides.special = val;
            }
            drop(s);
            ctx1.refresh(true);
        });
        let entry2 = field.entry.clone();
        field.reset_btn.connect_clicked(move |_| {
            entry2.set_text("");
            let mut s = ctx2.state.borrow_mut();
            if is_located {
                s.overrides.located_special = None;
            } else {
                s.overrides.special = None;
            }
            drop(s);
            ctx2.refresh(true);
        });
    }
    for (i, field) in overrides.iter().enumerate() {
        let ctx1 = Rc::clone(ctx);
        let ctx2 = Rc::clone(ctx);
        field.entry.connect_changed(move |e| {
            if ctx1.updating.get() {
                return;
            }
            let val = parse_entry(e, true);
            let mut s = ctx1.state.borrow_mut();
            match i {
                0 => s.overrides.tax = val,
                1 => s.overrides.ss = val,
                2 => s.overrides.salary = val,
                3 => s.overrides.training = val,
                4 => s.overrides.extra = val,
                5 => s.overrides.prorata = val,
                6 => s.overrides.labour = val,
                _ => s.overrides.holiday = val,
            }
            drop(s);
            ctx1.refresh(true);
        });
        let entry2 = field.entry.clone();
        field.reset_btn.connect_clicked(move |_| {
            entry2.set_text("");
            let mut s = ctx2.state.borrow_mut();
            match i {
                0 => s.overrides.tax = None,
                1 => s.overrides.ss = None,
                2 => s.overrides.salary = None,
                3 => s.overrides.training = None,
                4 => s.overrides.extra = None,
                5 => s.overrides.prorata = None,
                6 => s.overrides.labour = None,
                _ => s.overrides.holiday = None,
            }
            drop(s);
            ctx2.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        other_gross.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().other_gross = parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        other_deductions.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().other_deductions = parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        vacation_enabled.connect_toggled(move |cb| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().vacation.enabled = cb.is_active();
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        vacation_average.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().vacation.average = parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        vacation_fraction.connect_changed(move |e| {
            if ctx.updating.get() {
                return;
            }
            ctx.state.borrow_mut().vacation.fraction = parse_entry(e, false).unwrap_or(f64::NAN);
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        add_row_btn.connect_clicked(move |_| {
            let mut s = ctx.state.borrow_mut();
            if s.rows.len() >= 100 || !is_valid_month(&s.month) {
                return;
            }
            let worked = add_month(&s.month, -s.delay);
            s.rows.push(GuardRowInput {
                date: format!("{worked}-01"),
                mode: "locatedLabour".to_string(),
                hours: 0.0,
                rate: None,
            });
            let snapshot = s.clone();
            drop(s);
            if let Some(m) = ctx.monthly.borrow().as_ref() {
                ctx.updating.set(true);
                m.rebuild_rows(&snapshot);
                ctx.updating.set(false);
            }
            ctx.refresh(true);
        });
    }
    {
        let ctx = Rc::clone(ctx);
        reset_month_btn.connect_clicked(move |_| {
            let def = default_state();
            let mut s = ctx.state.borrow_mut();
            s.overrides = def.overrides;
            for r in &mut s.rows {
                r.rate = None;
            }
            s.vacation = def.vacation;
            s.other_gross = 0.0;
            s.other_deductions = 0.0;
            let snapshot = s.clone();
            drop(s);
            if let Some(m) = ctx.monthly.borrow().as_ref() {
                ctx.updating.set(true);
                m.fill_initial(&snapshot);
                ctx.updating.set(false);
            }
            ctx.refresh(true);
        });
    }

    MonthlyWidgets {
        root,
        estimate_box,
        document_box,
        doc_entries,
        month_dropdown,
        delay_dropdown,
        worked_label,
        project_2027,
        hours_labour,
        hours_holiday,
        rate_labour_lbl,
        rate_holiday_lbl,
        special_frame,
        special_title,
        special_rows_box,
        special_row_cache: RefCell::new(Vec::new()),
        special_rates_exp,
        special_ov,
        located_special_ov,
        rows_box,
        overrides,
        other_gross,
        other_deductions,
        vacation_enabled,
        vacation_average,
        vacation_fraction,
        ctx: Rc::clone(ctx),
    }
}
