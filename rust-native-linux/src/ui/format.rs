use egui::Color32;

/// Formats a floating-point VND currency figure with Vietnamese dot thousand separators.
pub fn format_vnd(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let rounded = value.round() as i64;
    let negative = rounded < 0;
    let digits = rounded.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if negative {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        let rem = digits.len() - i;
        if i > 0 && rem % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

pub fn format_qty(value: f64) -> String {
    if (value.fract()).abs() < 1e-6 {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.3}", value)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

pub const TAG_COLOR_PALETTE: &[(&str, &str)] = &[
    ("Không màu", ""),
    ("Vàng nhạt", "#fef9c3"),
    ("Xanh lá", "#dcfce7"),
    ("Xanh dương", "#dbeafe"),
    ("Hồng đỏ", "#fee2e2"),
    ("Tím nhạt", "#f3e8ff"),
];

pub fn parse_hex_color(hex: &str) -> Option<Color32> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}
