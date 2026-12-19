//! Motor de cálculo mensual y anual MIR Madrid (2026–2027).

use std::collections::{BTreeMap, BTreeSet};

use crate::contributions::{
    contribution_for, contribution_increment, ContributionInput, ContributionParameters,
};
use crate::money::{receipt_balances, round};
use crate::rules::{
    is_special_day_key, is_special_mode, mode_label, GENERAL_INCREASE_2027, GUARD_TABLES,
    SALARY_2026, SALARY_2027, SPECIAL_DAYS, SPECIAL_MODES, SPECIAL_SHIFT_JAN_2026, TRAINING_2026,
    TRAINING_2027,
};
use crate::state::{AppState, Overrides, Profile};
use crate::tax::{estimate_tax, TaxInput, TaxResult};

#[inline]
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_year_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn parse_year_month(month: &str) -> Option<(i32, i32)> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let y = month[0..4].parse::<i32>().ok()?;
    let m = month[5..7].parse::<i32>().ok()?;
    if !(1..=12).contains(&m) {
        return None;
    }
    Some((y, m))
}

pub fn month_days(month: &str) -> u32 {
    let Some((y, m)) = parse_year_month(month) else {
        return 0;
    };
    days_in_year_month(y, m as u32)
}

pub fn add_month(month: &str, delta: i32) -> String {
    let Some((y, m)) = parse_year_month(month) else {
        return String::new();
    };
    let total = i64::from(y) * 12 + i64::from(m - 1) + i64::from(delta);
    let new_y = total.div_euclid(12);
    let new_m = total.rem_euclid(12) + 1;
    if new_y < 0 {
        format!("-{:04}-{new_m:02}", new_y.unsigned_abs())
    } else {
        format!("{new_y:04}-{new_m:02}")
    }
}

pub fn is_valid_month(month: &str) -> bool {
    let bytes = month.as_bytes();
    bytes.len() == 7
        && (month.starts_with("2026-") || month.starts_with("2027-"))
        && matches!(
            &month[5..7],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
}

pub fn valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    let Ok(y) = date[0..4].parse::<i32>() else {
        return false;
    };
    let Ok(m) = date[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(d) = date[8..10].parse::<u32>() else {
        return false;
    };
    (1..=12).contains(&m) && d >= 1 && d <= days_in_year_month(y, m)
}

/// Día de la semana en español usando congruencia de Sakamoto.
pub fn weekday_es(date: &str) -> &'static str {
    if !valid_date(date) {
        return "";
    }
    let y = date[0..4].parse::<i32>().unwrap();
    let m = date[5..7].parse::<usize>().unwrap();
    let d = date[8..10].parse::<i32>().unwrap();
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y_adj = if m < 3 { y - 1 } else { y };
    let dow = (y_adj + y_adj / 4 - y_adj / 100 + y_adj / 400 + T[m - 1] + d).rem_euclid(7);
    match dow {
        0 => "domingo",
        1 => "lunes",
        2 => "martes",
        3 => "miércoles",
        4 => "jueves",
        5 => "viernes",
        _ => "sábado",
    }
}

