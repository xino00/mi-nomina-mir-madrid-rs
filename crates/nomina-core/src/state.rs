//! Estado de configuración y escenario mensual, con persistencia XDG atómica.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::engine::add_month;
use crate::rules::{
    default_special_hours, is_special_day_key, SPECIAL_DATES, SPECIAL_MODES,
};

pub const APP_DIR_NAME: &str = "mi-nomina-mir-madrid-rs";
pub const STATE_FILE_NAME: &str = "state.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub labour: f64,
    pub holiday: f64,
    pub located_labour: f64,
    pub located_holiday: f64,
    pub special_gross: f64,
    pub other_gross: f64,
    pub gross_override: Option<f64>,
    pub ss_override: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Accumulated {
    pub enabled: bool,
    pub year: i32,
    pub gross: f64,
    pub withheld: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub end_date: String,
    pub grade_dates: [String; 5],
    pub situation: String,
    pub supported: bool,
    pub unemployment_rate: f64,
    pub forecast: Forecast,
    pub accumulated: Accumulated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hours {
    pub labour: f64,
    pub holiday: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardRowInput {
    pub date: String,
    pub mode: String,
    pub hours: f64,
    pub rate: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialDayEntry {
    pub mode: String,
    pub hours: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Overrides {
    pub tax: Option<f64>,
    pub ss: Option<f64>,
    pub salary: Option<f64>,
    pub training: Option<f64>,
    pub extra: Option<f64>,
    pub prorata: Option<f64>,
    pub labour: Option<f64>,
    pub holiday: Option<f64>,
    pub special: Option<f64>,
    pub located_special: Option<f64>,
}

impl Overrides {
    pub fn by_mode(&self, mode: &str) -> Option<f64> {
        match mode {
            "labour" => self.labour,
            "holiday" => self.holiday,
            "special" => self.special,
            "locatedSpecial" => self.located_special,
            _ => None,
        }
    }

    pub fn any_some(&self) -> bool {
        [
            self.tax,
            self.ss,
            self.salary,
            self.training,
            self.extra,
            self.prorata,
            self.labour,
            self.holiday,
            self.special,
            self.located_special,
        ]
        .iter()
        .any(Option::is_some)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vacation {
    pub enabled: bool,
    pub average: f64,
    pub fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub version: u32,
    pub configured: bool,
    pub profile: Profile,
    pub month: String,
    pub delay: i32,
    pub project_guard_increase_2027: bool,
    pub hours: Hours,
    pub rows: Vec<GuardRowInput>,
    pub special_days: BTreeMap<String, SpecialDayEntry>,
    pub overrides: Overrides,
    pub vacation: Vacation,
    pub other_gross: f64,
    pub other_deductions: f64,
}

pub fn default_special_days() -> BTreeMap<String, SpecialDayEntry> {
    SPECIAL_DATES
        .iter()
        .map(|date| {
            (
                (*date).to_string(),
                SpecialDayEntry {
                    mode: String::new(),
                    hours: default_special_hours(date),
                },
            )
        })
        .collect()
}

pub fn default_state() -> AppState {
    AppState {
        version: 1,
        configured: false,
        profile: Profile {
            end_date: String::new(),
            grade_dates: [
                "2026-01-01".to_string(),
                "2027-01-01".to_string(),
                "2028-01-01".to_string(),
                "2029-01-01".to_string(),
                "2030-01-01".to_string(),
            ],
            situation: "3".to_string(),
            supported: true,
            unemployment_rate: 1.6,
            forecast: Forecast {
                labour: 0.0,
                holiday: 0.0,
                located_labour: 0.0,
                located_holiday: 0.0,
                special_gross: 0.0,
                other_gross: 0.0,
                gross_override: None,
                ss_override: None,
            },
            accumulated: Accumulated {
                enabled: false,
                year: 2026,
                gross: 0.0,
                withheld: 0.0,
            },
        },
        month: "2026-11".to_string(),
        delay: 1,
        project_guard_increase_2027: true,
        hours: Hours {
            labour: 0.0,
            holiday: 0.0,
        },
        rows: Vec::new(),
        special_days: default_special_days(),
        overrides: Overrides::default(),
        vacation: Vacation {
            enabled: false,
            average: 0.0,
            fraction: 1.0,
        },
        other_gross: 0.0,
        other_deductions: 0.0,
    }
}

pub fn config_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join(APP_DIR_NAME).join(STATE_FILE_NAME));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .map(|h| {
            PathBuf::from(h)
                .join(".config")
                .join(APP_DIR_NAME)
                .join(STATE_FILE_NAME)
        })
}

pub fn save_state_to(state: &AppState, path: &Path) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Ruta de configuración inválida.".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear el directorio: {e}"))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("No se pudo serializar el estado: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    {
        let mut file =
            fs::File::create(&tmp).map_err(|e| format!("No se pudo escribir archivo temporal: {e}"))?;
        file.write_all(json.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("No se pudo guardar el archivo temporal: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| format!("No se pudo reemplazar el archivo de estado: {e}"))?;
    Ok(())
}

pub fn save_state(state: &AppState) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "No se encontró el directorio de configuración.".to_string())?;
    save_state_to(state, &path)
}

pub fn clear_state_at(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("No se pudo borrar el archivo de estado: {e}"))?;
    }
    Ok(())
}

