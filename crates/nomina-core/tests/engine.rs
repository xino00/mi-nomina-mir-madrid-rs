use nomina_core::engine::{
    annual_forecast, calculate, extra_for, grade_on, monthly_raw, prorata_for, rate_for,
    special_days_in, valid_date,
};
use nomina_core::money::round;
use nomina_core::state::{
    clear_state_at, default_state, load_state_from, load_state_from_str, save_state_to, AppState,
    GuardRowInput, Overrides, SpecialDayEntry,
};
use nomina_core::tax::{estimate_tax, TaxInput};

fn scenario(grade: usize) -> AppState {
    let mut s = default_state();
    s.configured = true;
    s.profile.grade_dates = std::array::from_fn(|i| format!("{}-06-01", 2027 - grade + i));
    s.profile.forecast.labour = 612.0;
    s.profile.forecast.holiday = 288.0;
    s
}

#[test]
fn fijos_oficiales_2026_todos_los_cursos() {
    let trainings = [138.31, 249.29, 388.01, 526.74, 665.46];
    for g in 1..=5 {
        let s = scenario(g);
        let r = calculate(&s);
        assert!(r.errors.is_empty());
        assert_eq!(r.fixed.salary, 1387.24);
        assert_eq!(r.fixed.training, trainings[g - 1]);
        assert_eq!(r.guards, 0.0);
        assert_eq!(r.net, round(r.gross - r.ss - r.withheld));
    }
}

#[test]
fn tablas_completas_vigencias_y_proyeccion() {
    let fixtures = [
        (
            "2026-06-30",
            false,
            [12.5, 15.0, 17.49, 19.99, 19.99],
            [14.87, 17.36, 19.85, 22.33, 22.33],
        ),
        (
            "2026-07-01",
            false,
            [13.13, 15.75, 18.36, 20.99, 20.99],
            [15.61, 18.23, 20.84, 23.45, 23.45],
        ),
        (
            "2027-01-01",
            false,
            [13.78, 16.54, 19.28, 22.04, 22.04],
            [16.39, 19.14, 21.88, 24.62, 24.62],
        ),
        (
            "2027-01-01",
            true,
            [14.4, 17.28, 20.15, 23.03, 23.03],
            [17.13, 20.0, 22.86, 25.73, 25.73],
        ),
    ];
    for (date, projected, labour, holiday) in fixtures {
        for g in 1..=5 {
            assert_eq!(
                rate_for(date, g as u8, "labour", None, 0.0, projected).rate,
                Some(labour[g - 1])
            );
            assert_eq!(
                rate_for(date, g as u8, "holiday", None, 0.0, projected).rate,
                Some(holiday[g - 1])
            );
            assert_eq!(
                rate_for(date, g as u8, "locatedLabour", None, 0.0, projected).rate,
                Some(labour[g - 1] / 2.0)
            );
            assert_eq!(
                rate_for(date, g as u8, "locatedHoliday", None, 0.0, projected).rate,
                Some(holiday[g - 1] / 2.0)
            );
        }
    }
}

#[test]
fn julio_agosto_diciembre_enero_y_2027() {
    let mut s = scenario(2);
    s.month = "2026-07".into();
    s.hours.labour = 17.0;
    assert_eq!(calculate(&s).guards, 255.0);
    s.month = "2026-08".into();
    assert_eq!(calculate(&s).guards, 267.75);

    s.month = "2027-01".into();
    s.overrides.tax = Some(22.2);
    let r = calculate(&s);
    assert!(r.errors.is_empty());
    assert_eq!(r.guards, 267.75);
    assert_eq!(r.fixed.training, 405.91);
    assert_eq!(r.parts[0].parameters.mei_rate, 0.17);
    assert_eq!(r.parts[1].parameters.mei_rate, 0.15);
    s.project_guard_increase_2027 = false;
    assert_eq!(calculate(&s).net, r.net);
    s.month = "2027-02".into();
    assert_eq!(calculate(&s).guards, 281.18);
    s.project_guard_increase_2027 = true;
    assert_eq!(calculate(&s).guards, 293.76);

    let trainings_2027 = [260.94, 405.91, 550.87, 695.84, 840.81];
    let guards_2027 = [144.0, 172.8, 201.5, 230.3, 230.3];
    for g in 1..=5 {
        let mut s2 = scenario(g);
        s2.month = "2027-01".into();
        s2.delay = 0;
        s2.hours.labour = 10.0;
        let r2 = calculate(&s2);
        assert_eq!(r2.fixed.salary, 1449.67);
        assert_eq!(r2.fixed.training, trainings_2027[g - 1]);
        assert_eq!(r2.guards, guards_2027[g - 1]);
    }
}

