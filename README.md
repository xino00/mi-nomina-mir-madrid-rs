# Mi nómina MIR Madrid · Rust (Linux nativo)

Clon nativo de escritorio para Linux (GTK4 + libadwaita) en Rust de [mi-nomina-mir-madrid-lite](https://github.com/xino00/mi-nomina-mir-madrid-lite): estimación mensual de nómina MIR R1–R5 del SERMAS, jornada completa y situación ordinaria, 2026–2027.

Funciona 100 % en local, sin cuenta, sin servidor y sin conexiones de red en ejecución. El perfil y el escenario actual se guardan en `$XDG_CONFIG_HOME/mi-nomina-mir-madrid-rs/state.json` (por defecto `~/.config/mi-nomina-mir-madrid-rs/state.json`).

## Criterios normativos (revisión 19/12/2026)

- **Guardias por fecha trabajada**, a mes vencido por defecto. Julio de 2026 y enero de 2027 son vigencias distintas. En 2027 se proyecta por defecto el +4,5 % del RDL 37/2026 sobre la tabla base de julio (desmarcable para comparar; no afecta a 2026 ni a tarifas manuales).
- **Formación 2027** (RD 951/2026): 18/28/38/48/58 % sobre sueldo, sustituyendo el complemento anterior. Sueldo base 2027 estimado en 1.449,67 € (+4,5 %), pendiente de tabla SERMAS.
- **Cotización por mes devengado** (Orden PJC/297/2026 + **RDL 46/2026**, BOE 16/12/2026): bases CC y CP distintas, prorrata, topes (**5.340,90 €** en 2027, +4,7 %), MEI (0,15 % / 0,17 %) y solidaridad. Tipos de CC, FP y desempleo (1,60 % ordinario) prorrogados en 2027.
- **Días especiales** (24, 25 y 31 de diciembre; 1 y 6 de enero): bloque propio aislado por fecha completa (`AAAA-MM-DD`), horas editables por día (24 h por defecto hasta agosto de 2027 y 17 h desde septiembre de 2027 por el RD 951/2026), tarifa fija de 24 h para el 1 y 6 de enero de 2026 y tarifa manual del centro.
- **IRPF**: algoritmos oficiales **AEAT 2026 y 2027** (`ALGORITMO_2027.pdf`, 16/12/2026), incluyendo la minoración de cuota `REDUSMI` del art. 85.3 RIRPF (RDL 38/2026) en 2027 y mínimo del 15 % por relación laboral especial.
- **Comprobar una nómina emitida**: conciliación exacta al céntimo de total devengado, Seguridad Social, IRPF, demás descuentos y líquido declarado (admitiendo devoluciones con signo negativo).

Consulta [fuentes y criterios](docs/FUENTES.md) y [verificación](docs/VERIFICACION.md).

## Estructura del workspace

- `crates/nomina-core`: motor puro en Rust (`#![forbid(unsafe_code)]`, sin dependencias gráficas), persistencia XDG atómica y suite completa de pruebas de paridad al céntimo.
- `crates/nomina-gtk`: interfaz nativa GTK4 + libadwaita (`mi-nomina-mir-madrid`), con tema claro/oscuro/sistema, copia del resumen al portapapeles y enlaces clicables a fuentes oficiales.

## Requisitos de compilación

- Rust estable (`rustc` / `cargo`)
- Cabeceras de GTK4 y libadwaita:
  - **Fedora:** `sudo dnf install -y gtk4-devel libadwaita-devel`
  - **Debian / Ubuntu:** `sudo apt install -y libgtk-4-dev libadwaita-1-dev pkg-config`
  - **Arch:** `sudo pacman -S gtk4 libadwaita`

## Compilar, probar y ejecutar

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release
./target/release/mi-nomina-mir-madrid
```

Para instalar el lanzador de escritorio para tu usuario:

```sh
install -Dm755 target/release/mi-nomina-mir-madrid ~/.local/bin/mi-nomina-mir-madrid
install -Dm644 assets/mi-nomina-mir-madrid.svg ~/.local/share/icons/hicolor/scalable/apps/mi-nomina-mir-madrid.svg
install -Dm644 assets/mi-nomina-mir-madrid.desktop ~/.local/share/applications/mi-nomina-mir-madrid.desktop
```

## Licencia

MIT. Véase [LICENSE](LICENSE).