pub fn clear_state() -> Result<(), String> {
    if let Some(path) = config_path() {
        clear_state_at(&path)?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedState {
    pub state: AppState,
    pub error: bool,
}

fn is_valid_ym(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && matches!(
            &s[5..7],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
}

fn check_shape(actual: &Value, expected: &Value) -> bool {
    match expected {
        Value::Null => actual.is_null() || actual.as_f64().is_some_and(f64::is_finite),
        Value::Bool(_) => actual.is_boolean(),
        Value::Number(_) => actual.as_f64().is_some_and(f64::is_finite),
        Value::String(_) => actual.is_string(),
        Value::Array(exp_arr) => {
            let Some(act_arr) = actual.as_array() else {
                return false;
            };
            if exp_arr.len() == 5 && exp_arr.iter().all(Value::is_string) {
                return act_arr.len() == 5 && act_arr.iter().all(Value::is_string);
            }
            if act_arr.len() > 100 {
                return false;
            }
            let row_shape = serde_json::json!({
                "date": "",
                "mode": "",
                "hours": 0,
                "rate": Value::Null
            });
            act_arr.iter().all(|row| check_shape(row, &row_shape))
        }
        Value::Object(exp_obj) => {
            let Some(act_obj) = actual.as_object() else {
                return false;
            };
            exp_obj
                .iter()
                .all(|(k, v)| act_obj.get(k).is_some_and(|av| check_shape(av, v)))
        }
    }
}

fn migrate_v1_json(root: &mut Map<String, Value>) -> Result<(), ()> {
    let version = root.get("version").and_then(Value::as_u64);
    if version != Some(1) {
        return Err(());
    }
    let default_val = serde_json::to_value(default_state()).map_err(|_| ())?;
    let default_obj = default_val.as_object().ok_or(())?;

    if !root.contains_key("projectGuardIncrease2027") {
        root.insert("projectGuardIncrease2027".to_string(), Value::Bool(true));
    }

    if let Some(Value::Object(overrides)) = root.get_mut("overrides") {
        for mode in SPECIAL_MODES {
            if !overrides.contains_key(*mode) {
                overrides.insert((*mode).to_string(), Value::Null);
            }
        }
    }

    let default_special = default_obj
        .get("specialDays")
        .cloned()
        .ok_or(())?;

    match root.get("specialDays") {
        None => {
            root.insert("specialDays".to_string(), default_special);
        }
        Some(Value::Object(sd)) => {
            let mut migrated = serde_json::to_value(default_special_days()).map_err(|_| ())?;
            let migrated_obj = migrated.as_object_mut().ok_or(())?;
            let mut explicit_dates = std::collections::BTreeSet::new();
            let mut legacy_entries = Vec::new();
            let entry_shape = serde_json::json!({ "mode": "", "hours": 0 });

            for (key, val) in sd {
                if SPECIAL_DATES.contains(&key.as_str()) {
                    if !check_shape(val, &entry_shape) {
                        return Err(());
                    }
                    migrated_obj.insert(key.clone(), val.clone());
                    explicit_dates.insert(key.clone());
                } else if is_special_day_key(key) {
                    let Some(mode) = val.as_str() else {
                        return Err(());
                    };
                    legacy_entries.push((key.clone(), mode.to_string()));
                } else {
                    return Err(());
                }
            }

            let has_non_empty_legacy = legacy_entries.iter().any(|(_, m)| !m.is_empty());
            if has_non_empty_legacy {
                let month = root.get("month").and_then(Value::as_str).ok_or(())?;
                let delay = root.get("delay").and_then(Value::as_i64).ok_or(())?;
                if !is_valid_ym(month) || !(0..=2).contains(&delay) {
                    return Err(());
                }
                let worked = add_month(month, -(delay as i32));
                if !is_valid_ym(&worked) {
                    return Err(());
                }
                let worked_year = &worked[0..4];
                let worked_mm = &worked[5..7];
                let month_year = &month[0..4];
                let worked_in_range = worked_year == "2026" || worked_year == "2027";

                for (day, mode) in legacy_entries {
                    if mode.is_empty() {
                        continue;
                    }
                    let target = if &day[0..2] == worked_mm {
                        let cand = format!("{worked_year}-{day}");
                        if SPECIAL_DATES.contains(&cand.as_str()) {
                            Some(cand)
                        } else if !worked_in_range {
                            let month_cand = format!("{month_year}-{day}");
                            if SPECIAL_DATES.contains(&month_cand.as_str()) {
                                Some(month_cand)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else if !worked_in_range {
                        let month_cand = format!("{month_year}-{day}");
                        if SPECIAL_DATES.contains(&month_cand.as_str()) {
                            Some(month_cand)
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some(full_date) = target {
                        if !explicit_dates.contains(&full_date) {
                            migrated_obj.insert(
                                full_date.clone(),
                                serde_json::json!({
                                    "mode": mode,
                                    "hours": default_special_hours(&full_date)
                                }),
                            );
                        }
                    } else if !worked_in_range {
                        return Err(());
                    }
                }
            }

            root.insert("specialDays".to_string(), migrated);
        }
        Some(_) => return Err(()),
    }

    Ok(())
}

pub fn load_state_from_str(raw: &str) -> LoadedState {
    let parsed: Result<Value, _> = serde_json::from_str(raw);
    let Ok(mut value) = parsed else {
        return LoadedState {
            state: default_state(),
            error: true,
        };
    };
    let Some(obj) = value.as_object_mut() else {
        return LoadedState {
            state: default_state(),
            error: true,
        };
    };
    if migrate_v1_json(obj).is_err() {
        return LoadedState {
            state: default_state(),
            error: true,
        };
    }
    let Ok(expected) = serde_json::to_value(default_state()) else {
        return LoadedState {
            state: default_state(),
            error: true,
        };
    };
    if !check_shape(&value, &expected) {
        return LoadedState {
            state: default_state(),
            error: true,
        };
    }
    match serde_json::from_value::<AppState>(value) {
        Ok(state) => LoadedState {
            state,
            error: false,
        },
        Err(_) => LoadedState {
            state: default_state(),
            error: true,
        },
    }
}

pub fn load_state_from(path: &Path) -> LoadedState {
    match fs::read_to_string(path) {
        Ok(raw) => load_state_from_str(&raw),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => LoadedState {
            state: default_state(),
            error: false,
        },
        Err(_) => LoadedState {
            state: default_state(),
            error: true,
        },
    }
}

pub fn load_state() -> LoadedState {
    match config_path() {
        Some(path) => load_state_from(&path),
        None => LoadedState {
            state: default_state(),
            error: true,
        },
    }
}
