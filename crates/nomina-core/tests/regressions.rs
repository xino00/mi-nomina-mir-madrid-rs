use nomina_core::contributions::{contribution_increment, ContributionInput};
use nomina_core::engine::{
    add_month, calculate, extra_for, month_days, monthly_raw, rate_for, special_day_label,
    special_days_in, validate,
};
use nomina_core::format::{format_eur, format_receipt_text, format_review_date};
use nomina_core::money::{round, round_checked, to_cents};
use nomina_core::receipt::{reconcile_receipt, ReceiptInput};
use nomina_core::state::{
    default_state, load_state_from_str, AppState, GuardRowInput, SpecialDayEntry,
};

fn configured_state() -> AppState {
    let mut s = default_state();
    s.configured = true;
    s.profile.grade_dates = [
        "2025-06-01".into(),
        "2026-06-01".into(),
        "2027-06-01".into(),
        "2028-06-01".into(),
        "2029-06-01".into(),
    ];
    s
}

#[test]
fn money_round_and_to_cents_edge_cases() {
    assert!(round_checked(1e307).is_err());
    assert!(round_checked(-1e307).is_err());
    assert!(round_checked(f64::NAN).is_err());
    assert!(round_checked(f64::INFINITY).is_err());
    assert_eq!(round(45_035_996_273_704.96), 45_035_996_273_704.96);
    assert_eq!(round(1e15), 1e15);
    assert_eq!(round(1.005), 1.01);
    assert_eq!(round(-1.005), -1.01);
    assert_eq!(round(-0.001), 0.0);
    assert_eq!(to_cents(1.005), 101);
    assert_eq!(to_cents(-1.005), -101);
    assert_eq!(to_cents(0.145), 15);
    assert_eq!(to_cents(1000.10 * 0.15), 15002);
    assert_eq!(to_cents(f64::NAN), 0);
}

#[test]
fn format_eur_matches_round_and_handles_extremes() {
    for i in 0..50 {
        for c in 0..100 {
            let d = format!("{i}.{c:02}5").parse::<f64>().unwrap();
            assert_eq!(format_eur(d), format_eur(round(d)), "mismatch at {d}");
        }
    }
    assert_eq!(format_eur(1.005), "1,01\u{a0}€");
    assert_eq!(format_eur(0.145), "0,15\u{a0}€");
    assert_eq!(format_eur(1000.10 * 0.15), "150,02\u{a0}€");
    assert_eq!(format_eur(-0.001), "0,00\u{a0}€");
    assert_eq!(format_eur(f64::NAN), "—");
    assert_eq!(format_eur(f64::INFINITY), "—");
    assert_eq!(format_eur(f64::NEG_INFINITY), "—");
    assert_eq!(format_eur(1e307), "—");
    assert_eq!(format_eur(1e18), "1.000.000.000.000.000.000,00\u{a0}€");
    assert_eq!(format_eur(-1e18), "−1.000.000.000.000.000.000,00\u{a0}€");
    assert_eq!(
        format_eur(-9.223372036854776e16),
        "−92.233.720.368.547.758,08\u{a0}€"
    );
}

#[test]
fn format_receipt_text_zero_deductions_and_no_value() {
    let empty_state = default_state();
    let empty_res = calculate(&empty_state);
    assert!(!empty_res.has_value);
    let empty_text = format_receipt_text(&empty_res, &empty_state);
    assert!(!empty_text.contains("0,00\u{a0}€"));
    assert!(empty_text.contains("Completa y guarda"));

    let mut s = configured_state();
    s.overrides.tax = Some(0.0);
    s.overrides.ss = Some(0.0);
    let res = calculate(&s);
    assert!(res.has_value);
    let text = format_receipt_text(&res, &s);
    assert!(text.contains("IRPF (0 %): 0,00\u{a0}€"));
    assert!(text.contains("Cotizaciones SS: 0,00\u{a0}€"));
    assert!(!text.contains("−0,00\u{a0}€"));
}

#[test]
fn format_review_date_validates_iso() {
    assert_eq!(format_review_date("2026-12-19"), "19 dic 2026");
    assert_eq!(format_review_date("2024-02-29"), "29 feb 2024");
    for bad in [
        "2026-13-01",
        "2026-12-xx",
        "2026-02-29",
        "not-a-date-at-all",
        "2026-1-1",
    ] {
        assert_eq!(format_review_date(bad), bad);
    }
}

