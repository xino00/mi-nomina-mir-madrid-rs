//! Formateo español de importes, fechas y resumen de recibo para portapapeles.

use crate::engine::{active_grades_in, is_valid_month, CalculationResult};
use crate::rules::SPECIAL_MODES;
use crate::state::AppState;

fn group_thousands(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub fn format_eur(value: f64) -> String {
    let cents = (value * 100.0).round() as i64;
    let negative = cents < 0;
    let abs = cents.unsigned_abs();
    let euros = abs / 100;
    let rem = abs % 100;
    let sign = if negative { "−" } else { "" };
    format!("{sign}{},{rem:02}\u{a0}€", group_thousands(&euros.to_string()))
}

pub fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    let clean = if value == 0.0 { 0.0 } else { value };
    let s = format!("{clean}");
    let (neg, unsigned) = match s.strip_prefix('-') {
        Some(rest) => ("−", rest),
        None => ("", s.as_str()),
    };
    if let Some((int_part, frac)) = unsigned.split_once('.') {
        format!("{neg}{},{frac}", group_thousands(int_part))
    } else {
        format!("{neg}{}", group_thousands(unsigned))
    }
}

pub fn format_month_label(month: &str) -> String {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
    {
        return "Mes pendiente".to_string();
    }
    let name = match &month[5..7] {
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
        _ => return "Mes pendiente".to_string(),
    };
    format!("{name} de {}", &month[0..4])
}

pub fn format_review_date(iso: &str) -> String {
    if iso.len() < 10 {
        return iso.to_string();
    }
    let day = iso[8..10].parse::<u32>().unwrap_or(0);
    let mon = match &iso[5..7] {
        "01" => "ene",
        "02" => "feb",
        "03" => "mar",
        "04" => "abr",
        "05" => "may",
        "06" => "jun",
        "07" => "jul",
        "08" => "ago",
        "09" => "sep",
        "10" => "oct",
        "11" => "nov",
        "12" => "dic",
        _ => "",
    };
    format!("{day} {mon} {}", &iso[0..4])
}

pub fn format_grade_text(state: &AppState) -> String {
    if !is_valid_month(&state.month) {
        return "R—".to_string();
    }
    let grades = active_grades_in(&state.month, &state.profile).grades;
    match grades.as_slice() {
        [] => "R—".to_string(),
        [g] => format!("R{g}"),
        [first, .., last] => format!("R{first} → R{last}"),
    }
}

pub fn parse_decimal_strict(text: &str, nullable: bool) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return if nullable { None } else { Some(f64::NAN) };
    }
    let normalized = trimmed.replace(',', ".");
    match normalized.parse::<f64>() {
        Ok(v) if v.is_finite() => Some(v),
        _ => Some(f64::NAN),
    }
}

pub fn format_receipt_text(result: &CalculationResult, state: &AppState) -> String {
    let mut lines = vec![
        format!(
            "Recibo de nómina MIR Madrid — {} ({})",
            format_month_label(&state.month),
            format_grade_text(state)
        ),
        format!("Sueldo: {}", format_eur(result.fixed.salary)),
        format!("Complemento formativo: {}", format_eur(result.fixed.training)),
        format!("Guardias: {}", format_eur(result.ordinary_guards)),
    ];
    if result.rows.iter().any(|r| SPECIAL_MODES.contains(&r.mode.as_str())) {
        lines.push(format!(
            "Guardias de días especiales: {}",
            format_eur(result.special_guards)
        ));
    }
    if result.extra > 0.0 || state.overrides.extra.is_some() {
        lines.push(format!("Paga extra: {}", format_eur(result.extra)));
    }
    if state.vacation.enabled {
        lines.push(format!(
            "Compensación vacacional: {}",
            format_eur(result.vacation)
        ));
    }
    if state.other_gross > 0.0 {
        lines.push(format!(
            "Otros devengos: {}",
            format_eur(state.other_gross)
        ));
    }
    lines.push(format!("Total devengado: {}", format_eur(result.gross)));
    lines.push(format!(
        "IRPF ({} %): −{}",
        format_number(result.rate),
        format_eur(result.withheld)
    ));
    lines.push(format!("Cotizaciones SS: −{}", format_eur(result.ss)));
    if state.other_deductions > 0.0 {
        lines.push(format!(
            "Otros descuentos: −{}",
            format_eur(state.other_deductions)
        ));
    }
    lines.push(format!("Líquido a percibir: {}", format_eur(result.net)));
    lines.join("\n")
}
