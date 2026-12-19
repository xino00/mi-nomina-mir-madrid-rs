#![forbid(unsafe_code)]

pub mod contributions;
pub mod engine;
pub mod format;
pub mod money;
pub mod receipt;
pub mod rules;
pub mod state;
pub mod tax;

pub use engine::{
    active_grades_in, add_month, annual_forecast, calculate, extra_for, fixed_at, fixed_for,
    grade_on, guard_rows, month_days, monthly_raw, prorata_for, rate_for, special_day_label,
    special_days_in, valid_date, validate, weekday_es, ActiveGrades, AnnualForecast,
    CalculationResult, FixedAmount, FixedForMonth, GuardRowComputed, MonthlyRaw, RateInfo,
};
pub use money::{receipt_balances, round};
pub use receipt::{reconcile_receipt, ReceiptInput, ReceiptReconciliation};
pub use state::{
    clear_state_at, config_path, default_state, load_state, load_state_from, save_state,
    save_state_to, Accumulated, AppState, Forecast, GuardRowInput, Overrides, Profile,
    SpecialDayEntry, Vacation,
};
