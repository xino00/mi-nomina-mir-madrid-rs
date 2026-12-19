use nomina_core::contributions::{contribution_for, contribution_increment, ContributionInput};

fn month(fixed: f64, prorata: f64, year: i32) -> ContributionInput {
    ContributionInput {
        fixed,
        prorata,
        other: 0.0,
        guards: 0.0,
        year,
        unemployment_rate: 1.6,
        contribution_days: None,
    }
}

#[test]
fn nomina_ordinaria_bases_con_prorrata_y_cuotas_separadas() {
    let r = contribution_for(month(2000.0, 333.33, 2026)).unwrap();
    assert_eq!(r.raw, 2333.33);
    assert_eq!(r.cc_base, 2333.33);
    assert_eq!(r.at_base, 2333.33);
    assert_eq!(r.common, 109.67);
    assert_eq!(r.unemployment, 37.33);
    assert_eq!(r.training, 2.33);
    assert_eq!(r.mei, 3.5);
    assert_eq!(r.solidarity, 0.0);
    assert_eq!(r.total, 152.83);
}

#[test]
fn suelo_cc_no_se_traslada_a_desempleo_ni_formacion() {
    let r = contribution_for(month(1000.0, 0.0, 2026)).unwrap();
    assert_eq!(r.cc_base, 1989.3);
    assert_eq!(r.at_base, 1424.4);
    assert_eq!(r.common, 93.5);
    assert_eq!(r.unemployment, 22.79);
    assert_eq!(r.training, 1.42);
    assert_eq!(r.mei, 2.98);
    assert_eq!(r.total, 120.69);
}

#[test]
fn sin_remuneracion_ni_prorrata_no_se_fabrica_cuota_minima() {
    let r = contribution_for(month(0.0, 0.0, 2026)).unwrap();
    assert_eq!(r.total, 0.0);
    assert_eq!(r.cc_base, 0.0);
    assert_eq!(r.at_base, 0.0);
}

#[test]
fn guardias_debajo_del_suelo_cc_solo_incrementan_desempleo_y_fp() {
    let mut input = month(1800.0, 0.0, 2026);
    input.guards = 100.0;
    let r = contribution_increment(input).unwrap();
    assert_eq!(r.cc_base, 0.0);
    assert_eq!(r.at_base, 100.0);
    assert_eq!(r.common, 0.0);
    assert_eq!(r.mei, 0.0);
    assert_eq!(r.total, 1.7);
}

#[test]
fn no_se_vuelve_a_cotizar_cuota_fija_al_liquidar_guardias_atrasadas() {
    let mut input = month(2000.0, 333.33, 2026);
    input.guards = 750.25;
    let fixed = contribution_for(ContributionInput {
        guards: 0.0,
        ..input
    })
    .unwrap();
    let with_guards = contribution_for(input).unwrap();
    let inc = contribution_increment(input).unwrap();
    assert_eq!(
        ((fixed.total + inc.total) * 100.0).round() as i64,
        (with_guards.total * 100.0).round() as i64
    );
    assert_eq!(
        ((fixed.common + inc.common) * 100.0).round() as i64,
        (with_guards.common * 100.0).round() as i64
    );
    assert_eq!(
        ((fixed.unemployment + inc.unemployment) * 100.0).round() as i64,
        (with_guards.unemployment * 100.0).round() as i64
    );
    assert_eq!(
        ((fixed.training + inc.training) * 100.0).round() as i64,
        (with_guards.training * 100.0).round() as i64
    );
    assert_eq!(
        ((fixed.mei + inc.mei) * 100.0).round() as i64,
        (with_guards.mei * 100.0).round() as i64
    );
    assert_eq!(
        ((fixed.solidarity + inc.solidarity) * 100.0).round() as i64,
        (with_guards.solidarity * 100.0).round() as i64
    );
}

#[test]
fn todas_las_guardias_de_un_mes_comparten_el_mismo_tope() {
    let mut grouped_in = month(4500.0, 500.0, 2026);
    grouped_in.guards = 1000.0;
    let grouped = contribution_increment(grouped_in).unwrap();
    assert_eq!(grouped.cc_base, 101.2);
    assert_eq!(grouped.at_base, 101.2);
    grouped_in.guards = 2000.0;
    let larger = contribution_increment(grouped_in).unwrap();
    assert_eq!(larger.common, grouped.common);
    assert!(larger.solidarity > grouped.solidarity);
}

#[test]
fn solidaridad_tres_tramos_2026() {
    let r = contribution_for(month(8000.0, 0.0, 2026)).unwrap();
    assert_eq!(r.cc_base, 5101.2);
    assert_eq!(r.at_base, 5101.2);
    assert_eq!(r.solidarity_bases, [510.12, 2040.48, 348.2]);
    assert_eq!(r.solidarity_amounts, [0.97, 4.29, 0.84]);
    assert_eq!(r.solidarity, 6.1);
    assert_eq!(
        contribution_for(month(5101.2, 0.0, 2026))
            .unwrap()
            .solidarity,
        0.0
    );
}

