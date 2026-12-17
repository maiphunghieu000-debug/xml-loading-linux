use egui::{ColorImage, FontData, FontDefinitions, FontFamily};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Default save folder for GDT downloaded XML invoices on Linux:
/// `$HOME/Downloads/HoaDonDienTu_GDT` or `$HOME/Documents/HoaDonDienTu_GDT` or `$HOME/HoaDonDienTu_GDT`.
pub fn default_gdt_save_dir() -> PathBuf {
    let home = env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));

    for sub in ["Downloads", "Tải xuống", "Documents", "Tài liệu"] {
        let candidate = home.join(sub);
        if candidate.is_dir() {
            return candidate.join("HoaDonDienTu_GDT");
        }
    }

    home.join("HoaDonDienTu_GDT")
}

/// Opens a file's parent folder in the user's native Linux file manager via `xdg-open`.
pub fn open_in_file_manager(path_str: &str) -> Result<(), String> {
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        return Err("Đường dẫn trống".to_string());
    }
    let path = Path::new(trimmed);
    let target = if path.is_dir() {
        path.to_path_buf()
    } else if let Some(parent) = path.parent() {
        parent.to_path_buf()
    } else {
        return Err("Không tìm thấy thư mục cha".to_string());
    };

    if !target.exists() {
        return Err(format!("Thư mục không tồn tại: {}", target.display()));
    }

    Command::new("xdg-open")
        .arg(&target)
        .spawn()
        .map_err(|e| format!("Không thể chạy xdg-open: {}", e))?;
    Ok(())
}

/// Opens an HTTP/HTTPS URL or local file in the user's default Linux browser via `xdg-open`.
pub fn open_url_in_browser(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("URL trống".to_string());
    }
    Command::new("xdg-open")
        .arg(trimmed)
        .spawn()
        .map_err(|e| format!("Không thể mở trình duyệt (xdg-open): {}", e))?;
    Ok(())
}

/// Loads a Vietnamese-capable sans-serif & monospace font from standard Linux font paths
/// (or bundled AppDir fonts) so all Vietnamese diacritics (ă, â, đ, ê, ô, ơ, ư, tone marks)
/// render crisply in native `egui` without tofu boxes.
pub fn configure_vietnamese_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let proportional_candidates = [
        // Bundled inside AppImage AppDir if present
        env::var("APPDIR")
            .ok()
            .map(|d| format!("{}/usr/share/fonts/NotoSans-Regular.ttf", d))
            .unwrap_or_default(),
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf".to_string(),
        "/usr/share/fonts/noto/NotoSans-Regular.ttf".to_string(),
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".to_string(),
        "/usr/share/fonts/TTF/DejaVuSans.ttf".to_string(),
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf".to_string(),
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf".to_string(),
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf".to_string(),
    ];

    for path in proportional_candidates {
        if path.is_empty() {
            continue;
        }
        if let Ok(bytes) = fs::read(&path) {
            fonts.font_data.insert(
                "vn_sans".to_owned(),
                FontData::from_owned(bytes).into(),
            );
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "vn_sans".to_owned());
            break;
        }
    }

    let mono_candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
    ];

    for path in mono_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert(
                "vn_mono".to_owned(),
                FontData::from_owned(bytes).into(),
            );
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "vn_mono".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

/// Decodes the embedded PNG icon into `egui::IconData` for the Linux window & taskbar.
pub fn load_app_icon() -> Option<egui::IconData> {
    let icon_bytes = include_bytes!("../assets/icons/128x128.png");
    let img = image::load_from_memory(icon_bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

/// Renders a GDT Captcha payload (raw SVG string or base64 PNG/JPEG) into an `egui::ColorImage`.
pub fn decode_captcha_to_color_image(
    is_svg: bool,
    svg_content: Option<&str>,
    image_base64: Option<&str>,
) -> Result<ColorImage, String> {
    if is_svg {
        let svg_str = svg_content
            .ok_or_else(|| "Thiếu nội dung SVG captcha".to_string())?;
        let mut opt = resvg::usvg::Options::default();
        opt.fontdb_mut().load_system_fonts();
        let tree = resvg::usvg::Tree::from_str(svg_str, &opt)
            .map_err(|e| format!("Lỗi phân tích SVG captcha: {}", e))?;
        let size = tree.size().to_int_size();
        let scale = 2.0f32;
        let width = ((size.width() as f32) * scale).ceil().max(1.0) as u32;
        let height = ((size.height() as f32) * scale).ceil().max(1.0) as u32;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| "Không thể cấp phát bộ đệm ảnh SVG".to_string())?;
        pixmap.fill(resvg::tiny_skia::Color::WHITE);
        let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        return Ok(ColorImage::from_rgba_premultiplied(
            [width as usize, height as usize],
            pixmap.data(),
        ));
    }

    let b64 = image_base64
        .ok_or_else(|| "Thiếu dữ liệu ảnh Base64 captcha".to_string())?;
    let clean_b64 = b64
        .split_once(',')
        .map(|(_, rest)| rest)
        .unwrap_or(b64)
        .trim();
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(clean_b64)
        .map_err(|e| format!("Lỗi giải mã Base64 captcha: {}", e))?;
    let dyn_img = image::load_from_memory(&raw)
        .map_err(|e| format!("Lỗi đọc ảnh captcha: {}", e))?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        rgba.as_raw(),
    ))
}
