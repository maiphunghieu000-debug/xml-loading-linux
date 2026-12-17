use crate::ui::app::XmlInvoiceApp;
use crate::ui::format::{format_qty, format_vnd};
use egui::{RichText, Ui};
use egui_extras::{Column, TableBuilder};
use std::collections::BTreeSet;

pub fn render_items_tab(app: &mut XmlInvoiceApp, ui: &mut Ui) {
    let mut all_names = BTreeSet::new();
    let mut flat_rows = Vec::new();
    let q = app.item_search.trim().to_lowercase();

    for inv in &app.invoices {
        for item in &inv.items {
            if !item.name.trim().is_empty() {
                all_names.insert(item.name.clone());
            }
            if !q.is_empty() {
                let hay = format!(
                    "{} {} {} {} {}",
                    item.name, item.unit, inv.number, inv.seller_name, inv.seller_tax
                )
                .to_lowercase();
                if !hay.contains(&q) {
                    continue;
                }
            }
            flat_rows.push((inv, item));
        }
    }

    ui.horizontal_wrapped(|ui| {
        ui.label("Tìm mặt hàng:");
        ui.add(
            egui::TextEdit::singleline(&mut app.item_search)
                .desired_width(300.0)
                .hint_text("Tên hàng hóa / dịch vụ, số HĐ, nhà cung cấp..."),
        );
        if ui.button("Xóa lọc").clicked() {
            app.item_search.clear();
        }
        ui.separator();
        ui.label(RichText::new(format!("Tổng dòng hàng: {}", flat_rows.len())).strong());
    });

    // Autocomplete suggestions when typing
    if !q.is_empty() {
        let suggestions: Vec<String> = all_names
            .iter()
            .filter(|name| name.to_lowercase().contains(&q) && name.to_lowercase() != q)
            .take(6)
            .cloned()
            .collect();
        if !suggestions.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.small("Gợi ý:");
                for s in suggestions {
                    let label = if s.chars().count() > 36 {
                        format!("{}...", s.chars().take(33).collect::<String>())
                    } else {
                        s.clone()
                    };
                    if ui.small_button(label).clicked() {
                        app.item_search = s;
                    }
                }
            });
        }
    }

    let sum_amount: f64 = flat_rows.iter().map(|(_, it)| it.amount).sum();
    let sum_tax: f64 = flat_rows.iter().map(|(_, it)| it.tax_amount).sum();

    ui.horizontal(|ui| {
        ui.label(format!("Thành tiền chưa thuế: {} đ", format_vnd(sum_amount)));
        ui.separator();
        ui.label(format!("Thuế GTGT: {} đ", format_vnd(sum_tax)));
        ui.separator();
        ui.strong(format!("Tổng cộng: {} đ", format_vnd(sum_amount + sum_tax)));
    });
    ui.separator();

    if flat_rows.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.heading("Chưa có dòng mặt hàng nào");
            ui.label("Nạp hóa đơn XML để xem chi tiết từng dòng hàng hóa dịch vụ (HHDVu).");
        });
        return;
    }

    let avail_h = ui.available_height().max(240.0);
    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .min_scrolled_height(avail_h)
        .max_scroll_height(avail_h)
        .column(Column::exact(44.0)) // STT
        .column(Column::initial(85.0)) // Số HĐ
        .column(Column::initial(92.0)) // Ngày
        .column(Column::initial(160.0)) // Bên bán
        .column(Column::remainder().at_least(220.0)) // Tên hàng
        .column(Column::initial(95.0)) // Tính chất
        .column(Column::initial(64.0)) // ĐVT
        .column(Column::initial(75.0)) // SL
        .column(Column::initial(110.0)) // Đơn giá
        .column(Column::initial(120.0)) // Thành tiền
        .column(Column::initial(64.0)) // Thuế suất
        .column(Column::initial(105.0)) // Tiền thuế
        .header(28.0, |mut header| {
            for title in [
                "STT",
                "Số HĐ",
                "Ngày lập",
                "Đơn vị bán",
                "Tên hàng hóa / dịch vụ",
                "Tính chất",
                "ĐVT",
                "SL",
                "Đơn giá",
                "Thành tiền",
                "Thuế suất",
                "Tiền thuế",
            ] {
                header.col(|ui| {
                    ui.strong(title);
                });
            }
        })
        .body(|body| {
            body.rows(28.0, flat_rows.len(), |mut row| {
                let idx = row.index();
                let (inv, item) = flat_rows[idx];
                row.col(|ui| {
                    ui.monospace(format!("{}", idx + 1));
                });
                row.col(|ui| {
                    ui.monospace(&inv.number);
                });
                row.col(|ui| {
                    ui.monospace(&inv.date);
                });
                row.col(|ui| {
                    ui.label(&inv.seller_name);
                });
                row.col(|ui| {
                    ui.label(&item.name);
                });
                row.col(|ui| {
                    ui.label(&item.nature);
                });
                row.col(|ui| {
                    ui.label(&item.unit);
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(format_qty(item.qty));
                    });
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(format_vnd(item.price));
                    });
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(format_vnd(item.amount));
                    });
                });
                row.col(|ui| {
                    ui.monospace(&item.tax_rate);
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(format_vnd(item.tax_amount));
                    });
                });
            });
        });
}
