use nomina_core::engine::calculate;
use nomina_core::money::receipt_balances;
use nomina_core::state::{default_state, GuardRowInput};

const RATES: [([i64; 5], [i64; 5]); 3] = [
    (
        [1250, 1500, 1749, 1999, 1999],
        [1487, 1736, 1985, 2233, 2233],
    ),
    (
        [1313, 1575, 1836, 2099, 2099],
        [1561, 1823, 2084, 2345, 2345],
    ),
    (
        [1378, 1654, 1928, 2204, 2204],
        [1639, 1914, 2188, 2462, 2462],
    ),
];

fn div_round(num: i64, den: i64) -> i64 {
    (num + den / 2) / den
}

fn fixed_pay(month: &str, index: usize) -> i64 {
    let training = if month < "2027" {
        [13831, 24929, 38801, 52674, 66546][index]
    } else {
        div_round(144967 * [18, 28, 38, 48, 58][index], 100)
    };
    (if month < "2027" { 138724 } else { 144967 }) + training
}

fn employee_quota(month: &str, index: usize, variables: i64) -> i64 {
    let fixed = fixed_pay(month, index);
    let base = fixed + div_round(fixed, 6) + variables;
    let cc = base.max(if month < "2027" { 198930 } else { 209520 });
    let cp = base.max(if month < "2027" { 142440 } else { 150033 });
    assert!(base <= if month < "2027" { 510120 } else { 534090 });
    div_round(cc * 470, 10000)
        + div_round(cp * 160, 10000)
        + div_round(cp * 10, 10000)
        + div_round(cc * if month < "2027" { 15 } else { 17 }, 10000)
}

fn month_at(offset: i32) -> String {
    let total = 2026 * 12 + offset;
    format!(
        "{:04}-{:02}",
        total.div_euclid(12),
        total.rem_euclid(12) + 1
    )
}

#[test]
fn matriz_720_recibos_al_centimo() {
    for index in 0..5 {
        for offset in 0..24 {
            for delay in [0, 1, 2] {
                for projected in [false, true] {
                    let month = month_at(offset);
                    let worked = month_at(offset - delay);
                    let mut s = default_state();
                    s.configured = true;
                    s.month = month.clone();
                    s.delay = delay;
                    s.project_guard_increase_2027 = projected;
                    s.profile.grade_dates = std::array::from_fn(|i| {
                        if i <= index {
                            format!("{}-01-01", 2019 + i)
                        } else {
                            String::new()
                        }
                    });
                    s.profile.forecast.gross_override = Some(30000.0);
                    s.profile.forecast.ss_override = Some(1950.0);

                    let era = if worked.as_str() < "2026-07" {
                        0
                    } else if worked.as_str() < "2027" {
                        1
                    } else {
                        2
                    };
                    let prior = worked.as_str() < "2026";
                    let apply_update = |cents: i64| {
                        if era == 2 && projected {
                            div_round(cents * 1045, 1000)
                        } else {
                            cents
                        }
                    };
                    let labour = if prior {
                        1400
                    } else {
                        apply_update(RATES[era].0[index])
                    };
                    let holiday = if prior {
                        1800
                    } else {
                        apply_update(RATES[era].1[index])
                    };
                    s.hours.labour = 17.0;
                    s.hours.holiday = 24.0;
                    if prior {
                        s.overrides.labour = Some(14.0);
                        s.overrides.holiday = Some(18.0);
                        s.overrides.ss = Some(150.0);
                    }
                    s.rows = vec![
                        GuardRowInput {
                            date: format!("{worked}-03"),
                            mode: "locatedLabour".to_string(),
                            hours: 3.5,
                            rate: if prior { Some(7.0) } else { None },
                        },
                        GuardRowInput {
                            date: format!("{worked}-04"),
                            mode: "locatedHoliday".to_string(),
                            hours: 2.0,
                            rate: if prior { Some(9.0) } else { None },
                        },
                        GuardRowInput {
                            date: format!("{worked}-05"),
                            mode: "special".to_string(),
                            hours: 2.0,
                            rate: Some(30.0),
                        },
                        GuardRowInput {
                            date: format!("{worked}-06"),
                            mode: "locatedSpecial".to_string(),
                            hours: 2.0,
                            rate: Some(12.0),
                        },
                    ];
                    s.vacation.enabled = true;
                    s.vacation.average = 851.5;
                    s.vacation.fraction = 0.5;
                    s.other_gross = 50.01;
                    s.other_deductions = 13.47;

                    let variables = 42575 + 5001;
                    let guards =
                        labour * 17 + holiday * 24 + div_round(labour * 7, 4) + holiday + 8400;
                    let extra = if matches!(&month[5..7], "06" | "12") {
                        fixed_pay(&month, index)
                    } else {
                        0
                    };
                    let gross = fixed_pay(&month, index) + guards + extra + variables;
                    let mut ss = employee_quota(
                        &month,
                        index,
                        variables + if delay == 0 { guards } else { 0 },
                    );
                    if prior {
                        ss = 15000;
                    } else if delay > 0 {
                        ss += employee_quota(&worked, index, guards)
                            - employee_quota(&worked, index, 0);
                    }
                    let withheld = div_round(gross * 1642, 10000);
                    let net = gross - ss - withheld - 1347;

                    let r = calculate(&s);
                    let label = format!(
                        "{month} · R{} · delay {delay} · proj {projected}",
                        index + 1
                    );
                    assert!(r.errors.is_empty(), "{label}: {:?}", r.errors);
                    assert_eq!(r.guards, guards as f64 / 100.0, "{label} guards");
                    assert_eq!(r.gross, gross as f64 / 100.0, "{label} gross");
                    assert_eq!(r.ss, ss as f64 / 100.0, "{label} ss");
                    assert_eq!(r.rate, 16.42, "{label} rate");
                    assert_eq!(r.withheld, withheld as f64 / 100.0, "{label} withheld");
                    assert_eq!(r.net, net as f64 / 100.0, "{label} net");
                }
            }
        }
    }
}