#[test]
fn validate_limits_rows_and_skips_disabled_sections() {
    let mut s = configured_state();
    s.rows = (0..100)
        .map(|_| GuardRowInput {
            date: "2026-10-01".into(),
            mode: "labour".into(),
            hours: 1.0,
            rate: None,
        })
        .collect();
    assert!(validate(&s).is_empty());
    s.rows.push(GuardRowInput {
        date: "2026-10-01".into(),
        mode: "labour".into(),
        hours: 1.0,
        rate: None,
    });
    assert!(!validate(&s).is_empty());
    assert!(!calculate(&s).has_value);

    // Secciones desactivadas con valores inválidos no bloquean ni hacen panic.
    let mut disabled = configured_state();
    disabled.vacation.enabled = false;
    disabled.vacation.average = f64::NAN;
    disabled.vacation.fraction = 99.0;
    disabled.profile.accumulated.enabled = false;
    disabled.profile.accumulated.year = 2020;
    disabled.profile.accumulated.gross = -5.0;
    disabled.profile.accumulated.withheld = f64::NAN;
    disabled.special_days.insert(
        "2026-12-24".into(),
        SpecialDayEntry {
            mode: String::new(),
            hours: f64::NAN,
        },
    );
    assert!(validate(&disabled).is_empty());
    let calc = calculate(&disabled);
    assert!(calc.has_value, "{:?}", calc.errors);

    // Si se activa el día especial o se pone un modo inválido, sí se valida.
    disabled.special_days.insert(
        "2026-12-24".into(),
        SpecialDayEntry {
            mode: "invalid".into(),
            hours: 25.0,
        },
    );
    assert!(validate(&disabled)
        .iter()
        .any(|e| e.contains("guardia del")));
    assert!(validate(&disabled)
        .iter()
        .any(|e| e.contains("horas del 24 de diciembre de 2026")));
}

#[test]
fn validate_uses_spanish_labels_instead_of_english_keys() {
    let mut s = configured_state();
    s.hours.labour = -1.0;
    s.hours.holiday = -1.0;
    s.overrides.tax = Some(-1.0);
    s.overrides.ss = Some(-1.0);
    s.overrides.salary = Some(-1.0);
    s.overrides.training = Some(-1.0);
    s.overrides.extra = Some(-1.0);
    s.overrides.prorata = Some(-1.0);
    s.overrides.labour = Some(-1.0);
    s.overrides.holiday = Some(-1.0);
    s.overrides.special = Some(-1.0);
    s.overrides.located_special = Some(-1.0);
    s.profile.forecast.labour = -1.0;
    s.profile.forecast.holiday = -1.0;
    s.profile.forecast.located_labour = -1.0;
    s.profile.forecast.located_holiday = -1.0;
    s.profile.forecast.special_gross = -1.0;
    s.profile.forecast.other_gross = -1.0;
    s.profile.forecast.gross_override = Some(-1.0);
    s.profile.forecast.ss_override = Some(-1.0);
    s.profile.accumulated.enabled = true;
    s.profile.accumulated.gross = -1.0;
    s.profile.accumulated.withheld = -1.0;

    let errors = validate(&s);
    let joined = errors.join("\n");
    for forbidden in [
        "labour",
        "holiday",
        "locatedLabour",
        "locatedHoliday",
        "locatedSpecial",
        "grossOverride",
        "ssOverride",
        "specialGross",
        "otherGross",
        "ajuste tax",
        "ajuste ss",
        "ajuste salary",
        "ajuste training",
        "ajuste extra",
        "ajuste prorata",
        "acumulado gross",
        "acumulado withheld",
        "tax",
        "salary",
        "training",
        "prorata",
        "gross",
        "withheld",
    ] {
        assert!(
            !joined.contains(forbidden),
            "unexpected key '{forbidden}' in:\n{joined}"
        );
    }
    for expected in [
        "guardias laborables",
        "guardias festivas",
        "guardias localizadas laborables",
        "guardias localizadas festivas",
        "guardia especial presencial",
        "guardia especial localizada",
        "IRPF manual",
        "Seguridad Social manual",
        "sueldo base",
        "complemento de formación",
        "paga extra",
        "prorrata de pagas extra",
        "bruto anual previsto",
        "Seguridad Social anual prevista",
        "bruto de días especiales",
        "otros devengos",
        "bruto acumulado",
        "IRPF retenido acumulado",
    ] {
        assert!(
            joined.contains(expected),
            "missing label '{expected}' in:\n{joined}"
        );
    }
}

