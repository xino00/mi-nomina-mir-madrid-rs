//! Cuotas del trabajador, Régimen General, alta ordinaria MIR (grupo 1).
//! 2026: Orden PJC/297/2026, arts. 1–4, 16, 17 y 33.
//! 2027: RDL 46/2026 (BOE 16/12/2026), arts. 2.1, 3.1–3.3 y DA 2.ª, y LGSS DT 42/43.

use crate::money::round;

const SOURCE_2026: &str = "https://www.boe.es/eli/es/o/2026/03/30/pjc297";
const SOURCE_2027: &str = "https://www.boe.es/eli/es/rdl/2026/12/15/46";
const SOURCE_SMI_2027: &str = "https://www.boe.es/eli/es/rd/2026/11/18/1013";
const SOURCE_LGSS: &str = "https://www.boe.es/buscar/act.php?id=BOE-A-2015-11724";
const SOURCE_MIR: &str = "https://www.seg-social.es/wps/wcm/connect/wss/599102f2-371f-421b-8160-acebd76029a2/2012-11_V1.pdf?MOD=AJPERES";
const SOURCE_DAYS: &str = "https://www.seg-social.es/wps/wcm/connect/wss/b86a3dba-9bce-4c87-9d0c-f357d382a76b/Reglas%2Bpara%2Bdeterminar%2Bel%2Bcontrol%2Bde%2Bbases%2Bcon%2Bajuste%2Bmensual.pdf?MOD=AJPERES";

