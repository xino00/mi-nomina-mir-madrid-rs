use gtk4::prelude::*;
use nomina_core::format::parse_decimal_strict;

pub const ALL_MONTHS: [&str; 24] = [
    "2026-01", "2026-02", "2026-03", "2026-04", "2026-05", "2026-06", "2026-07", "2026-08",
    "2026-09", "2026-10", "2026-11", "2026-12", "2027-01", "2027-02", "2027-03", "2027-04",
    "2027-05", "2027-06", "2027-07", "2027-08", "2027-09", "2027-10", "2027-11", "2027-12",
];

pub fn parse_entry(entry: &gtk4::Entry, nullable: bool) -> Option<f64> {
    let text = entry.text();
    let parsed = parse_decimal_strict(text.as_str(), nullable);
    let invalid = matches!(parsed, Some(v) if !v.is_finite());
    if invalid {
        entry.add_css_class("error");
    } else {
        entry.remove_css_class("error");
    }
    parsed
}

pub fn format_opt_num(value: Option<f64>) -> String {
    match value {
        None => String::new(),
        Some(v) if !v.is_finite() => String::new(),
        Some(v) => {
            if v == 0.0 {
                "0".to_string()
            } else {
                format!("{v}")
            }
        }
    }
}

pub fn labeled_box(title: &str, widget: &impl IsA<gtk4::Widget>) -> gtk4::Box {
    let container = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    let label = gtk4::Label::new(Some(title));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("caption-heading");
    container.append(&label);
    container.append(widget);
    container
}

#[derive(Clone)]
pub struct NullableField {
    pub container: gtk4::Box,
    pub entry: gtk4::Entry,
    pub badge: gtk4::Label,
    pub reset_btn: gtk4::Button,
}

pub fn make_nullable_field(title: &str) -> NullableField {
    let container = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    container.set_hexpand(true);

    let label = gtk4::Label::new(Some(title));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("caption-heading");

    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some("Automático"));
    entry.set_input_purpose(gtk4::InputPurpose::Number);
    entry.set_hexpand(true);

    let meta = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let badge = gtk4::Label::new(Some("Automático"));
    badge.add_css_class("tag-badge");

    let reset_btn = gtk4::Button::with_label("Volver a automático");
    reset_btn.add_css_class("flat");
    reset_btn.set_hexpand(true);
    reset_btn.set_halign(gtk4::Align::End);

    meta.append(&badge);
    meta.append(&reset_btn);

    container.append(&label);
    container.append(&entry);
    container.append(&meta);

    NullableField {
        container,
        entry,
        badge,
        reset_btn,
    }
}

pub fn update_badge(badge: &gtk4::Label, is_manual: bool) {
    if is_manual {
        badge.set_text("Manual");
        badge.add_css_class("tag-manual");
    } else {
        badge.set_text("Automático");
        badge.remove_css_class("tag-manual");
    }
}

pub fn hsep() -> gtk4::Separator {
    gtk4::Separator::new(gtk4::Orientation::Horizontal)
}

pub fn set_entry_text_if_unfocused(entry: &gtk4::Entry, value: &str) {
    if !entry.has_focus() && entry.text().as_str() != value {
        entry.set_text(value);
    }
}

pub fn clear_box(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}