#[test]
fn alta_mitad_mes_r1_vs_cambio_de_curso() {
    let mut r1 = default_state();
    r1.configured = true;
    r1.profile.grade_dates = [
        "2026-06-05".into(),
        "2027-06-05".into(),
        "2028-06-05".into(),
        "2029-06-05".into(),
        "2030-06-05".into(),
    ];
    r1.month = "2026-07".into();
    r1.delay = 1;
    r1.hours.labour = 17.0;
    r1.overrides.tax = Some(15.0);
    let r = calculate(&r1);
    assert!(r.errors.is_empty());
    assert_eq!(r.rows[0].date, "2026-06-05");
    assert_eq!(r.rows[0].grade, 1);
    assert_eq!(r.guards, 212.5);

    let mut promo = scenario(2);
    promo.profile.grade_dates[1] = "2026-06-15".into();
    promo.month = "2026-07".into();
    promo.hours.labour = 20.0;
    assert!(calculate(&promo)
        .errors
        .iter()
        .any(|e| e.contains("cambio de curso")));
    promo.hours.labour = 0.0;
    promo.rows = vec![
        GuardRowInput {
            date: "2026-06-10".into(),
            mode: "labour".into(),
            hours: 10.0,
            rate: None,
        },
        GuardRowInput {
            date: "2026-06-20".into(),
            mode: "labour".into(),
            hours: 10.0,
            rate: None,
        },
    ];
    let r2 = calculate(&promo);
    assert!(r2.errors.is_empty());
    assert_eq!(r2.guards, 275.0);
}

#[test]
fn dias_especiales_aislados_por_anio_y_horas_editables() {
    let p = scenario(2).profile;
    assert_eq!(
        special_days_in("2026-12", &p),
        vec!["2026-12-24", "2026-12-25", "2026-12-31"]
    );
    assert_eq!(
        special_days_in("2027-01", &p),
        vec!["2027-01-01", "2027-01-06"]
    );

    let mut s = scenario(2);
    s.month = "2027-01".into();
    s.hours.holiday = 10.0;
    s.special_days.insert(
        "2026-12-24".into(),
        SpecialDayEntry {
            mode: "special".into(),
            hours: 24.0,
        },
    );
    s.special_days.insert(
        "2026-12-25".into(),
        SpecialDayEntry {
            mode: "locatedSpecial".into(),
            hours: 24.0,
        },
    );
    let r = calculate(&s);
    assert!(r.errors.is_empty());
    assert_eq!(
        (r.ordinary_guards, r.special_guards, r.guards),
        (182.3, 1312.56, 1494.86)
    );

    // Aislado de dic 2025 y dic 2027
    s.month = "2026-01".into();
    assert_eq!(calculate(&s).special_guards, 0.0);
    s.month = "2027-12".into();
    s.delay = 0;
    assert_eq!(calculate(&s).special_guards, 0.0);

    // 17 h por defecto desde sep 2027 y editable
    assert_eq!(s.special_days["2027-12-24"].hours, 17.0);
    s.special_days.get_mut("2027-12-24").unwrap().mode = "special".into();
    assert_eq!(calculate(&s).special_guards, 777.24);
    s.special_days.get_mut("2027-12-24").unwrap().hours = 12.0;
    assert_eq!(calculate(&s).special_guards, 548.64);
    s.special_days.get_mut("2027-12-24").unwrap().hours = 25.0;
    assert!(calculate(&s)
        .errors
        .iter()
        .any(|e| e.contains("horas del 24 de diciembre de 2027")));
}

#[test]
fn reyes_2026_24h_vs_12h_y_tarifa_manual_dic_2025() {
    let mut s = scenario(2);
    s.profile.grade_dates = [
        "2024-09-01".into(),
        "2025-09-01".into(),
        "".into(),
        "".into(),
        "".into(),
    ];
    s.month = "2026-02".into();
    s.overrides.tax = Some(15.0);
    s.special_days.insert(
        "2026-01-06".into(),
        SpecialDayEntry {
            mode: "special".into(),
            hours: 24.0,
        },
    );
    let r = calculate(&s);
    assert!(r.errors.is_empty());
    assert_eq!(r.rows[0].shift_amount, Some(833.28));
    s.special_days.insert(
        "2026-01-06".into(),
        SpecialDayEntry {
            mode: "special".into(),
            hours: 12.0,
        },
    );
    let r12 = calculate(&s);
    assert_eq!(r12.special_guards, 416.64);
    assert_eq!(r12.rows[0].shift_amount, None);

    let mut old = scenario(2);
    old.month = "2026-01".into();
    old.special_days.insert(
        "2025-12-24".into(),
        SpecialDayEntry {
            mode: "special".into(),
            hours: 24.0,
        },
    );
    assert!(calculate(&old)
        .errors
        .iter()
        .any(|e| e.contains("fuera de las tablas")));
    old.overrides.special = Some(30.0);
    old.overrides.ss = Some(150.0);
    assert_eq!(calculate(&old).special_guards, 720.0);
}

