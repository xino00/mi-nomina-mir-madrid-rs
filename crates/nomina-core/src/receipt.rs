//! Conciliación aritmética de una nómina ya emitida.

#[derive(Debug, Clone, Default)]
pub struct ReceiptInput {
    pub gross: Option<f64>,
    pub ss: Option<f64>,
    pub withheld: Option<f64>,
    pub other_deductions: Option<f64>,
    pub declared_net: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReceiptReconciliation {
    pub errors: Vec<String>,
    pub net: Option<f64>,
    pub difference: Option<f64>,
}

const MAX_FIELD: f64 = 1_000_000.0;
const MAX_DECLARED_NET: f64 = 4_000_000.0;

fn check_field(
    value: Option<f64>,
    label: &str,
    optional: bool,
    limit: f64,
    limit_label: &str,
    errors: &mut Vec<String>,
) -> Option<i64> {
    let v = match value {
        None if optional => return None,
        None => {
            errors.push(format!(
                "Introduce el importe de «{label}», también si es cero."
            ));
            return None;
        }
        Some(v) => v,
    };
    if !v.is_finite() || v.abs() > limit {
        errors.push(format!(
            "Revisa «{label}». Admite importes entre −{limit_label} y {limit_label} €."
        ));
        return None;
    }
    let cents = (v * 100.0).round() as i64;
    if (cents as f64) / 100.0 != v {
        errors.push(format!("Revisa «{label}». Admite hasta dos decimales."));
        return None;
    }
    Some(cents)
}

/// Los cuatro totales se copian del recibo. Una devolución lleva signo negativo
/// en la columna de descuentos. El líquido declarado es opcional.
pub fn reconcile_receipt(receipt: &ReceiptInput) -> ReceiptReconciliation {
    let mut errors = Vec::new();
    let gross = check_field(
        receipt.gross,
        "total devengado",
        false,
        MAX_FIELD,
        "1.000.000",
        &mut errors,
    );
    let ss = check_field(
        receipt.ss,
        "cotizaciones del trabajador",
        false,
        MAX_FIELD,
        "1.000.000",
        &mut errors,
    );
    let withheld = check_field(
        receipt.withheld,
        "IRPF retenido",
        false,
        MAX_FIELD,
        "1.000.000",
        &mut errors,
    );
    let other_deductions = check_field(
        receipt.other_deductions,
        "otros descuentos",
        false,
        MAX_FIELD,
        "1.000.000",
        &mut errors,
    );
    let declared_net = check_field(
        receipt.declared_net,
        "líquido declarado",
        true,
        MAX_DECLARED_NET,
        "4.000.000",
        &mut errors,
    );

    if !errors.is_empty() {
        return ReceiptReconciliation {
            errors,
            net: None,
            difference: None,
        };
    }

    let net_cents = gross.unwrap() - ss.unwrap() - withheld.unwrap() - other_deductions.unwrap();
    let difference = declared_net.map(|d| (net_cents - d) as f64 / 100.0);
    ReceiptReconciliation {
        errors,
        net: Some(net_cents as f64 / 100.0),
        difference,
    }
}