#[test]
fn cotizaciones_2027_rdl_46_2026_tope_mei_y_solidaridad() {
    let r26 = contribution_for(month(8000.0, 0.0, 2026)).unwrap();
    let r27 = contribution_for(month(8000.0, 0.0, 2027)).unwrap();
    assert_eq!(r26.mei, 7.65);
    assert_eq!(r27.cc_base, 5340.9);
    assert_eq!(r27.mei, 9.08);
    assert_eq!(r27.solidarity_bases, [534.09, 2125.01, 0.0]);
    assert_eq!(r27.solidarity_amounts, [1.23, 5.31, 0.0]);
    assert_eq!(r27.solidarity, 6.54);

    let top27 = contribution_for(month(9000.0, 0.0, 2027)).unwrap();
    assert_eq!(top27.solidarity_bases, [534.09, 2136.36, 988.65]);
    assert_eq!(top27.solidarity_amounts, [1.23, 5.34, 2.87]);
    assert_eq!(top27.solidarity, 9.44);

    assert_eq!(r27.parameters.status.mei, "publicada");
    assert_eq!(r27.parameters.status.common, "publicada");
    assert_eq!(r27.parameters.status.training, "publicada");
    assert_eq!(r27.parameters.status.bases, "provisional");
    assert_eq!(r27.parameters.status.solidarity, "provisional");
    assert!(r27.provisional);

    let low = contribution_for(month(1000.0, 0.0, 2027)).unwrap();
    assert_eq!(low.cc_base, 2095.2);
    assert_eq!(low.at_base, 1500.33);
    assert_eq!(low.total, 127.54);
}

#[test]
fn ajuste_desempleo_155_marcado_manual() {
    let mut input = month(2000.0, 333.33, 2026);
    input.unemployment_rate = 1.55;
    let r = contribution_for(input).unwrap();
    assert_eq!(r.unemployment, 36.17);
    assert_eq!(r.parameters.status.unemployment, "manual");
    assert_eq!(
        contribution_for(month(2000.0, 333.33, 2026))
            .unwrap()
            .parameters
            .status
            .unemployment,
        "publicada"
    );
    assert_eq!(
        contribution_for(month(2000.0, 333.33, 2027))
            .unwrap()
            .parameters
            .status
            .unemployment,
        "publicada"
    );
}

#[test]
fn rechaza_entradas_invalidas() {
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(contribution_for(month(bad, 0.0, 2026)).is_err());
        assert!(contribution_for(month(0.0, bad, 2026)).is_err());
    }
    assert!(contribution_for(month(100.0, 0.0, 2025)).is_err());
    assert!(contribution_for(month(100.0, 0.0, 2028)).is_err());
    let mut input = month(100.0, 0.0, 2026);
    input.unemployment_rate = 1.7;
    assert!(contribution_for(input).is_err());
}

#[test]
fn alta_de_un_dia_y_15_dias_con_topes_parciales() {
    let one_day = contribution_for(ContributionInput {
        contribution_days: Some(1),
        ..month(42.0, 0.0, 2026)
    })
    .unwrap();
    assert_eq!(one_day.cc_base, 66.31);
    assert_eq!(one_day.at_base, 47.48);
    assert_eq!(one_day.total, 4.03);

    let inc = contribution_increment(ContributionInput {
        guards: 3000.0,
        contribution_days: Some(15),
        ..month(1000.0, 0.0, 2026)
    })
    .unwrap();
    assert_eq!(inc.before.total, 65.5);
    assert_eq!(inc.after.total, 170.11);
    assert_eq!(inc.total, 104.61);
    assert_eq!(inc.after.cc_base, 2550.6);
    assert_eq!(inc.solidarity_bases, [255.06, 1020.24, 174.1]);
    assert_eq!(inc.solidarity_amounts, [0.48, 2.14, 0.42]);
}

#[test]
fn alta_expresa_cero_vs_mes_posterior_al_cese() {
    assert_eq!(
        contribution_for(ContributionInput {
            contribution_days: Some(29),
            ..month(0.0, 0.0, 2026)
        })
        .unwrap()
        .total,
        116.67
    );
    assert_eq!(
        contribution_for(ContributionInput {
            contribution_days: Some(0),
            other: 100.0,
            ..month(0.0, 0.0, 2026)
        })
        .unwrap()
        .total,
        0.0
    );
    assert!(contribution_for(ContributionInput {
        contribution_days: Some(-1),
        ..month(0.0, 0.0, 2026)
    })
    .is_err());
    assert!(contribution_for(ContributionInput {
        contribution_days: Some(31),
        ..month(0.0, 0.0, 2026)
    })
    .is_err());
}

#[test]
fn casos_independientes_al_cruzar_minimo_y_maximo() {
    assert_eq!(
        contribution_for(month(1800.0, 0.0, 2026)).unwrap().total,
        127.08
    );
    assert_eq!(
        contribution_increment(ContributionInput {
            guards: 200.0,
            ..month(1800.0, 0.0, 2026)
        })
        .unwrap()
        .total,
        3.92
    );
    let high = contribution_for(month(6000.0, 0.0, 2026)).unwrap();
    assert_eq!(high.solidarity, 1.79);
    assert_eq!(high.total, 335.92);
}
