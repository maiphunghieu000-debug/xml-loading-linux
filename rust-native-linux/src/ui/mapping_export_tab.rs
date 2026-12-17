use crate::excel_export::{
    default_export_columns, resolve_item_cell, CellValue, ExportColumnConfig, XML_FIELD_OPTIONS,
};
use crate::ui::app::XmlInvoiceApp;
use crate::ui::format::{format_qty, format_vnd};
use egui::{Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};

const FORMULA_TAGS: &[(&str, &str)] = &[
    ("{TenHang}", "+ Tên hàng"),
    ("{DVT}", "+ ĐVT"),
    ("{SoLuong}", "+ Số lượng"),
    ("{DonGia}", "+ Đơn giá"),
    ("{ThanhTien}", "+ Thành tiền"),
    ("{ThueSuat}", "+ Thuế suất"),
    ("{TienThue}", "+ Tiền thuế"),
    ("{SoHD}", "+ Số HĐ"),
    ("{KyHieu}", "+ Ký hiệu"),
    ("{NgayLap}", "+ Ngày lập"),
    ("{MSTBan}", "+ MST Bán"),
    ("{TenBan}", "+ Tên Bán"),
    ("{STT}", "+ STT bảng"),
];

pub fn render_mapping_export_tab(app: &mut XmlInvoiceApp, ui: &mut Ui) {
    // Top actions & Presets bar
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(
                RichText::new("Xuất file Excel (.xlsx)")
                    .strong()
                    .color(Color32::from_rgb(15, 118, 110)),
            )
            .clicked()
        {
            app.trigger_xlsx_export();
        }

        ui.separator();
        if ui.button("+ Thêm cột XML").clicked() {
            app.export_columns.push(ExportColumnConfig {
                header_name: "Cột mới".into(),
                col_type: "xml".into(),
                data_type: "text".into(),
                value: "item_name".into(),
            });
            app.sync_columns_to_portable_log();
        }
        if ui.button("+ Thêm cột Công thức").clicked() {
            app.export_columns.push(ExportColumnConfig {
                header_name: "Thành tiền sau thuế".into(),
                col_type: "formula".into(),
                data_type: "number".into(),
                value: "{ThanhTien} + {TienThue}".into(),
            });
            app.sync_columns_to_portable_log();
        }
        if ui.button("Khôi phục mặc định").clicked() {
            app.export_columns = default_export_columns();
            app.sync_columns_to_portable_log();
        }

        ui.separator();
        ui.label("Preset:");
        ui.add(
            egui::TextEdit::singleline(&mut app.preset_name_input)
                .desired_width(150.0)
                .hint_text("Tên mẫu cột..."),
        );
        if ui.button("Lưu Preset").clicked() {
            let name = app.preset_name_input.trim().to_string();
            if !name.is_empty() {
                app.save_current_as_preset(&name);
                app.preset_name_input.clear();
            }
        }
    });

    // Saved presets quick selector
    let preset_keys: Vec<(String, String)> = app
        .portable_log
        .saved_presets
        .as_object()
        .map(|map| {
            map.iter()
                .map(|(k, v)| {
                    let display = v
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or(k)
                        .to_string();
                    (k.clone(), display)
                })
                .collect()
        })
        .unwrap_or_default();

    if !preset_keys.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.small("Mẫu đã lưu:");
            let mut apply_key: Option<String> = None;
            let mut remove_key: Option<String> = None;
            for (k, name) in preset_keys {
                let active = app.portable_log.active_preset_key.as_deref() == Some(&k);
                if ui.selectable_label(active, &name).clicked() {
                    apply_key = Some(k.clone());
                }
                if ui.small_button("×").on_hover_text("Xóa preset").clicked() {
                    remove_key = Some(k);
                }
            }
            if let Some(k) = apply_key {
                app.load_preset(&k);
            }
            if let Some(k) = remove_key {
                app.delete_preset(&k);
            }
        });
    }

    ui.separator();

    // Split top: Column configuration | Bottom: Live Spreadsheet Preview
    let mut move_up: Option<usize> = None;
    let mut move_down: Option<usize> = None;
    let mut remove_idx: Option<usize> = None;
    let mut dirty = false;

    ui.collapsing(
        format!("Cấu hình {} cột ánh xạ & công thức", app.export_columns.len()),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("mapping_cols_scroll")
                .max_height(260.0)
                .show(ui, |ui| {
                    let total_cols = app.export_columns.len();
                    for idx in 0..total_cols {
                        ui.horizontal_wrapped(|ui| {
                            ui.monospace(format!("{:02}.", idx + 1));
                            if ui
                                .add_enabled(idx > 0, egui::Button::new("↑").small())
                                .clicked()
                            {
                                move_up = Some(idx);
                            }
                            if ui
                                .add_enabled(idx + 1 < total_cols, egui::Button::new("↓").small())
                                .clicked()
                            {
                                move_down = Some(idx);
                            }

                            let col = &mut app.export_columns[idx];
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut col.header_name)
                                        .desired_width(155.0)
                                        .hint_text("Tên tiêu đề cột"),
                                )
                                .changed()
                            {
                                dirty = true;
                            }

                            egui::ComboBox::from_id_salt(format!("col_type_{}", idx))
                                .width(92.0)
                                .selected_text(if col.col_type == "formula" {
                                    "Công thức"
                                } else {
                                    "Trường XML"
                                })
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_value(&mut col.col_type, "xml".into(), "Trường XML")
                                        .changed()
                                    {
                                        dirty = true;
                                    }
                                    if ui
                                        .selectable_value(
                                            &mut col.col_type,
                                            "formula".into(),
                                            "Công thức",
                                        )
                                        .changed()
                                    {
                                        dirty = true;
                                    }
                                });

                            if col.col_type == "xml" {
                                let current_label = XML_FIELD_OPTIONS
                                    .iter()
                                    .find(|(k, _, _)| *k == col.value)
                                    .map(|(_, l, _)| *l)
                                    .unwrap_or(&col.value);
                                egui::ComboBox::from_id_salt(format!("col_val_{}", idx))
                                    .width(210.0)
                                    .selected_text(current_label)
                                    .show_ui(ui, |ui| {
                                        for (val_key, label, def_type) in XML_FIELD_OPTIONS {
                                            if ui
                                                .selectable_value(
                                                    &mut col.value,
                                                    (*val_key).to_string(),
                                                    *label,
                                                )
                                                .changed()
                                            {
                                                col.data_type = (*def_type).to_string();
                                                dirty = true;
                                            }
                                        }
                                    });
                            } else {
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut col.value)
                                            .desired_width(210.0)
                                            .hint_text("{ThanhTien} + {TienThue}"),
                                    )
                                    .changed()
                                {
                                    dirty = true;
                                }
                                ui.menu_button("Chèn biến", |ui| {
                                    for (tag, label) in FORMULA_TAGS {
                                        if ui.button(*label).clicked() {
                                            col.value.push_str(tag);
                                            dirty = true;
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }

                            egui::ComboBox::from_id_salt(format!("col_dt_{}", idx))
                                .width(84.0)
                                .selected_text(match col.data_type.as_str() {
                                    "number" => "Số",
                                    "date" => "Ngày",
                                    "auto" => "Tự động",
                                    _ => "Văn bản",
                                })
                                .show_ui(ui, |ui| {
                                    for (k, lbl) in [
                                        ("text", "Văn bản"),
                                        ("number", "Số"),
                                        ("date", "Ngày"),
                                        ("auto", "Tự động"),
                                    ] {
                                        if ui
                                            .selectable_value(
                                                &mut col.data_type,
                                                k.to_string(),
                                                lbl,
                                            )
                                            .changed()
                                        {
                                            dirty = true;
                                        }
                                    }
                                });

                            if ui
                                .small_button(
                                    RichText::new("Xóa").color(Color32::from_rgb(185, 28, 28)),
                                )
                                .clicked()
                            {
                                remove_idx = Some(idx);
                            }
                        });
                    }
                });
        },
    );

    if let Some(i) = move_up {
        if i > 0 {
            app.export_columns.swap(i - 1, i);
            dirty = true;
        }
    }
    if let Some(i) = move_down {
        if i + 1 < app.export_columns.len() {
            app.export_columns.swap(i, i + 1);
            dirty = true;
        }
    }
    if let Some(i) = remove_idx {
        app.export_columns.remove(i);
        dirty = true;
    }
    if dirty {
        app.sync_columns_to_portable_log();
    }

    ui.separator();

    // Live Preview Grid (replaces Luckysheet natively in Rust!)
    let mut flat_items = Vec::new();
    for inv in &app.invoices {
        for item in &inv.items {
            flat_items.push((inv, item));
        }
    }

    ui.horizontal(|ui| {
        ui.strong("Xem trước bảng tính xuất Excel (Sheet 2 - ChiTietMatHang)");
        ui.separator();
        ui.label(format!(
            "{} dòng × {} cột",
            flat_items.len(),
            app.export_columns.len()
        ));
    });
    ui.add_space(4.0);

    if flat_items.is_empty() || app.export_columns.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            ui.label("Nạp hóa đơn XML để xem trước bảng tính trực tiếp và xuất file .xlsx.");
        });
        return;
    }

    let avail_h = ui.available_height().max(220.0);
    let mut table = TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .min_scrolled_height(avail_h)
        .max_scroll_height(avail_h)
        .column(Column::exact(42.0));

    for _ in &app.export_columns {
        table = table.column(Column::initial(130.0).at_least(70.0));
    }

    table
        .header(28.0, |mut header| {
            header.col(|ui| {
                ui.strong("#");
            });
            for col in &app.export_columns {
                header.col(|ui| {
                    ui.strong(&col.header_name);
                });
            }
        })
        .body(|body| {
            body.rows(26.0, flat_items.len(), |mut row| {
                let row_idx = row.index();
                let (inv, item) = flat_items[row_idx];
                row.col(|ui| {
                    ui.monospace(format!("{}", row_idx + 1));
                });
                for col in &app.export_columns {
                    let cell = resolve_item_cell(col, inv, item, row_idx + 1);
                    row.col(|ui| match cell {
                        CellValue::Number(v) => {
                            let s = if col.value == "item_qty" {
                                format_qty(v)
                            } else {
                                format_vnd(v)
                            };
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.monospace(s);
                            });
                        }
                        CellValue::Text(s) => {
                            ui.label(s);
                        }
                    });
                }
            });
        });
}
