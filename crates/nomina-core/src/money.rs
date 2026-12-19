use crate::engine::CalculationResult;
use crate::state::AppState;

/// Límite exacto de enteros IEEE-754 (2^52): por encima la tolerancia relativa
/// sumaría ≥ 1 céntimo a valores que ya son exactos.
pub(crate) const EXACT_INT_LIMIT: f64 = 4_503_599_627_370_496.0;

#[inline]
pub(crate) fn scale_and_round_abs(value: f64) -> Option<f64> {
    if !value.is_finite() {
        return None;
    }
    let scaled = value.abs() * 100.0;
    if !scaled.is_finite() {
        return None;
    }
    let rounded = if scaled < EXACT_INT_LIMIT {
        (scaled + 4.0 * f64::EPSILON * scaled.max(1.0)).round()
    } else {
        scaled.round()
    };
    Some(rounded)
}

/// Half-up simétrico a céntimos. La tolerancia relativa de unas pocas ULP corrige
/// únicamente ruido IEEE754 alrededor de x.xx5 (p. ej. 1000.10 × 15 %).
/// No usar para la cuota fiscal intermedia: AEAT exige conservar su precisión.
pub fn round(value: f64) -> f64 {
    round_checked(value).expect("Importe no finito.")
}

/// Versión que devuelve error en lugar de hacer panic si el valor o su escalado no es finito.
pub fn round_checked(value: f64) -> Result<f64, String> {
    let rounded_abs = scale_and_round_abs(value).ok_or_else(|| "Importe no finito.".to_string())?;
    let rounded = rounded_abs / 100.0;
    let signed = if value < 0.0 { -rounded } else { rounded };
    Ok(if signed == 0.0 { 0.0 } else { signed })
}

#[inline]
pub fn to_cents(value: f64) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    let Some(rounded_abs) = scale_and_round_abs(value) else {
        return if value < 0.0 { i64::MIN } else { i64::MAX };
    };
    let signed = if value < 0.0 {
        -rounded_abs
    } else {
        rounded_abs
    };
    signed as i64
}

/// Comprueba las partidas que se presentan en el recibo, ya liquidadas a céntimos.
/// Una cuota manual sustituye a la cuota automática entera.
pub fn receipt_balances(result: &CalculationResult, state: &AppState) -> bool {
    let guards: i64 = result
        .rows
        .iter()
        .map(|row| to_cents(row.gross.unwrap_or(0.0)))
        .sum();
    let earnings = to_cents(result.fixed.salary)
        + to_cents(result.fixed.training)
        + to_cents(result.guards)
        + to_cents(result.extra)
        + to_cents(result.vacation)
        + to_cents(state.other_gross);
    let deductions =
        to_cents(result.ss) + to_cents(result.withheld) + to_cents(result.other_deductions);
    let contribution = match state.overrides.ss {
        None => {
            to_cents(result.contributions.common)
                + to_cents(result.contributions.unemployment)
                + to_cents(result.contributions.training)
                + to_cents(result.contributions.mei)
                + to_cents(result.contributions.solidarity)
        }
        Some(manual_ss) => to_cents(manual_ss),
    };

    guards == to_cents(result.guards)
        && earnings == to_cents(result.gross)
        && contribution == to_cents(result.ss)
        && to_cents(round(result.gross * result.rate / 100.0)) == to_cents(result.withheld)
        && earnings - deductions == to_cents(result.net)
}
