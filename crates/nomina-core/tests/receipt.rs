use nomina_core::receipt::{reconcile_receipt, ReceiptInput};

#[test]
fn conciliacion_ejemplos_sinteticos() {
    let cases = [
        (
            1844.51,
            115.92,
            171.06,
            0.0,
            Some(1557.53),
            1557.53,
            Some(0.0),
        ),
        (800.0, 54.37, 40.0, 200.0, None, 505.63, None),
        (
            5300.0,
            114.23,
            157.67,
            0.0,
            Some(5028.09),
            5028.10,
            Some(0.01),
        ),
        (71.05, 4.68, 10.66, 0.0, Some(55.72), 55.71, Some(-0.01)),
        (
            -500.0,
            -32.50,
            -75.0,
            0.0,
            Some(-392.50),
            -392.50,
            Some(0.0),
        ),
        (0.0, 0.0, 0.0, -24.09, Some(24.09), 24.09, Some(0.0)),
        (0.0, 0.0, 0.0, 0.0, Some(0.0), 0.0, Some(0.0)),
    ];
    for (gross, ss, withheld, other_deductions, declared_net, net, difference) in cases {
        let r = reconcile_receipt(&ReceiptInput {
            gross: Some(gross),
            ss: Some(ss),
            withheld: Some(withheld),
            other_deductions: Some(other_deductions),
            declared_net,
        });
        assert!(r.errors.is_empty());
        assert_eq!(r.net, Some(net));
        assert_eq!(r.difference, difference);
    }
}

#[test]
fn campo_obligatorio_vacio_bloquea_liquido() {
    let base = ReceiptInput {
        gross: Some(10.0),
        ss: Some(0.0),
        withheld: Some(0.0),
        other_deductions: Some(0.0),
        declared_net: None,
    };
    assert_eq!(reconcile_receipt(&base).net, Some(10.0));
    for missing in [
        ReceiptInput {
            gross: None,
            ..base.clone()
        },
        ReceiptInput {
            ss: None,
            ..base.clone()
        },
        ReceiptInput {
            withheld: None,
            ..base.clone()
        },
        ReceiptInput {
            other_deductions: None,
            ..base.clone()
        },
    ] {
        let r = reconcile_receipt(&missing);
        assert!(!r.errors.is_empty());
        assert_eq!(r.net, None);
    }
}

#[test]
fn rechaza_decimales_excesivos_y_no_finitos() {
    for bad in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.001,
        1.005,
        1_000_000.01,
        -1_000_000.01,
    ] {
        let r = reconcile_receipt(&ReceiptInput {
            gross: Some(bad),
            ss: Some(0.0),
            withheld: Some(0.0),
            other_deductions: Some(0.0),
            declared_net: None,
        });
        assert!(!r.errors.is_empty());
    }
}
