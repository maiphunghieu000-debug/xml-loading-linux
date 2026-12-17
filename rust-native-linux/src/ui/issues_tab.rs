use crate::linux_os;
use crate::ui::app::XmlInvoiceApp;
use egui::{Color32, RichText, Ui};

pub fn render_issues_tab(app: &mut XmlInvoiceApp, ui: &mut Ui) {
    let mut open_path: Option<String> = None;

    ui.columns(2, |cols| {
        cols[0].heading(
            RichText::new(format!("File XML lỗi ({})", app.errors.len()))
                .color(Color32::from_rgb(185, 28, 28)),
        );
        cols[0].separator();
        if app.errors.is_empty() {
            cols[0].label("Không có file XML lỗi.");
        } else {
            egui::ScrollArea::vertical()
                .id_salt("errors_scroll")
                .show(&mut cols[0], |ui| {
                    for err in &app.errors {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&err.file_name);
                                if ui.small_button("Mở thư mục").clicked() {
                                    open_path = Some(err.full_path.clone());
                                }
                            });
                            ui.colored_label(Color32::from_rgb(185, 28, 28), &err.error);
                            ui.small(&err.full_path);
                        });
                        ui.add_space(4.0);
                    }
                });
        }

        cols[1].heading(
            RichText::new(format!("Hóa đơn trùng lặp ({})", app.duplicates.len()))
                .color(Color32::from_rgb(180, 83, 9)),
        );
        cols[1].separator();
        if app.duplicates.is_empty() {
            cols[1].label("Không phát hiện hóa đơn trùng lặp.");
        } else {
            egui::ScrollArea::vertical()
                .id_salt("dups_scroll")
                .show(&mut cols[1], |ui| {
                    for dup in &app.duplicates {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&dup.file_name);
                                if ui.small_button("Mở thư mục").clicked() {
                                    open_path = Some(dup.full_path.clone());
                                }
                            });
                            ui.label(&dup.reason);
                            ui.monospace(format!("Key: {}", dup.unique_key));
                            ui.small(&dup.full_path);
                        });
                        ui.add_space(4.0);
                    }
                });
        }
    });

    if let Some(p) = open_path {
        if let Err(err) = linux_os::open_in_file_manager(&p) {
            app.status_message = err;
        }
    }
}