#[derive(Debug, Clone, Copy)]
pub struct ContributionInput {
    pub fixed: f64,
    pub prorata: f64,
    pub other: f64,
    pub guards: f64,
    pub year: i32,
    pub unemployment_rate: f64,
    pub contribution_days: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContributionStatus {
    pub bases: &'static str,
    pub common: &'static str,
    pub training: &'static str,
    pub unemployment: &'static str,
    pub mei: &'static str,
    pub solidarity: &'static str,
}

impl ContributionStatus {
    pub fn has_provisional(&self) -> bool {
        [
            self.bases,
            self.common,
            self.training,
            self.unemployment,
            self.mei,
            self.solidarity,
        ]
        .contains(&"provisional")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContributionSources {
    pub bases: String,
    pub contribution_days: String,
    pub common: String,
    pub unemployment: String,
    pub training: String,
    pub mei: String,
    pub solidarity: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContributionParameters {
    pub year: i32,
    pub effective_from: String,
    pub contribution_days: i32,
    pub minimum_cc: f64,
    pub minimum_at: f64,
    pub maximum: f64,
    pub common_rate: f64,
    pub unemployment_rate: f64,
    pub training_rate: f64,
    pub mei_rate: f64,
    pub solidarity_rates: [f64; 3],
    pub status: ContributionStatus,
    pub sources: ContributionSources,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContributionResult {
    pub raw: f64,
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
    pub provisional: bool,
    pub parameters: ContributionParameters,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContributionIncrement {
    pub raw: f64,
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
    pub provisional: bool,
    pub parameters: ContributionParameters,
    pub before: ContributionResult,
    pub after: ContributionResult,
}

fn positive_amount(name: &str, value: f64) -> Result<(), String> {
    if !value.is_finite() || value < 0.0 {
        return Err(format!("{name} debe ser un número finito no negativo."));
    }
    Ok(())
}

fn parameters_for(
    year: i32,
    unemployment_rate: f64,
    contribution_days: i32,
) -> Result<ContributionParameters, String> {
    if year != 2026 && year != 2027 {
        return Err("Las cotizaciones automáticas solo admiten 2026 y 2027.".to_string());
    }
    if unemployment_rate != 1.6 && unemployment_rate != 1.55 {
        return Err("El tipo de desempleo debe ser 1,60 % o 1,55 %.".to_string());
    }
    if !(0..=30).contains(&contribution_days) {
        return Err("Los días de cotización mensual deben ser un entero entre 0 y 30.".to_string());
    }

    let monthly_minimum_cc = if year == 2026 {
        1989.30
    } else {
        round(1989.30 * 1286.0 / 1221.0)
    };
    let monthly_minimum_at = if year == 2026 {
        1424.40
    } else {
        round(1286.0 * 14.0 / 12.0)
    };
    let monthly_maximum = if year == 2026 { 5101.20 } else { 5340.90 };
    let days_f = contribution_days as f64;

    let status = ContributionStatus {
        bases: if year == 2026 {
            "publicada"
        } else {
            "provisional"
        },
        common: "publicada",
        training: "publicada",
        unemployment: if unemployment_rate == 1.55 {
            "manual"
        } else {
            "publicada"
        },
        mei: "publicada",
        solidarity: if year == 2026 {
            "publicada"
        } else {
            "provisional"
        },
    };

    let sources = ContributionSources {
        bases: if year == 2026 {
            format!("{SOURCE_2026} (arts. 1–3)")
        } else {
            format!("{SOURCE_2027} (arts. 2.1 y 3.1; tope máximo 5.340,90 €); {SOURCE_SMI_2027} (art. 1); {SOURCE_LGSS} (arts. 19.2–3 y DT 38.ª): mínimo general derivado y grupo 1 proyectado por variación del SMI.")
        },
        contribution_days: format!("{SOURCE_DAYS} (§§ 1 y 6, control de bases con ajuste mensual)"),
        common: if year == 2026 {
            format!("{SOURCE_2026} (art. 4)")
        } else {
            format!("{SOURCE_2027} (DA 2.ª); {SOURCE_2026} (art. 4 prorrogado)")
        },
        unemployment: if year == 2026 {
            format!("{SOURCE_2026} (art. 33.2.a); {SOURCE_MIR} (TGSS, MIR 408/508)")
        } else {
            format!("{SOURCE_2027} (DA 2.ª); {SOURCE_2026} (art. 33.2.a prorrogado); {SOURCE_MIR} (TGSS, MIR 408/508)")
        },
        training: if year == 2026 {
            format!("{SOURCE_2026} (art. 33)")
        } else {
            format!("{SOURCE_2027} (DA 2.ª); {SOURCE_2026} (art. 33 prorrogado)")
        },
        mei: if year == 2026 {
            format!("{SOURCE_2026} (art. 16)")
        } else {
            format!("{SOURCE_2027} (art. 3.2); {SOURCE_LGSS} (DT 43)")
        },
        solidarity: if year == 2026 {
            format!("{SOURCE_2026} (art. 17)")
        } else {
            format!("{SOURCE_2027} (art. 3.3); {SOURCE_LGSS} (DT 42; reparto derivado)")
        },
    };

    Ok(ContributionParameters {
        year,
        effective_from: format!("{year}-01-01"),
        contribution_days,
        minimum_cc: round(monthly_minimum_cc / 30.0 * days_f),
        minimum_at: round(monthly_minimum_at / 30.0 * days_f),
        maximum: round(monthly_maximum / 30.0 * days_f),
        common_rate: 4.7,
        unemployment_rate,
        training_rate: 0.1,
        mei_rate: if year == 2026 { 0.15 } else { 0.17 },
        solidarity_rates: if year == 2026 {
            [0.19, 0.21, 0.24]
        } else {
            [0.23, 0.25, 0.29]
        },
        status,
        sources,
    })
}

fn solidarity_for(raw: f64, parameters: &ContributionParameters) -> ([f64; 3], [f64; 3], f64) {
    let maximum = parameters.maximum;
    let first_limit = round(maximum * 1.1);
    let second_limit = round(maximum * 1.5);
    let bases = [
        round((raw.min(first_limit) - maximum).max(0.0)),
        round((raw.min(second_limit) - first_limit).max(0.0)),
        round((raw - second_limit).max(0.0)),
    ];
    let amounts = [
        round(bases[0] * parameters.solidarity_rates[0] / 100.0),
        round(bases[1] * parameters.solidarity_rates[1] / 100.0),
        round(bases[2] * parameters.solidarity_rates[2] / 100.0),
    ];
    let total = round(amounts[0] + amounts[1] + amounts[2]);
    (bases, amounts, total)
}

/// Cuota completa de un único mes de devengo; importes en euros y tipos en %.
pub fn contribution_for(input: ContributionInput) -> Result<ContributionResult, String> {
    positive_amount("fixed", input.fixed)?;
    positive_amount("prorata", input.prorata)?;
    positive_amount("other", input.other)?;
    positive_amount("guards", input.guards)?;

    let raw = round(input.fixed + input.prorata + input.other + input.guards);
    positive_amount("Base sin topes", raw)?;

    let days = match input.contribution_days {
        Some(d) => d,
        None => {
            if raw == 0.0 {
                0
            } else {
                30
            }
        }
    };

    let parameters = parameters_for(input.year, input.unemployment_rate, days)?;
    let cc_base = raw.max(parameters.minimum_cc).min(parameters.maximum);
    let at_base = raw.max(parameters.minimum_at).min(parameters.maximum);
    let (solidarity_bases, solidarity_amounts, solidarity) =
        solidarity_for(if days == 0 { 0.0 } else { raw }, &parameters);

    let common = round(cc_base * parameters.common_rate / 100.0);
    let unemployment = round(at_base * parameters.unemployment_rate / 100.0);
    let training = round(at_base * parameters.training_rate / 100.0);
    let mei = round(cc_base * parameters.mei_rate / 100.0);
    let total = round(common + unemployment + training + mei + solidarity);
    let provisional = parameters.status.has_provisional();

    Ok(ContributionResult {
        raw,
        cc_base,
        at_base,
        common,
        unemployment,
        training,
        mei,
        solidarity,
        solidarity_bases,
        solidarity_amounts,
        total,
        provisional,
        parameters,
    })
}

/// Cuota adicional de las guardias de un mes ya cotizado sin ellas.
pub fn contribution_increment(input: ContributionInput) -> Result<ContributionIncrement, String> {
    let effective_input = if input.contribution_days.is_none() {
        positive_amount("fixed", input.fixed)?;
        positive_amount("prorata", input.prorata)?;
        positive_amount("other", input.other)?;
        positive_amount("guards", input.guards)?;
        let after_raw =
            crate::money::round_checked(input.fixed + input.prorata + input.other + input.guards)?;
        let effective_days = if after_raw > 0.0 { 30 } else { 0 };
        ContributionInput {
            contribution_days: Some(effective_days),
            ..input
        }
    } else {
        input
    };
    let before = contribution_for(ContributionInput {
        guards: 0.0,
        ..effective_input
    })?;
    let after = contribution_for(effective_input)?;
    let common = round(after.common - before.common);
    let unemployment = round(after.unemployment - before.unemployment);
    let training = round(after.training - before.training);
    let mei = round(after.mei - before.mei);
    let solidarity = round(after.solidarity - before.solidarity);
    let total = round(common + unemployment + training + mei + solidarity);

    Ok(ContributionIncrement {
        raw: round(after.raw - before.raw),
        cc_base: round(after.cc_base - before.cc_base),
        at_base: round(after.at_base - before.at_base),
        common,
        unemployment,
        training,
        mei,
        solidarity,
        solidarity_bases: [
            round(after.solidarity_bases[0] - before.solidarity_bases[0]),
            round(after.solidarity_bases[1] - before.solidarity_bases[1]),
            round(after.solidarity_bases[2] - before.solidarity_bases[2]),
        ],
        solidarity_amounts: [
            round(after.solidarity_amounts[0] - before.solidarity_amounts[0]),
            round(after.solidarity_amounts[1] - before.solidarity_amounts[1]),
            round(after.solidarity_amounts[2] - before.solidarity_amounts[2]),
        ],
        total,
        provisional: after.provisional,
        parameters: after.parameters.clone(),
        before,
        after,
    })
}
