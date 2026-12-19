use nomina_core::tax::{estimate_tax, TaxInput};

fn approx(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() < eps, "{a} != {b}");
}

#[test]
fn algoritmo_aeat_serie_sin_minimo() {
    let cases = [
        (30000.0, 1950.0, "3", 0.0, 26050.0, 4926.0, 16.42, 4926.0),
        (
            20000.0, 1300.0, "3", 1194.15, 15505.85, 1773.32, 8.86, 1772.0,
        ),
        (16000.0, 1040.0, "3", 7113.0, 5847.0, 53.32, 0.33, 52.8),
        (18000.0, 1170.0, "2", 3840.5, 10989.5, 345.29, 1.91, 343.8),
        (45000.0, 2925.0, "3", 0.0, 40075.0, 9474.75, 21.05, 9472.5),
    ];
    for (gross, contributions, situation, reduction, base, quota, rate, annual) in cases {
        let t = estimate_tax(&TaxInput {
            gross,
            contributions,
            situation: situation.to_string(),
            minimum_rate: 0.0,
            ..Default::default()
        })
        .unwrap();
        approx(t.reduction, reduction, 1e-5);
        approx(t.base, base, 1e-5);
        approx(t.quota, quota, 1e-5);
        approx(t.rate, rate, 1e-5);
        approx(t.annual_withheld, annual, 1e-5);
    }
}

#[test]
fn minimo_contractual_especial_15_por_ciento() {
    assert_eq!(
        estimate_tax(&TaxInput {
            gross: 20000.0,
            contributions: 1300.0,
            ..Default::default()
        })
        .unwrap()
        .rate,
        15.0
    );
    assert_eq!(
        estimate_tax(&TaxInput {
            gross: 10000.0,
            contributions: 650.0,
            ..Default::default()
        })
        .unwrap()
        .rate,
        15.0
    );
}