#[test]
fn extra_no_traslada_training_override_y_no_duplica_ss() {
    let mut s = scenario(2);
    s.month = "2026-06".into();
    let a = calculate(&s);
    assert_eq!(
        a.prorata,
        prorata_for("2026-06", &s.profile, &Overrides::default())
    );
    s.overrides.extra = Some(9999.0);
    let b = monthly_raw(&s);
    assert_eq!(a.ss, b.ss);
    assert_eq!(b.extra, 9999.0);

    let mut p = scenario(2).profile;
    let auto = extra_for("2026-06", &p, &Overrides::default());
    let ov = Overrides {
        training: Some(999.0),
        ..Overrides::default()
    };
    assert_eq!(extra_for("2026-06", &p, &ov), auto);
    p.grade_dates[1] = "2026-05-01".into();
    let expected = round((151.0 * 1525.55 + 31.0 * (1387.24 + 999.0)) / 182.0);
    assert_eq!(extra_for("2026-06", &p, &ov), expected);

    let mut s27 = scenario(2);
    s27.profile.grade_dates[2] = "2027-07-01".into();
    assert_eq!(
        extra_for("2027-06", &s27.profile, &Overrides::default()),
        1855.58
    );
}

#[test]
fn annual_forecast_alta_parcial_y_pre_2026_cero() {
    let mut s = default_state();
    s.configured = true;
    s.delay = 0;
    s.profile.grade_dates = [
        "2026-06-30".into(),
        "".into(),
        "".into(),
        "".into(),
        "".into(),
    ];
    s.profile.forecast.labour = 700.0;
    let with_guards = annual_forecast(&s).gross;
    s.profile.forecast.labour = 0.0;
    let without_guards = annual_forecast(&s).gross;
    assert!(((with_guards - without_guards) - 9128.0).abs() < 0.02);

    let mut pre = scenario(2);
    pre.month = "2026-01".into();
    pre.delay = 1;
    pre.overrides.tax = Some(15.0);
    pre.rows = vec![GuardRowInput {
        date: "2025-12-10".into(),
        mode: "labour".into(),
        hours: 10.0,
        rate: Some(0.0),
    }];
    assert!(calculate(&pre).errors.is_empty());
    assert_eq!(calculate(&pre).guards, 0.0);
}

#[test]
fn validacion_migracion_y_persistencia_xdg() {
    assert!(!valid_date("2026-02-30"));
    assert!(valid_date("2026-02-28"));
    assert_eq!(
        grade_on("2027-07-01", &{
            let mut p = scenario(5).profile;
            p.end_date = "2027-06-30".into();
            p
        }),
        0
    );
    assert_eq!(
        estimate_tax(&TaxInput {
            gross: 14852.02,
            contributions: 0.0,
            minimum_rate: 0.0,
            ..Default::default()
        })
        .unwrap()
        .reduction,
        7301.97
    );
    assert_eq!(round(1000.10 * 0.15), 150.02);
    assert_eq!(round(-1.005), -1.01);

    // Migración v1 con specialDays legado MM-DD
    let mut old = serde_json::to_value(scenario(2)).unwrap();
    old["month"] = serde_json::json!("2027-01");
    old["delay"] = serde_json::json!(1);
    old["specialDays"] = serde_json::json!({
        "12-24": "special",
        "12-25": "",
        "12-31": "locatedSpecial",
        "01-01": "special",
        "01-06": ""
    });
    let loaded = load_state_from_str(&old.to_string());
    assert!(!loaded.error);
    assert_eq!(loaded.state.special_days["2026-12-24"].mode, "special");
    assert_eq!(
        loaded.state.special_days["2026-12-31"].mode,
        "locatedSpecial"
    );
    assert_eq!(loaded.state.special_days["2025-12-24"].mode, "");
    assert_eq!(loaded.state.special_days["2027-01-01"].mode, "");

    // Persistencia atómica en directorio temporal
    let tmp_path = std::env::temp_dir().join("nomina_core_test_state.json");
    let _ = clear_state_at(&tmp_path);
    let s = scenario(3);
    save_state_to(&s, &tmp_path).unwrap();
    let recovered = load_state_from(&tmp_path);
    assert!(!recovered.error);
    assert_eq!(recovered.state, s);
    clear_state_at(&tmp_path).unwrap();
    assert!(!tmp_path.exists());
}