pub fn grade_on(date: &str, profile: &Profile) -> u8 {
    if !profile.end_date.is_empty() && date > profile.end_date.as_str() {
        return 0;
    }
    let mut grade = 0u8;
    for (i, from) in profile.grade_dates.iter().enumerate() {
        if !from.is_empty() && from.as_str() <= date {
            grade = (i + 1) as u8;
        }
    }
    grade
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveGrades {
    pub grades: Vec<u8>,
    pub first_active_date: Option<String>,
}

pub fn active_grades_in(month: &str, profile: &Profile) -> ActiveGrades {
    let mut seen = BTreeSet::new();
    let mut first_active_date = None;
    let days = month_days(month);
    for d in 1..=days {
        let date = format!("{month}-{d:02}");
        let grade = grade_on(&date, profile);
        if grade > 0 {
            if first_active_date.is_none() {
                first_active_date = Some(date);
            }
            seen.insert(grade);
        }
    }
    ActiveGrades {
        grades: seen.into_iter().collect(),
        first_active_date,
    }
}

/// Días especiales que admite un mes trabajado: 24, 25 y 31 de diciembre o 1 y 6
/// de enero, y solo dentro de la residencia.
pub fn special_days_in(month: &str, profile: &Profile) -> Vec<String> {
    if parse_year_month(month).is_none() {
        return Vec::new();
    }
    let year = &month[0..4];
    let mm = &month[5..7];
    SPECIAL_DAYS
        .iter()
        .filter(|(day, _)| &day[0..2] == mm)
        .map(|(day, _)| format!("{year}-{day}"))
        .filter(|date| grade_on(date, profile) > 0)
        .collect()
}

pub fn special_day_label(date: &str) -> String {
    if !valid_date(date) {
        return date.to_string();
    }
    let dd = date[8..10].parse::<u32>().unwrap();
    let month_name = match &date[5..7] {
        "01" => "enero",
        "02" => "febrero",
        "03" => "marzo",
        "04" => "abril",
        "05" => "mayo",
        "06" => "junio",
        "07" => "julio",
        "08" => "agosto",
        "09" => "septiembre",
        "10" => "octubre",
        "11" => "noviembre",
        "12" => "diciembre",
        _ => return date.to_string(),
    };
    format!("{dd} de {month_name}")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedAmount {
    pub salary: f64,
    pub training: f64,
    pub total: f64,
}

pub fn fixed_at(date: &str, grade: u8, overrides: &Overrides) -> FixedAmount {
    if grade == 0 {
        return FixedAmount {
            salary: 0.0,
            training: 0.0,
            total: 0.0,
        };
    }
    let salary = overrides.salary.unwrap_or(if date >= "2027-01-01" {
        SALARY_2027
    } else {
        SALARY_2026
    });
    let idx = (grade - 1) as usize;
    let training = overrides.training.unwrap_or(if date >= "2027-01-01" {
        round(salary * TRAINING_2027[idx])
    } else {
        TRAINING_2026[idx]
    });
    FixedAmount {
        salary,
        training,
        total: round(salary + training),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedForMonth {
    pub salary: f64,
    pub training: f64,
    pub total: f64,
    pub active_days: u32,
    pub days: u32,
    pub contribution_days: i32,
}

pub fn fixed_for(month: &str, profile: &Profile, overrides: &Overrides) -> FixedForMonth {
    let mut salary_cents = 0i64;
    let mut training_cents = 0i64;
    let mut active_days = 0u32;
    let days = month_days(month);
    for d in 1..=days {
        let date = format!("{month}-{d:02}");
        let grade = grade_on(&date, profile);
        let f = fixed_at(&date, grade, overrides);
        salary_cents += (f.salary * 100.0).round() as i64;
        training_cents += (f.training * 100.0).round() as i64;
        if grade > 0 {
            active_days += 1;
        }
    }
    let salary = round(salary_cents as f64 / (100.0 * days as f64));
    let training = round(training_cents as f64 / (100.0 * days as f64));
    FixedForMonth {
        salary,
        training,
        total: round(salary + training),
        active_days,
        days,
        contribution_days: if active_days == days {
            30
        } else {
            active_days as i32
        },
    }
}

/// Supuesto explícito: dic–may / jun–nov, ponderado por días y grados.
/// Se valoran los grados a la fecha de la paga. Un `overrides.training` manual
/// del mes de cobro solo aplica a días del mismo curso, no a cursos anteriores.
pub fn extra_for(month: &str, profile: &Profile, overrides: &Overrides) -> f64 {
    let Some((_, m)) = parse_year_month(month) else {
        return 0.0;
    };
    let pay_date = format!("{month}-01");
    if (m != 6 && m != 12)
        || (!profile.end_date.is_empty() && pay_date.as_str() > profile.end_date.as_str())
    {
        return 0.0;
    }
    let current_grade = grade_on(&pay_date, profile);
    let prior_overrides = Overrides {
        salary: overrides.salary,
        ..Overrides::default()
    };
    let mut total = 0.0;
    let mut days = 0u32;
    for k in -6..0 {
        let m = add_month(month, k);
        for d in 1..=month_days(&m) {
            let date = format!("{m}-{d:02}");
            let grade = grade_on(&date, profile);
            let day_overrides = if grade == current_grade {
                overrides
            } else {
                &prior_overrides
            };
            total += fixed_at(&pay_date, grade, day_overrides).total;
            days += 1;
        }
    }
    round(total / days as f64)
}

pub fn prorata_for(month: &str, profile: &Profile, overrides: &Overrides) -> f64 {
    round(fixed_for(month, profile, overrides).total * 2.0 / 12.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct RateInfo {
    pub rate: Option<f64>,
    pub shift_amount: Option<f64>,
    pub status: &'static str,
    pub source: Option<&'static str>,
    pub special_rule: Option<&'static str>,
    pub projection_rule: Option<&'static str>,
    pub from: Option<String>,
    pub reason: Option<String>,
}

pub fn rate_for(
    date: &str,
    grade: u8,
    mode: &str,
    manual: Option<f64>,
    hours: f64,
    project_guard_increase_2027: bool,
) -> RateInfo {
    if mode_label(mode).is_none() {
        return RateInfo {
            rate: None,
            shift_amount: None,
            status: "error",
            source: None,
            special_rule: None,
            projection_rule: None,
            from: None,
            reason: Some("Modalidad de guardia no válida.".to_string()),
        };
    }
    if grade == 0 {
        return RateInfo {
            rate: None,
            shift_amount: None,
            status: "manual",
            source: None,
            special_rule: None,
            projection_rule: None,
            from: None,
            reason: Some(
                "La fecha trabajada queda fuera del período de residencia. Revisa la fecha o el perfil."
                    .to_string(),
            ),
        };
    }
    if let Some(m) = manual {
        return RateInfo {
            rate: Some(m),
            shift_amount: None,
            status: "manual",
            source: None,
            special_rule: None,
            projection_rule: None,
            from: Some(date.to_string()),
            reason: None,
        };
    }
    let table = GUARD_TABLES.iter().rfind(|t| t.from <= date);
    let Some(table) = table else {
        return RateInfo {
            rate: None,
            shift_amount: None,
            status: "manual",
            source: None,
            special_rule: None,
            projection_rule: None,
            from: None,
            reason: Some(
                "Fecha fuera de las tablas 2026–2027: introduce tarifa manual.".to_string(),
            ),
        };
    };
    if date > "2027-12-31" {
        return RateInfo {
            rate: None,
            shift_amount: None,
            status: "manual",
            source: None,
            special_rule: None,
            projection_rule: None,
            from: None,
            reason: Some(
                "Fecha fuera de las tablas 2026–2027: introduce tarifa manual.".to_string(),
            ),
        };
    }

    let idx = (grade - 1) as usize;
    let projected = table.from == "2027-01-01" && project_guard_increase_2027;
    let hourly = |is_holiday: bool| {
        let base = if is_holiday {
            table.holiday[idx]
        } else {
            table.labour[idx]
        };
        if projected {
            round(base * (1.0 + GENERAL_INCREASE_2027))
        } else {
            base
        }
    };
    let projection_rule = if projected {
        Some("guardUpdate2027")
    } else {
        None
    };

    if is_special_mode(mode) {
        if date.len() < 10 || !is_special_day_key(&date[5..]) {
            return RateInfo {
                rate: None,
                shift_amount: None,
                status: "manual",
                source: None,
                special_rule: None,
                projection_rule: None,
                from: None,
                reason: Some(
                    "Para esta fecha no consta tarifa MIR especial automática. Revisa el día o introduce una tarifa contrastada."
                        .to_string(),
                ),
            };
        }
        if hours == 24.0 && (date == "2026-01-01" || date == "2026-01-06") {
            let factor = if mode == "special" { 1.0 } else { 0.5 };
            let shift_amount = round(SPECIAL_SHIFT_JAN_2026[idx] * factor);
            return RateInfo {
                rate: Some(shift_amount / 24.0),
                shift_amount: Some(shift_amount),
                status: "publicada",
                source: Some("salary"),
                special_rule: None,
                projection_rule: None,
                from: Some("2026-01-01".to_string()),
                reason: None,
            };
        }
        let mult = if mode == "special" { 2.0 } else { 1.0 };
        return RateInfo {
            rate: Some(hourly(true) * mult),
            shift_amount: None,
            status: if projected { "provisional" } else { "derivada" },
            source: Some(table.source),
            special_rule: Some("specialGuards"),
            projection_rule,
            from: Some(table.from.to_string()),
            reason: None,
        };
    }

    let located = mode.starts_with("located");
    let is_holiday = mode.to_ascii_lowercase().contains("holiday");
    let rate = hourly(is_holiday) * if located { 0.5 } else { 1.0 };
    RateInfo {
        rate: Some(rate),
        shift_amount: None,
        status: if projected {
            "provisional"
        } else {
            table.status
        },
        source: Some(table.source),
        special_rule: None,
        projection_rule,
        from: Some(table.from.to_string()),
        reason: None,
    }
}

fn push_unique(list: &mut Vec<String>, msg: String) {
    if !list.contains(&msg) {
        list.push(msg);
    }
}

pub fn validate(state: &AppState) -> Vec<String> {
    let mut errors = Vec::new();
    if state.version != 1 {
        return vec!["La configuración está incompleta o contiene datos no válidos.".to_string()];
    }
    if !is_valid_month(&state.month) {
        push_unique(
            &mut errors,
            "Elige un mes entre enero de 2026 y diciembre de 2027.".to_string(),
        );
    }
    let dates = &state.profile.grade_dates;
    if !state.profile.end_date.is_empty()
        && (!valid_date(&state.profile.end_date)
            || state.profile.end_date.as_str() < dates[0].as_str())
    {
        push_unique(
            &mut errors,
            "Revisa la fecha de fin de residencia.".to_string(),
        );
    }
    if dates[0].is_empty() || dates.iter().any(|d| !d.is_empty() && !valid_date(d)) {
        push_unique(
            &mut errors,
            "Revisa las fechas de inicio de cada curso.".to_string(),
        );
    }
    let mut previous = "";
    let mut gap = false;
    for date in dates {
        if date.is_empty() {
            gap = true;
            continue;
        }
        if gap || date.as_str() <= previous {
            push_unique(
                &mut errors,
                "Los cursos deben tener fechas consecutivas y crecientes, sin huecos.".to_string(),
            );
        }
        previous = date.as_str();
    }
    if !matches!(state.delay, 0..=2) {
        push_unique(
            &mut errors,
            "El retraso de pago debe ser 0, 1 o 2 meses.".to_string(),
        );
    }

    let check = |errors: &mut Vec<String>, value: f64, label: &str, max: f64| {
        if !value.is_finite() || value < 0.0 || value > max {
            push_unique(
                errors,
                format!("Revisa {label}: debe ser un número entre 0 y {max}."),
            );
        }
    };
    let check_cents = |errors: &mut Vec<String>, value: Option<f64>, label: &str| {
        if let Some(v) = value {
            if v.is_finite() && round(v) != v {
                push_unique(
                    errors,
                    format!("Revisa {label}: admite hasta dos decimales."),
                );
            }
        }
    };

    for (date, entry) in &state.special_days {
        let label = if valid_date(date) {
            format!("{} de {}", special_day_label(date), &date[0..4])
        } else {
            date.clone()
        };
        if !entry.mode.is_empty() && !is_special_mode(&entry.mode) {
            push_unique(&mut errors, format!("Revisa la guardia del {label}."));
        }
        if !entry.mode.is_empty() {
            check(
                &mut errors,
                entry.hours,
                &format!("horas del {label}"),
                24.0,
            );
        }
    }

    check(
        &mut errors,
        state.hours.labour,
        "horas de guardias laborables",
        744.0,
    );
    check(
        &mut errors,
        state.hours.holiday,
        "horas de guardias festivas",
        744.0,
    );

    let o = &state.overrides;
    for (label, value, max) in [
        ("IRPF manual", o.tax, 100.0),
        ("Seguridad Social manual", o.ss, 1_000_000.0),
        ("ajuste de sueldo base", o.salary, 1_000_000.0),
        (
            "ajuste de complemento de formación",
            o.training,
            1_000_000.0,
        ),
        ("ajuste de paga extra", o.extra, 1_000_000.0),
        ("ajuste de prorrata de pagas extra", o.prorata, 1_000_000.0),
        ("ajuste de guardias laborables", o.labour, 1_000_000.0),
        ("ajuste de guardias festivas", o.holiday, 1_000_000.0),
        (
            "ajuste de guardia especial presencial",
            o.special,
            1_000_000.0,
        ),
        (
            "ajuste de guardia especial localizada",
            o.located_special,
            1_000_000.0,
        ),
    ] {
        if let Some(v) = value {
            check(&mut errors, v, label, max);
        }
    }

    let f = &state.profile.forecast;
    for (label, value) in [
        ("previsión de guardias laborables", f.labour),
        ("previsión de guardias festivas", f.holiday),
        (
            "previsión de guardias localizadas laborables",
            f.located_labour,
        ),
        (
            "previsión de guardias localizadas festivas",
            f.located_holiday,
        ),
        ("previsión de bruto de días especiales", f.special_gross),
        ("previsión de otros devengos", f.other_gross),
    ] {
        check(&mut errors, value, label, 1_000_000.0);
    }
    for (label, value) in [
        ("bruto anual previsto", f.gross_override),
        ("Seguridad Social anual prevista", f.ss_override),
    ] {
        if let Some(v) = value {
            check(&mut errors, v, label, 1_000_000.0);
        }
    }

    let acc = &state.profile.accumulated;
    if acc.enabled {
        check(&mut errors, acc.gross, "bruto acumulado", 1_000_000.0);
        check(
            &mut errors,
            acc.withheld,
            "IRPF retenido acumulado",
            1_000_000.0,
        );
        if o.tax.is_none()
            && is_valid_month(&state.month)
            && acc.year != state.month[0..4].parse::<i32>().unwrap_or(0)
        {
            push_unique(
                &mut errors,
                "Los acumulados pertenecen a otro año. Cámbialos o desactívalos.".to_string(),
            );
        }
    }

    if state.vacation.enabled {
        check(
            &mut errors,
            state.vacation.average,
            "media vacacional",
            1_000_000.0,
        );
        check(
            &mut errors,
            state.vacation.fraction,
            "fracción de vacaciones",
            1.0,
        );
    }
    check(
        &mut errors,
        state.other_gross,
        "otros devengos",
        1_000_000.0,
    );
    check(
        &mut errors,
        state.other_deductions,
        "otros descuentos",
        1_000_000.0,
    );

    for (label, value) in [
        ("IRPF manual", o.tax),
        ("Seguridad Social manual", o.ss),
        ("ajuste de sueldo base", o.salary),
        ("ajuste de complemento de formación", o.training),
        ("ajuste de paga extra", o.extra),
        ("ajuste de prorrata de pagas extra", o.prorata),
    ] {
        check_cents(&mut errors, value, label);
    }
    for (label, value) in [
        (
            "previsión de bruto de días especiales",
            Some(f.special_gross),
        ),
        ("previsión de otros devengos", Some(f.other_gross)),
        ("bruto anual previsto", f.gross_override),
        ("Seguridad Social anual prevista", f.ss_override),
    ] {
        check_cents(&mut errors, value, label);
    }
    if acc.enabled {
        check_cents(&mut errors, Some(acc.gross), "bruto acumulado");
        check_cents(&mut errors, Some(acc.withheld), "IRPF retenido acumulado");
    }
    if state.vacation.enabled {
        check_cents(
            &mut errors,
            Some(state.vacation.average),
            "media vacacional",
        );
    }
    check_cents(&mut errors, Some(state.other_gross), "otros devengos");
    check_cents(
        &mut errors,
        Some(state.other_deductions),
        "otros descuentos",
    );

    if state.profile.unemployment_rate != 1.55 && state.profile.unemployment_rate != 1.6 {
        push_unique(&mut errors, "Revisa el tipo de desempleo.".to_string());
    }
    if state.profile.situation != "2" && state.profile.situation != "3" {
        push_unique(
            &mut errors,
            "Selecciona una situación fiscal admitida.".to_string(),
        );
    }

    if state.rows.len() > 100 {
        push_unique(
            &mut errors,
            "No puedes añadir más de 100 tramos de guardia.".to_string(),
        );
    }

    for row in &state.rows {
        if !valid_date(&row.date) || &row.date[0..7] > state.month.as_str() {
            push_unique(
                &mut errors,
                "Cada tramo debe tener una fecha trabajada válida, anterior o igual al mes de cobro."
                    .to_string(),
            );
        }
        if mode_label(&row.mode).is_none() {
            push_unique(&mut errors, "Modalidad de guardia no válida.".to_string());
        }
        check(&mut errors, row.hours, "horas del tramo", 744.0);
        if let Some(rate) = row.rate {
            check(&mut errors, rate, "tarifa del tramo", 1_000_000.0);
        }
    }

    errors
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardRowComputed {
    pub date: String,
    pub mode: String,
    pub hours: f64,
    pub grade: u8,
    pub rate: Option<f64>,
    pub shift_amount: Option<f64>,
    pub gross: Option<f64>,
    pub status: &'static str,
    pub source: Option<&'static str>,
    pub special_rule: Option<&'static str>,
    pub projection_rule: Option<&'static str>,
    pub from: Option<String>,
    pub reason: Option<String>,
    pub aggregate: bool,
    pub special_day: bool,
}

pub fn guard_rows(state: &AppState) -> Vec<GuardRowComputed> {
    let worked = add_month(&state.month, -state.delay);
    let active = active_grades_in(&worked, &state.profile);
    let date = active
        .first_active_date
        .unwrap_or_else(|| format!("{worked}-01"));

    let mut pending: Vec<(String, String, f64, Option<f64>, bool, bool)> = Vec::new();
    for mode in ["labour", "holiday"] {
        let hours = if mode == "labour" {
            state.hours.labour
        } else {
            state.hours.holiday
        };
        pending.push((
            date.clone(),
            mode.to_string(),
            hours,
            state.overrides.by_mode(mode),
            true,
            false,
        ));
    }

    for day in special_days_in(&worked, &state.profile) {
        if let Some(entry) = state.special_days.get(&day) {
            if !entry.mode.is_empty() {
                pending.push((
                    day,
                    entry.mode.clone(),
                    entry.hours,
                    state.overrides.by_mode(&entry.mode),
                    false,
                    true,
                ));
            }
        }
    }

    for row in &state.rows {
        pending.push((
            row.date.clone(),
            row.mode.clone(),
            row.hours,
            row.rate,
            false,
            false,
        ));
    }

    pending
        .into_iter()
        .filter(|(_, _, hours, _, _, _)| *hours > 0.0)
        .map(
            |(row_date, mode, hours, manual_rate, aggregate, special_day)| {
                let grade = grade_on(&row_date, &state.profile);
                let info = rate_for(
                    &row_date,
                    grade,
                    &mode,
                    manual_rate,
                    hours,
                    state.project_guard_increase_2027,
                );
                let gross = info
                    .shift_amount
                    .or_else(|| info.rate.map(|r| round(hours * r)));
                GuardRowComputed {
                    date: row_date,
                    mode,
                    hours,
                    grade,
                    rate: info.rate,
                    shift_amount: info.shift_amount,
                    gross,
                    status: info.status,
                    source: info.source,
                    special_rule: info.special_rule,
                    projection_rule: info.projection_rule,
                    from: info.from,
                    reason: info.reason,
                    aggregate,
                    special_day,
                }
            },
        )
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ContributionTotals {
    pub common: f64,
    pub unemployment: f64,
    pub training: f64,
    pub mei: f64,
    pub solidarity: f64,
    pub total: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContributionPart {
    pub month: String,
    pub kind: &'static str,
    pub cc_base: f64,
    pub at_base: f64,
    pub common: f64,
    pub unemployment: f64,
    pub training: f64,
    pub mei: f64,
    pub solidarity: f64,
    pub solidarity_bases: [f64; 3],
    pub solidarity_amounts: [f64; 3],
    pub total: f64,
    pub parameters: ContributionParameters,
    pub before_total: Option<f64>,
    pub after_total: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonthlyRaw {
    pub fixed: FixedForMonth,
    pub rows: Vec<GuardRowComputed>,
    pub guards: f64,
    pub ordinary_guards: f64,
    pub special_guards: f64,
    pub extra: f64,
    pub vacation: f64,
    pub prorata: f64,
    pub parts: Vec<ContributionPart>,
    pub contributions: ContributionTotals,
    pub ss: f64,
    pub gross: f64,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

pub fn monthly_raw(state: &AppState) -> MonthlyRaw {
    let year = state.month[0..4].parse::<i32>().unwrap_or(2026);
    let p = &state.profile;
    let o = &state.overrides;
    let fixed = fixed_for(&state.month, p, o);
    let rows = guard_rows(state);
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    for r in &rows {
        if r.gross.is_none() {
            if let Some(reason) = &r.reason {
                errors.push(reason.clone());
            }
        }
    }

    let guards = round(rows.iter().map(|r| r.gross.unwrap_or(0.0)).sum::<f64>());
    let special_guards = round(
        rows.iter()
            .filter(|r| SPECIAL_MODES.contains(&r.mode.as_str()))
            .map(|r| r.gross.unwrap_or(0.0))
            .sum::<f64>(),
    );
    let ordinary_guards = round(guards - special_guards);
    let extra = o.extra.unwrap_or_else(|| extra_for(&state.month, p, o));
    let vacation = if state.vacation.enabled {
        round(state.vacation.average * state.vacation.fraction)
    } else {
        0.0
    };
    let prorata = o.prorata.unwrap_or_else(|| {
        if fixed.active_days > 0 {
            prorata_for(&state.month, p, o)
        } else {
            0.0
        }
    });

    let mut grouped: BTreeMap<String, f64> = BTreeMap::new();
    for row in &rows {
        let m = row.date[0..7].to_string();
        let entry = grouped.entry(m).or_insert(0.0);
        *entry = round(*entry + row.gross.unwrap_or(0.0));
    }

    let current = contribution_for(ContributionInput {
        fixed: fixed.total,
        prorata,
        other: vacation + state.other_gross,
        guards: *grouped.get(&state.month).unwrap_or(&0.0),
        year,
        unemployment_rate: p.unemployment_rate,
        contribution_days: Some(fixed.contribution_days),
    })
    .expect("validación previa de cotización actual");

    let mut parts = vec![ContributionPart {
        month: state.month.clone(),
        kind: "Mes actual",
        cc_base: current.cc_base,
        at_base: current.at_base,
        common: current.common,
        unemployment: current.unemployment,
        training: current.training,
        mei: current.mei,
        solidarity: current.solidarity,
        solidarity_bases: current.solidarity_bases,
        solidarity_amounts: current.solidarity_amounts,
        total: current.total,
        parameters: current.parameters,
        before_total: None,
        after_total: None,
    }];

    for (month, month_gross) in &grouped {
        if month == &state.month {
            continue;
        }
        if month.as_str() < "2026-01" {
            if *month_gross > 0.0 {
                if o.ss.is_none() {
                    errors.push(
                        "Guardias anteriores a 2026: introduce las cotizaciones totales manuales de esta nómina."
                            .to_string(),
                    );
                }
                warnings.push(
                    "La cotización de las guardias anteriores a 2026 requiere datos del período original."
                        .to_string(),
                );
            }
            continue;
        }
        let default_o = Overrides::default();
        let previous = fixed_for(month, p, &default_o);
        let prior_prorata = prorata_for(month, p, &default_o);
        let inc = contribution_increment(ContributionInput {
            fixed: previous.total,
            prorata: prior_prorata,
            other: 0.0,
            guards: *month_gross,
            year: month[0..4].parse::<i32>().unwrap_or(2026),
            unemployment_rate: p.unemployment_rate,
            contribution_days: Some(previous.contribution_days),
        })
        .expect("validación previa de incremento");
        parts.push(ContributionPart {
            month: month.clone(),
            kind: "Incremento por guardias",
            cc_base: inc.cc_base,
            at_base: inc.at_base,
            common: inc.common,
            unemployment: inc.unemployment,
            training: inc.training,
            mei: inc.mei,
            solidarity: inc.solidarity,
            solidarity_bases: inc.solidarity_bases,
            solidarity_amounts: inc.solidarity_amounts,
            total: inc.total,
            parameters: inc.parameters,
            before_total: Some(inc.before.total),
            after_total: Some(inc.after.total),
        });
    }

    let mut contributions = ContributionTotals::default();
    for part in &parts {
        contributions.common = round(contributions.common + part.common);
        contributions.unemployment = round(contributions.unemployment + part.unemployment);
        contributions.training = round(contributions.training + part.training);
        contributions.mei = round(contributions.mei + part.mei);
        contributions.solidarity = round(contributions.solidarity + part.solidarity);
        contributions.total = round(contributions.total + part.total);
    }

    let ss = o.ss.unwrap_or(contributions.total);
    let gross = round(fixed.total + guards + extra + vacation + state.other_gross);

    if fixed.active_days > 0 && fixed.active_days < fixed.days {
        warnings.push(
            "Alta o cese durante el mes: fijo proporcional a los días naturales de alta y topes de cotización ajustados a esos días."
                .to_string(),
        );
    }
    if fixed.active_days == 0 && (vacation + state.other_gross + prorata) > 0.0 && o.ss.is_none() {
        errors.push(
            "Hay devengos sin período de alta en el mes de cobro. Introduce las cotizaciones totales de la nómina."
                .to_string(),
        );
    }
    if !p.end_date.is_empty() && state.month == p.end_date[0..7] {
        warnings.push(
            "Mes de cese. Añade la parte pendiente de paga extra y los demás conceptos del finiquito según la liquidación de tu centro."
                .to_string(),
        );
    }
    if rows
        .iter()
        .any(|r| r.aggregate && active_grades_in(&r.date[0..7], p).grades.len() > 1)
    {
        errors.push(
            "Hay un cambio de curso en el mes trabajado. Pon las horas generales a cero y reparte las horas en tramos con fecha antes y después del cambio."
                .to_string(),
        );
    }
    if extra > 0.0 && o.extra.is_none() {
        warnings.push(
            "Paga extra provisional: se ponderan los cursos de diciembre–mayo o junio–noviembre por días, a importes de la fecha de paga. Confirma el período con tu centro o ajusta el importe."
                .to_string(),
        );
    }
    if o.ss.is_none() {
        warnings.push(
            "Cotización estimada: prorrata provisional = dos mensualidades del fijo vigente / 12 (devengo anualizado). Los incrementos de guardias se imputan a su mes trabajado; otros devengos previos pueden cambiar sus topes."
                .to_string(),
        );
    }
    if p.unemployment_rate == 1.55 && o.ss.is_none() {
        warnings.push(
            "Desempleo: aplicas el 1,55 % de trabajador por un supuesto específico, como discapacidad reconocida de al menos el 33 %. El contrato MIR temporal ordinario tiene el 1,60 % en 2026."
                .to_string(),
        );
    }
    if year == 2027 {
        warnings.push(
            "Proyección 2027: sueldo base estimado con el incremento estatal del 4,5 % sobre la tabla de 2026, pendiente del cierre del IPC y de la tabla SERMAS. Tope máximo de cotización publicado en el RDL 46/2026 (5.340,90 €) y tipos prorrogados; bases mínimas y reparto de solidaridad pendientes de orden anual. IRPF según algoritmo AEAT 2027 publicado (16/12/2026). MEI y mínimos formativos tienen reglas publicadas."
                .to_string(),
        );
    }
    if state
        .rows
        .iter()
        .any(|row| is_special_mode(&row.mode) && row.hours > 0.0)
    {
        warnings.push(
            "Hay tramos con modalidad especial de una versión anterior. Los días especiales tienen ahora su propio bloque cuando el mes trabajado es diciembre o enero: no repitas esas guardias."
                .to_string(),
        );
    }
    if rows.iter().any(|row| row.projection_rule.is_some()) {
        warnings.push(
            "Guardias 2027: estimación con un 4,5 % sobre la tabla de julio del BOCM, pendiente de la tabla definitiva del SERMAS. Puedes comparar sin esta actualización en el selector de guardias."
                .to_string(),
        );
    }
    if state.month.as_str() >= "2027-09" {
        warnings.push(
            "Desde septiembre de 2027 cambia la normativa de jornada. Estas horas mensuales no certifican descansos ni límites por guardia y no se recortan automáticamente."
                .to_string(),
        );
    }

    MonthlyRaw {
        fixed,
        rows,
        guards,
        ordinary_guards,
        special_guards,
        extra,
        vacation,
        prorata,
        parts,
        contributions,
        ss,
        gross,
        warnings,
        errors,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnnualForecast {
    pub active_months: usize,
    pub gross: f64,
    pub ss: f64,
    pub automatic_gross: f64,
    pub automatic_ss: f64,
}

/// Previsión anual fiel a `annualForecast()` de `mi-nomina-mir-madrid-lite`.
pub fn annual_forecast(state: &AppState) -> AnnualForecast {
    let year = state.month[0..4].parse::<i32>().unwrap_or(2026);
    let p = &state.profile;
    let f = &p.forecast;
    let end_cmp = if p.end_date.is_empty() {
        "9999-12-31"
    } else {
        p.end_date.as_str()
    };
    let active_in = |cal_year: i32| -> Vec<String> {
        (1..=12)
            .map(|i| format!("{cal_year:04}-{i:02}"))
            .filter(|month| {
                let first = format!("{month}-01");
                let last = format!("{month}-{:02}", month_days(month));
                first.as_str() <= end_cmp && last.as_str() >= p.grade_dates[0].as_str()
            })
            .collect()
    };

    let active = active_in(year);
    let previous_active = active_in(year - 1);
    let default_o = Overrides::default();
    let mut gross = 0.0;
    let mut ss = 0.0;

    for i in 1..=12 {
        let month = format!("{year:04}-{i:02}");
        let fixed = fixed_for(&month, p, &default_o);
        let worked = add_month(&month, -state.delay);
        let worked_months = if worked[0..4] == month[0..4] {
            &active
        } else {
            &previous_active
        };
        let worked_days_count = month_days(&worked);
        let active_days = (1..=worked_days_count)
            .filter(|d| grade_on(&format!("{worked}-{d:02}"), p) > 0)
            .count();

        let mut guards = 0.0;
        if worked.as_str() >= "2026-01" && active_days > 0 {
            let wm_len = worked_months.len() as f64;
            let modes = [
                ("labour", f.labour),
                ("holiday", f.holiday),
                ("locatedLabour", f.located_labour),
                ("locatedHoliday", f.located_holiday),
            ];
            for (mode, annual_hours) in modes {
                let hours = annual_hours / wm_len;
                for day in 1..=worked_days_count {
                    let date = format!("{worked}-{day:02}");
                    let grade = grade_on(&date, p);
                    if grade > 0 {
                        let r = rate_for(
                            &date,
                            grade,
                            mode,
                            None,
                            0.0,
                            state.project_guard_increase_2027,
                        );
                        guards += (hours / active_days as f64) * r.rate.unwrap_or(0.0);
                    }
                }
            }
        }
        guards = round(guards);

        let other = if active.contains(&month) {
            (f.special_gross + f.other_gross) / active.len().max(1) as f64
        } else {
            0.0
        };
        let extra = extra_for(&month, p, &default_o);
        gross += fixed.total + extra + guards + other;

        if fixed.active_days > 0 {
            let cur = contribution_for(ContributionInput {
                fixed: fixed.total,
                prorata: prorata_for(&month, p, &default_o),
                other,
                guards: if state.delay == 0 { guards } else { 0.0 },
                year,
                unemployment_rate: p.unemployment_rate,
                contribution_days: Some(fixed.contribution_days),
            })
            .expect("validación previa en annual_forecast");
            ss += cur.total;
        }
        if state.delay > 0 && guards > 0.0 {
            let prior = fixed_for(&worked, p, &default_o);
            let inc = contribution_increment(ContributionInput {
                fixed: prior.total,
                prorata: prorata_for(&worked, p, &default_o),
                other: (f.special_gross + f.other_gross) / worked_months.len() as f64,
                guards,
                year: worked[0..4].parse::<i32>().unwrap_or(2026),
                unemployment_rate: p.unemployment_rate,
                contribution_days: Some(prior.contribution_days),
            })
            .expect("validación previa de incremento en annual_forecast");
            ss += inc.total;
        }
    }

    if active.is_empty() {
        gross += f.special_gross + f.other_gross;
    }

    let automatic_gross = round(gross);
    let automatic_ss = round(ss);
    AnnualForecast {
        active_months: active.len(),
        gross: f.gross_override.unwrap_or(automatic_gross),
        ss: f.ss_override.unwrap_or(automatic_ss),
        automatic_gross,
        automatic_ss,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalculationResult {
    pub fixed: FixedForMonth,
    pub rows: Vec<GuardRowComputed>,
    pub guards: f64,
    pub ordinary_guards: f64,
    pub special_guards: f64,
    pub extra: f64,
    pub vacation: f64,
    pub prorata: f64,
    pub parts: Vec<ContributionPart>,
    pub contributions: ContributionTotals,
    pub ss: f64,
    pub gross: f64,
    pub annual: Option<AnnualForecast>,
    pub tax: Option<TaxResult>,
    pub rate: f64,
    pub withheld: f64,
    pub net: f64,
    pub other_deductions: f64,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub has_value: bool,
}

impl CalculationResult {
    fn from_errors(errors: Vec<String>) -> Self {
        Self {
            fixed: FixedForMonth {
                salary: 0.0,
                training: 0.0,
                total: 0.0,
                active_days: 0,
                days: 0,
                contribution_days: 0,
            },
            rows: Vec::new(),
            guards: 0.0,
            ordinary_guards: 0.0,
            special_guards: 0.0,
            extra: 0.0,
            vacation: 0.0,
            prorata: 0.0,
            parts: Vec::new(),
            contributions: ContributionTotals::default(),
            ss: 0.0,
            gross: 0.0,
            annual: None,
            tax: None,
            rate: 0.0,
            withheld: 0.0,
            net: 0.0,
            other_deductions: 0.0,
            warnings: Vec::new(),
            errors,
            has_value: false,
        }
    }
}

pub fn calculate(state: &AppState) -> CalculationResult {
    let mut errors = validate(state);
    if !errors.is_empty() {
        return CalculationResult::from_errors(errors);
    }
    if !state.configured {
        return CalculationResult::from_errors(vec![
            "Completa y guarda tu configuración para calcular.".to_string(),
        ]);
    }

    let raw = monthly_raw(state);
    let annual = annual_forecast(state);
    let mut warnings = raw.warnings.clone();
    for e in &raw.errors {
        push_unique(&mut errors, e.clone());
    }

    let accum = &state.profile.accumulated;
    if state.overrides.tax.is_none() && !state.profile.supported {
        push_unique(
            &mut errors,
            "Tu situación fiscal no está cubierta. Introduce un porcentaje de IRPF manual."
                .to_string(),
        );
    }
    let min_annual = round(raw.gross + if accum.enabled { accum.gross } else { 0.0 });
    if state.overrides.tax.is_none() && annual.gross < min_annual {
        push_unique(
            &mut errors,
            "La previsión anual debe cubrir esta nómina y el bruto ya acumulado. Corrige la previsión o introduce un IRPF manual."
                .to_string(),
        );
    }
    if state.overrides.tax.is_none() && annual.ss > annual.gross {
        push_unique(
            &mut errors,
            "Las cotizaciones anuales no pueden superar el bruto anual.".to_string(),
        );
    }
    if annual.active_months == 0
        && (state.profile.forecast.special_gross + state.profile.forecast.other_gross) > 0.0
        && state.profile.forecast.ss_override.is_none()
        && state.overrides.tax.is_none()
    {
        push_unique(
            &mut errors,
            "Sin meses activos, introduce las cotizaciones anuales manuales de los ingresos previstos."
                .to_string(),
        );
    }
    if state.overrides.tax.is_none()
        && accum.enabled
        && (accum.gross >= annual.gross || accum.withheld > accum.gross)
    {
        push_unique(
            &mut errors,
            "Revisa los acumulados: debe quedar bruto pendiente y las retenciones no pueden superar lo cobrado."
                .to_string(),
        );
    }

    if !errors.is_empty() {
        return CalculationResult {
            fixed: raw.fixed,
            rows: raw.rows,
            guards: raw.guards,
            ordinary_guards: raw.ordinary_guards,
            special_guards: raw.special_guards,
            extra: raw.extra,
            vacation: raw.vacation,
            prorata: raw.prorata,
            parts: raw.parts,
            contributions: raw.contributions,
            ss: raw.ss,
            gross: raw.gross,
            annual: Some(annual),
            tax: None,
            rate: 0.0,
            withheld: 0.0,
            net: 0.0,
            other_deductions: state.other_deductions,
            warnings,
            errors,
            has_value: false,
        };
    }

    let year = state.month[0..4].parse::<i32>().unwrap_or(2026);
    let tax = estimate_tax(&TaxInput {
        year,
        gross: annual.gross,
        contributions: annual.ss,
        situation: state.profile.situation.clone(),
        minimum_rate: 15.0,
        accumulated_gross: if accum.enabled { accum.gross } else { 0.0 },
        accumulated_withheld: if accum.enabled { accum.withheld } else { 0.0 },
        regularize: accum.enabled,
    })
    .expect("validación previa fiscal");

    let rate = state.overrides.tax.unwrap_or(tax.rate);
    let withheld = round(raw.gross * rate / 100.0);
    let net = round(raw.gross - raw.ss - withheld - state.other_deductions);

    if accum.enabled && state.overrides.tax.is_none() {
        push_unique(
            &mut warnings,
            "IRPF con acumulados: estimación del porcentaje restante. No reproduce todas las causas y límites de una regularización legal de la AEAT."
                .to_string(),
        );
    }
    if state.overrides.tax.is_none() {
        push_unique(
            &mut warnings,
            "IRPF: estimación según el algoritmo de retenciones AEAT para el supuesto admitido, con mínimo del 15 % por relación laboral especial."
                .to_string(),
        );
    }
    if year == 2026 && state.delay > 0 {
        push_unique(
            &mut warnings,
            "Previsión fiscal 2026: incorpora los cobros de guardias de 2025 en «Otros ingresos anuales», o ajusta el bruto y cotizaciones anuales. No se inventan tarifas anteriores."
                .to_string(),
        );
    }
    if state.month.starts_with("2027") && state.delay > 0 {
        push_unique(
            &mut warnings,
            "Previsión fiscal 2027: para las guardias cobradas con retraso desde 2026 se utiliza el mismo patrón anual, distribuido entre los meses activos de 2026. Si difiere, ajusta la previsión."
                .to_string(),
        );
    }
    if !raw.rows.is_empty()
        || state.other_gross > 0.0
        || state.vacation.enabled
        || state.overrides.any_some()
    {
        push_unique(
            &mut warnings,
            "Las horas y los ajustes de esta nómina se aplican al mes seleccionado. Actualiza también el patrón anual si cambian tus ingresos o cotizaciones previstos."
                .to_string(),
        );
    }
    if annual.gross < raw.gross {
        push_unique(
            &mut warnings,
            "El bruto de este mes supera la previsión anual: revisa tu previsión fiscal."
                .to_string(),
        );
    }

    let result = CalculationResult {
        fixed: raw.fixed,
        rows: raw.rows,
        guards: raw.guards,
        ordinary_guards: raw.ordinary_guards,
        special_guards: raw.special_guards,
        extra: raw.extra,
        vacation: raw.vacation,
        prorata: raw.prorata,
        parts: raw.parts,
        contributions: raw.contributions,
        ss: raw.ss,
        gross: raw.gross,
        annual: Some(annual),
        tax: Some(tax),
        rate,
        withheld,
        net,
        other_deductions: state.other_deductions,
        warnings,
        errors: Vec::new(),
        has_value: true,
    };

    if !receipt_balances(&result, state) {
        return CalculationResult::from_errors(vec![
            "Los conceptos y las deducciones no concilian al céntimo. Revisa los datos."
                .to_string(),
        ]);
    }
    result
}
