# Verificación de `mi-nomina-mir-madrid-rs`

Revisión del 19 de diciembre de 2026.

## Paridad con `mi-nomina-mir-madrid-lite`

El crate `nomina-core` porta el motor corregido de `mi-nomina-mir-madrid-lite` al céntimo, manteniendo una suite de integración equivalente en `crates/nomina-core/tests/`:

- `contributions.rs`: bases CC/CP, suelos, tope máximo 2026 (`5.101,20 €`) y 2027 (`5.340,90 €`, RDL 46/2026), los tres tramos de solidaridad en ambos ejercicios, MEI, desempleo manual `1,55 %`, altas parciales e incrementos de guardias.
- `tax.rs`: los 19 casos sintéticos contrastados con el servicio oficial de pruebas de la AEAT en 2026 (38 respuestas entre `PER=0` y `PER=1`), la minoración `REDUSMI` del art. 85.3 RIRPF en 2027 (`ALGORITMO_2027.pdf`), truncado de tipo, mínimo del 15 % y regularización con bruto restante cero.
- `receipt.rs`: conciliación aritmética de nóminas emitidas, campos obligatorios vacíos, devoluciones con signo negativo y validación de decimales/rangos.
- `engine.rs`: vigencias de tablas 2026–2027, altas de R1 a mitad de mes, promociones dentro del mes trabajado, aislamiento por fecha de días especiales (`AAAA-MM-DD`), horas editables (`24 h` hasta agosto de 2027 y `17 h` desde septiembre de 2027), migración desde formato legado `MM-DD`, aislamiento de `overrides.training` en `extra_for`, guardias pre-2026 con tarifa `0 €` y persistencia atómica XDG.
- `neto.rs`: oráculo independiente en céntimos enteros para los **720 recibos** (5 cursos × 24 meses × 3 plazos de cobro × 2 modos de proyección 2027), los **10 recibos publicados de noviembre de 2026**, el caso AEAT `A643AEF61E2BM` y la sensibilidad de `receipt_balances` al céntimo.

## Límites pendientes

- Período exacto de extras MIR pendiente de confirmación primaria específica SERMAS. Supuestos visibles y ajustes manuales disponibles.
- Para 2027 siguen pendientes las tablas nominales SERMAS, las bases mínimas definitivas y el reparto oficial de solidaridad en la orden anual. El incremento salarial general (RDL 37/2026), el SMI (RD 1013/2026), la minoración de cuota (RDL 38/2026), el tope máximo de cotización de 5.340,90 € y prórroga de tipos (RDL 46/2026, BOE 16/12/2026) y el algoritmo AEAT 2027 (16/12/2026) ya están publicados.
- La validación de escritorio se realiza sobre GTK4/libadwaita en Wayland/X11; no sustituye la comparación con nóminas reales emitidas por cada centro.