#[test]
fn special_day_label_rate_for_dates_and_legacy_warning() {
    assert_eq!(special_day_label("2026-07-04"), "4 de julio");
    assert_eq!(special_day_label("2026-02-15"), "15 de febrero");
    assert_eq!(special_day_label("2026-12-24"), "24 de diciembre");
    assert_eq!(special_day_label("12345"), "12345");
    assert_eq!(special_day_label(""), "");
    assert_eq!(special_day_label("2026-02-30"), "2026-02-30");

    let mut invalid_label_state = configured_state();
    invalid_label_state.special_days.insert(
        "2026-07-04".into(),
        SpecialDayEntry {
            mode: "special".into(),
            hours: 25.0,
        },
    );
    invalid_label_state.special_days.insert(
        String::new(),
        SpecialDayEntry {
            mode: "special".into(),
            hours: 25.0,
        },
    );
    let errs = validate(&invalid_label_state);
    assert!(errs.iter().any(|e| e.contains("4 de julio de 2026")));
    assert!(!errs.iter().any(|e| e.contains(" de :")));

    let bad_rate = rate_for("2026-06-01", 2, "invalidMode", None, 0.0, true);
    assert_eq!(bad_rate.status, "error");
    assert_eq!(bad_rate.rate, None);
    assert!(bad_rate.reason.is_some());

    assert_eq!(add_month("0000-01", -1), "-0001-12");
    assert_eq!(add_month("202", 0), "");
    assert_eq!(add_month("áéíóúáé", 1), "");
    assert_eq!(month_days("202"), 0);
    assert_eq!(
        special_days_in("áéíóúáé", &configured_state().profile),
        Vec::<String>::new()
    );
    assert_eq!(
        extra_for("202", &configured_state().profile, &Default::default()),
        0.0
    );

    let mut zero_special = configured_state();
    zero_special.rows = vec![GuardRowInput {
        date: "2026-10-01".into(),
        mode: "special".into(),
        hours: 0.0,
        rate: None,
    }];
    assert!(!monthly_raw(&zero_special)
        .warnings
        .iter()
        .any(|w| w.contains("modalidad especial")));
    zero_special.rows[0].hours = 2.0;
    assert!(monthly_raw(&zero_special)
        .warnings
        .iter()
        .any(|w| w.contains("modalidad especial")));
}

#[test]
fn contribution_increment_zero_base_uses_consistent_days() {
    let inc = contribution_increment(ContributionInput {
        fixed: 0.0,
        prorata: 0.0,
        other: 0.0,
        guards: 100.0,
        year: 2026,
        unemployment_rate: 1.6,
        contribution_days: None,
    })
    .unwrap();
    assert_eq!(inc.before.parameters.contribution_days, 30);
    assert_eq!(inc.after.parameters.contribution_days, 30);
    assert_eq!(inc.total, 0.0);

    let zero = contribution_increment(ContributionInput {
        fixed: 0.0,
        prorata: 0.0,
        other: 0.0,
        guards: 0.0,
        year: 2026,
        unemployment_rate: 1.6,
        contribution_days: None,
    })
    .unwrap();
    assert_eq!(zero.before.parameters.contribution_days, 0);
    assert_eq!(zero.after.parameters.contribution_days, 0);
    assert_eq!(zero.total, 0.0);
}