#[test]
fn recibos_noviembre_2026_y_sensibilidad_conciliacion() {
    let examples = [
        (1148.31, 2123.40, 155.74, 348.66, 1619.00),
        (1238.87, 2341.80, 171.24, 384.52, 1786.04),
        (1348.09, 2587.53, 188.86, 424.87, 1973.80),
        (1453.44, 2833.61, 206.49, 465.28, 2161.84),
        (1558.79, 2972.33, 217.09, 488.06, 2267.18),
    ];
    for (index, (net_without, gross, ss, withheld, net)) in examples.into_iter().enumerate() {
        let mut s = default_state();
        s.configured = true;
        s.profile.grade_dates = std::array::from_fn(|i| format!("{}-06-01", 2026 - index + i));
        s.profile.forecast.gross_override = Some(30000.0);
        s.profile.forecast.ss_override = Some(1950.0);
        let no_guards = calculate(&s);
        assert!(no_guards.errors.is_empty());
        assert_eq!(no_guards.net, net_without);
        s.hours.labour = 17.0;
        s.hours.holiday = 24.0;
        let r = calculate(&s);
        assert!(r.errors.is_empty());
        assert_eq!(
            (r.gross, r.ss, r.withheld, r.net),
            (gross, ss, withheld, net)
        );
        assert!(receipt_balances(&r, &s));
        let mut tampered = r.clone();
        tampered.net += 0.01;
        assert!(!receipt_balances(&tampered, &s));
    }

    let mut s = default_state();
    s.configured = true;
    s.profile.grade_dates = [
        "2025-06-01".into(),
        "2026-06-01".into(),
        "2027-06-01".into(),
        "2028-06-01".into(),
        "2029-06-01".into(),
    ];
    let r = calculate(&s);
    assert!(r.errors.is_empty());
    let annual = r.annual.unwrap();
    let tax = r.tax.unwrap();
    assert_eq!(annual.gross, 22245.54);
    assert_eq!(annual.ss, 1536.28);
    assert_eq!((tax.base * 100.0).round() / 100.0, 18709.26);
    assert_eq!(r.rate, 15.0);
    assert_eq!(tax.annual_withheld, 3336.83);
    assert_eq!(
        (r.gross, r.ss, r.withheld, r.net),
        (1636.53, 128.94, 245.48, 1262.11)
    );
}
