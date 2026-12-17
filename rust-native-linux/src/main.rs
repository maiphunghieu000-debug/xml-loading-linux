mod events;
mod excel_export;
mod gdt;
mod linux_os;
mod portable_store;
mod ui;
mod xml_parser;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Trình Bóc Tách Hóa Đơn Điện Tử XML (TT78/NĐ123) — Linux Native")
        .with_inner_size([1400.0, 860.0])
        .with_min_inner_size([1024.0, 650.0])
        .with_drag_and_drop(true);

    if let Some(icon) = linux_os::load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "XMLInvoiceParser",
        options,
        Box::new(|cc| {
            linux_os::configure_vietnamese_fonts(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(ui::app::XmlInvoiceApp::new(cc)))
        }),
    )
}