#[test]
fn state_rejects_unknown_special_keys_and_migrates_mixed_v1() {
    // Rechaza claves no canónicas.
    for bad_key in ["2026-07-04", "", "foo"] {
        let mut val = serde_json::to_value(configured_state()).unwrap();
        val["specialDays"].as_object_mut().unwrap().insert(
            bad_key.into(),
            serde_json::json!({ "mode": "special", "hours": 24.0 }),
        );
        assert!(
            load_state_from_str(&val.to_string()).error,
            "expected error for key '{bad_key}'"
        );
    }

    // Rechaza clave desconocida en objeto legado.
    let mut bad_legacy = serde_json::to_value(configured_state()).unwrap();
    bad_legacy["specialDays"] = serde_json::json!({
        "12-24": "special",
        "foo": "bar"
    });
    assert!(load_state_from_str(&bad_legacy.to_string()).error);

    // Mixto MM-DD + YYYY-MM-DD (y el explícito prevalece).
    let mut mixed = serde_json::to_value(configured_state()).unwrap();
    mixed["month"] = serde_json::json!("2027-01");
    mixed["delay"] = serde_json::json!(1);
    mixed["specialDays"] = serde_json::json!({
        "12-24": "special",
        "12-25": "special",
        "2026-12-25": { "mode": "locatedSpecial", "hours": 12.0 }
    });
    let loaded_mixed = load_state_from_str(&mixed.to_string());
    assert!(!loaded_mixed.error);
    assert_eq!(
        loaded_mixed.state.special_days["2026-12-24"].mode,
        "special"
    );
    assert_eq!(
        loaded_mixed.state.special_days["2026-12-25"].mode,
        "locatedSpecial"
    );
    assert_eq!(loaded_mixed.state.special_days["2026-12-25"].hours, 12.0);

    // month="2026-01", delay=1 -> worked="2025-12" fuera de 2026–2027: migra 12-24 y 01-01.
    let mut jan26 = serde_json::to_value(configured_state()).unwrap();
    jan26["month"] = serde_json::json!("2026-01");
    jan26["delay"] = serde_json::json!(1);
    jan26["specialDays"] = serde_json::json!({
        "12-24": "special",
        "01-01": "special"
    });
    let loaded_jan26 = load_state_from_str(&jan26.to_string());
    assert!(!loaded_jan26.error);
    assert_eq!(
        loaded_jan26.state.special_days["2025-12-24"].mode,
        "special"
    );
    assert_eq!(
        loaded_jan26.state.special_days["2026-01-01"].mode,
        "special"
    );

    // month="2028-01", delay=1 -> worked="2027-12": migra a 2027-12-24.
    let mut jan28 = serde_json::to_value(configured_state()).unwrap();
    jan28["month"] = serde_json::json!("2028-01");
    jan28["delay"] = serde_json::json!(1);
    jan28["specialDays"] = serde_json::json!({
        "12-24": "special"
    });
    let loaded_jan28 = load_state_from_str(&jan28.to_string());
    assert!(!loaded_jan28.error);
    assert_eq!(
        loaded_jan28.state.special_days["2027-12-24"].mode,
        "special"
    );

    // month="2028-06", delay=1 -> no mapeable en SPECIAL_DATES: error en lugar de pérdida silenciosa.
    let mut jun28 = serde_json::to_value(configured_state()).unwrap();
    jun28["month"] = serde_json::json!("2028-06");
    jun28["delay"] = serde_json::json!(1);
    jun28["specialDays"] = serde_json::json!({
        "12-24": "special"
    });
    assert!(load_state_from_str(&jun28.to_string()).error);
}

#[test]
fn reconcile_receipt_allows_declared_net_up_to_4m() {
    let ok = reconcile_receipt(&ReceiptInput {
        gross: Some(1_000_000.0),
        ss: Some(0.0),
        withheld: Some(0.0),
        other_deductions: Some(-1_000_000.0),
        declared_net: Some(2_000_000.0),
    });
    assert!(ok.errors.is_empty());
    assert_eq!(ok.net, Some(2_000_000.0));
    assert_eq!(ok.difference, Some(0.0));

    let max_ok = reconcile_receipt(&ReceiptInput {
        gross: Some(1_000_000.0),
        ss: Some(-1_000_000.0),
        withheld: Some(-1_000_000.0),
        other_deductions: Some(-1_000_000.0),
        declared_net: Some(4_000_000.0),
    });
    assert!(max_ok.errors.is_empty());
    assert_eq!(max_ok.difference, Some(0.0));

    let too_high = reconcile_receipt(&ReceiptInput {
        gross: Some(1_000_000.0),
        ss: Some(0.0),
        withheld: Some(0.0),
        other_deductions: Some(0.0),
        declared_net: Some(4_000_000.01),
    });
    assert!(!too_high.errors.is_empty());
    let too_low = reconcile_receipt(&ReceiptInput {
        gross: Some(-1_000_000.0),
        ss: Some(0.0),
        withheld: Some(0.0),
        other_deductions: Some(0.0),
        declared_net: Some(-4_000_000.01),
    });
    assert!(!too_low.errors.is_empty());
}