#[test]
fn acumulados_estimacion_restante() {
    let t = estimate_tax(&TaxInput {
        gross: 30000.0,
        contributions: 1950.0,
        regularize: true,
        accumulated_gross: 15000.0,
        accumulated_withheld: 2000.0,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(t.rate, 19.5);
    assert_eq!(t.annual_withheld, 4925.0);
}

#[test]
fn truncamiento_e_invalidos() {
    assert_eq!(
        estimate_tax(&TaxInput {
            gross: 45000.0,
            contributions: 2925.0,
            ..Default::default()
        })
        .unwrap()
        .rate,
        21.05
    );
    assert_eq!(estimate_tax(&TaxInput::default()).unwrap().rate, 0.0);
    assert!(estimate_tax(&TaxInput {
        gross: f64::NAN,
        ..Default::default()
    })
    .is_err());
}

#[test]
fn servicio_aeat_2026_19_sellos_oficiales() {
    type AeatCase = (
        f64,
        f64,
        &'static str,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        &'static str,
    );
    let aeat_cases: [AeatCase; 19] = [
        (
            22245.54,
            1536.28,
            "3",
            0.0,
            0.0,
            0.0,
            18709.26,
            15.00,
            3336.83,
            "A643AEF61E2BM",
        ),
        (
            30000.0,
            1950.0,
            "3",
            0.0,
            0.0,
            0.0,
            26050.0,
            16.42,
            4926.0,
            "DB241F9643C0M",
        ),
        (
            20000.0,
            1300.0,
            "3",
            0.0,
            0.0,
            1194.15,
            15505.85,
            15.0,
            3000.0,
            "9853741354B3M",
        ),
        (
            16000.0,
            1040.0,
            "3",
            0.0,
            0.0,
            7113.0,
            5847.0,
            15.0,
            2400.0,
            "1EC2099B8CAEM",
        ),
        (
            18000.0,
            1170.0,
            "2",
            0.0,
            0.0,
            3840.5,
            10989.5,
            15.0,
            2700.0,
            "565C75E6091DM",
        ),
        (
            45000.0,
            2925.0,
            "3",
            0.0,
            0.0,
            0.0,
            40075.0,
            21.05,
            9472.5,
            "23C654B57DDAM",
        ),
        (
            10000.0,
            650.0,
            "3",
            0.0,
            0.0,
            7302.0,
            48.0,
            15.0,
            1500.0,
            "F2A59E8F99D7M",
        ),
        (
            400000.0,
            15000.0,
            "3",
            0.0,
            0.0,
            0.0,
            383000.0,
            40.96,
            163840.0,
            "4BB6CB38D87CM",
        ),
        (
            300000.0,
            6000.0,
            "2",
            0.0,
            0.0,
            0.0,
            292000.0,
            40.41,
            121230.0,
            "B55D70B27D11M",
        ),
        (
            30000.0,
            1950.0,
            "3",
            15000.0,
            2000.0,
            0.0,
            26050.0,
            19.5,
            4925.0,
            "D5CA998639EFM",
        ),
        (
            30000.0,
            1950.0,
            "3",
            28000.0,
            1000.0,
            0.0,
            26050.0,
            47.0,
            1940.0,
            "72C4B83D83F9M",
        ),
        (
            30000.0,
            1950.0,
            "3",
            15000.0,
            6000.0,
            0.0,
            26050.0,
            15.0,
            8250.0,
            "4509C379F35BM",
        ),
        (
            19747.49,
            0.0,
            "3",
            0.0,
            0.0,
            0.01,
            17747.48,
            15.0,
            2962.12,
            "BD2A8240DE35M",
        ),
        (
            19747.5,
            0.0,
            "3",
            0.0,
            0.0,
            0.0,
            17747.5,
            15.0,
            2962.13,
            "FE80580D1C14M",
        ),
        (
            17673.52,
            0.0,
            "2",
            0.0,
            0.0,
            2364.34,
            13309.18,
            15.0,
            2651.03,
            "D5565A5047E4M",
        ),
        (
            17673.53,
            0.0,
            "2",
            0.0,
            0.0,
            2364.33,
            13309.2,
            15.0,
            2651.03,
            "9F31D39ADF21M",
        ),
        (
            14852.02,
            0.0,
            "3",
            0.0,
            0.0,
            7301.97,
            5550.05,
            15.0,
            2227.8,
            "C2850AF0533CM",
        ),
        (
            35200.0,
            0.0,
            "2",
            0.0,
            0.0,
            0.0,
            33200.0,
            20.08,
            7068.16,
            "65C7F610D1FBM",
        ),
        (
            35200.01,
            0.0,
            "3",
            0.0,
            0.0,
            0.0,
            33200.01,
            20.08,
            7068.16,
            "C205B7D6A1E5M",
        ),
    ];

    for (
        gross,
        contributions,
        situation,
        accumulated_gross,
        accumulated_withheld,
        reduction,
        base,
        rate,
        annual_withheld,
        seal,
    ) in aeat_cases
    {
        let r = estimate_tax(&TaxInput {
            gross,
            contributions,
            situation: situation.to_string(),
            accumulated_gross,
            accumulated_withheld,
            regularize: accumulated_gross > 0.0,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(r.reduction, reduction, "sello {seal} reduction");
        assert_eq!((r.base * 100.0).round() / 100.0, base, "sello {seal} base");
        assert_eq!(r.rate, rate, "sello {seal} rate");
        assert_eq!(r.annual_withheld, annual_withheld, "sello {seal} annual");
    }
}

#[test]
fn redusmi_2027_precede_limite_43_y_umbrales() {
    let base = TaxInput {
        gross: 20000.0,
        contributions: 1300.0,
        accumulated_gross: 15000.0,
        accumulated_withheld: 0.0,
        regularize: true,
        year: 2027,
        ..Default::default()
    };
    let t27 = estimate_tax(&base).unwrap();
    approx(t27.work_income_relief, 634.38, 1e-8);
    approx(t27.quota, 1410.024, 1e-8);
    assert_eq!(t27.rate, 28.20);
    assert_eq!(t27.annual_withheld, 1410.0);

    let t26 = estimate_tax(&TaxInput { year: 2026, ..base }).unwrap();
    assert_eq!(t26.rate, 35.46);

    let zero_quota = estimate_tax(&TaxInput {
        gross: 18000.0,
        contributions: 1170.0,
        year: 2027,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(zero_quota.quota, 0.0);
    assert_eq!(zero_quota.rate_before_limits, 0.0);
    assert_eq!(zero_quota.rate, 15.0);
    assert_eq!(zero_quota.annual_withheld, 2700.0);

    for (gross, expected) in [
        (18004.0, 1033.58),
        (18004.01, 1033.578),
        (23171.88, 0.004),
        (23171.89, 0.0),
    ] {
        let t = estimate_tax(&TaxInput {
            gross,
            year: 2027,
            ..Default::default()
        })
        .unwrap();
        approx(t.work_income_relief, expected, 1e-8);
    }
}

#[test]
fn regularizacion_con_bruto_restante_cero_devuelve_cero() {
    let t = estimate_tax(&TaxInput {
        gross: 30000.0,
        contributions: 1950.0,
        regularize: true,
        accumulated_gross: 30000.0,
        accumulated_withheld: 4926.0,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(t.remaining_gross, 0.0);
    assert_eq!(t.rate, 0.0);
}
