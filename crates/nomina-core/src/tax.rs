//! AEAT ALGORITMO_2026.pdf, Algoritmo Retenciones-2026_10sept.pdf y ALGORITMO_2027.pdf (16/12/2026).
//! Subconjunto peninsular descrito en la interfaz.
//! Retención del trabajo, no cuota de la declaración de renta.

use crate::money::round;

#[inline]
fn trunc(n: f64) -> f64 {
    ((n + 1e-10) * 100.0).trunc() / 100.0
}

pub fn tax_scale(base: f64) -> f64 {
    let caps = [12450.0, 20200.0, 35200.0, 60000.0, 300000.0, f64::INFINITY];
    let rates = [0.19, 0.24, 0.30, 0.37, 0.45, 0.47];
    let mut previous = 0.0;
    let mut total = 0.0;
    for (cap, rate) in caps.iter().zip(rates.iter()) {
        total += (base.min(*cap) - previous).max(0.0) * rate;
        previous = *cap;
    }
    total
}

#[derive(Debug, Clone)]
pub struct TaxInput {
    pub gross: f64,
    pub contributions: f64,
    pub situation: String,
    pub minimum_rate: f64,
    pub accumulated_gross: f64,
    pub accumulated_withheld: f64,
    pub regularize: bool,
    pub year: i32,
}

impl Default for TaxInput {
    fn default() -> Self {
        Self {
            gross: 0.0,
            contributions: 0.0,
            situation: "3".to_string(),
            minimum_rate: 15.0,
            accumulated_gross: 0.0,
            accumulated_withheld: 0.0,
            regularize: false,
            year: 2026,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaxResult {
    pub gross: f64,
    pub contributions: f64,
    pub rnt: f64,
    pub expenses: f64,
    pub reduction: f64,
    pub base: f64,
    pub work_income_relief: f64,
    pub quota: f64,
    pub threshold: f64,
    pub remaining_gross: f64,
    pub previous_withholding: f64,
    pub rate_before_limits: f64,
    pub rate: f64,
    pub annual_withheld: f64,
    pub regularize: bool,
}

pub fn estimate_tax(input: &TaxInput) -> Result<TaxResult, String> {
    for n in [
        input.gross,
        input.contributions,
        input.minimum_rate,
        input.accumulated_gross,
        input.accumulated_withheld,
    ] {
        if !n.is_finite() || n < 0.0 {
            return Err("Dato fiscal no válido.".to_string());
        }
    }
    if (input.situation != "2" && input.situation != "3")
        || input.minimum_rate > 47.0
        || (input.year != 2026 && input.year != 2027)
    {
        return Err("Situación fiscal no admitida.".to_string());
    }

    let rnt = (input.gross - input.contributions).max(0.0);
    let expenses = rnt.min(2000.0);
    // RNT en céntimos evita perder el half-up en 7301.965 por binarios IEEE754.
    let cents = (rnt * 100.0).round() as i64;
    let reduction_cents = if cents <= 1_485_200 {
        730_200
    } else if cents <= 1_767_352 {
        (73_020_000_i64 - 175 * (cents - 1_485_200) + 50).div_euclid(100)
    } else if cents < 1_974_750 {
        (23_643_400_i64 - 114 * (cents - 1_767_352) + 50).div_euclid(100)
    } else {
        0
    };
    let reduction = reduction_cents as f64 / 100.0;
    let base = (rnt - expenses - reduction).max(0.0);
    let threshold = if input.situation == "2" {
        17197.0
    } else {
        15876.0
    };
    let mut quota = (tax_scale(base) - tax_scale(5550.0)).max(0.0);

    // RIRPF art. 85.3 desde 2027 (REDUSMI). Precede al límite del 43 % (art. 85.4).
    let work_income_relief =
        if input.year == 2027 && input.gross > threshold && input.gross < 23171.89 {
            quota.min(1033.58 - 0.20 * (input.gross - 18004.0).max(0.0))
        } else {
            0.0
        };
    quota -= work_income_relief;
    if input.gross <= threshold {
        quota = 0.0;
    } else if input.gross <= 35200.0 {
        quota = quota.min(0.43 * (input.gross - threshold));
    }

    let remaining_gross = if input.regularize {
        round(input.gross - input.accumulated_gross)
    } else {
        input.gross
    };
    let previous_withholding = if input.regularize {
        input.accumulated_withheld
    } else {
        0.0
    };
    let rate_before_limits = if remaining_gross > 0.0 {
        trunc((quota - previous_withholding).max(0.0) / remaining_gross * 100.0)
    } else {
        0.0
    };
    let rate = if input.gross == 0.0 || remaining_gross <= 0.0 {
        0.0
    } else {
        rate_before_limits.max(input.minimum_rate).min(47.0)
    };
    let annual_withheld = round(remaining_gross.max(0.0) * rate / 100.0 + previous_withholding);

    Ok(TaxResult {
        gross: input.gross,
        contributions: input.contributions,
        rnt,
        expenses,
        reduction,
        base,
        work_income_relief,
        quota,
        threshold,
        remaining_gross,
        previous_withholding,
        rate_before_limits,
        rate,
        annual_withheld,
        regularize: input.regularize,
    })
}
