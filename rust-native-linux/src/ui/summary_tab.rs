use crate::linux_os;
use crate::ui::app::{SortField, XmlInvoiceApp};
use crate::ui::format::{format_vnd, parse_hex_color, TAG_COLOR_PALETTE};
use egui::{Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};

pub fn render_summary_tab(app: &mut XmlInvoiceApp, ui: &mut Ui) {
    // Filter & bulk action bar
    ui.horizontal_wrapped(|ui| {
        ui.label("Tìm kiếm:");
        ui.add(
            egui::TextEdit::singleline(&mut app.summary_search)
                .desired_width(240.0)
                .hint_text("Số HĐ, ký hiệu, MST, tên đơn vị, ghi chú..."),
        );

        ui.separator();
        ui.label("MST Bên Mua:");
        ui.add(
            egui::TextEdit::singleline(&mut app.filter_buyer_tax)
                .desired_width(130.0)
                .hint_text("Lọc MST mua"),
        );

        ui.label("Từ tiền:");
        ui.add(
            egui::TextEdit::singleline(&mut app.filter_min_amount)
                .desired_width(100.0)
                .hint_text("0"),
        );
        ui.label("Đến:");
        ui.add(
            egui::TextEdit::singleline(&mut app.filter_max_amount)
                .desired_width(100.0)
                .hint_text("Không giới hạn"),
        );

        if ui.button("Xóa lọc").clicked() {
            app.summary_search.clear();
            app.filter_buyer_tax.clear();
            app.filter_min_amount.clear();
            app.filter_max_amount.clear();
        }
    });

    ui.add_space(4.0);

    // Compute filtered & sorted indices
    let search_q = app.summary_search.trim().to_lowercase();
    let buyer_q = app.filter_buyer_tax.trim().to_lowercase();
    let min_val = app.filter_min_amount.trim().parse::<f64>().ok();
    let max_val = app.filter_max_amount.trim().parse::<f64>().ok();

    let mut filtered_indices: Vec<usize> = app
        .invoices
        .iter()
        .enumerate()
        .filter(|(_, inv)| {
            if !buyer_q.is_empty() && !inv.buyer_tax.to_lowercase().contains(&buyer_q) {
                return false;
            }
            if let Some(min) = min_val {
                if inv.total_amount < min {
                    return false;
                }
            }
            if let Some(max) = max_val {
                if inv.total_amount > max {
                    return false;
                }
            }
            if !search_q.is_empty() {
                let note = app
                    .portable_log
                    .invoice_notes
                    .get(&inv.unique_key)
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let hay = format!(
                    "{} {} {} {} {} {} {} {}",
                    inv.number,
                    inv.series,
                    inv.date,
                    inv.seller_tax,
                    inv.seller_name,
                    inv.buyer_tax,
                    inv.buyer_name,
                    note
                )
                .to_lowercase();
                if !hay.contains(&search_q) {
                    return false;
                }
            }
            true
        })
        .map(|(idx, _)| idx)
        .collect();

    let asc = app.sort_ascending;
    let sort_field = app.sort_field;
    filtered_indices.sort_by(|&a, &b| {
        let ia = &app.invoices[a];
        let ib = &app.invoices[b];
        let ord = match sort_field {
            SortField::Date => ia.date.cmp(&ib.date),
            SortField::Number => ia.number.cmp(&ib.number),
            SortField::Seller => ia.seller_name.cmp(&ib.seller_name),
            SortField::Total => ia
                .total_amount
                .partial_cmp(&ib.total_amount)
                .unwrap_or(std::cmp::Ordering::Equal),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });

    // Summary totals + bulk selection actions
    let mut sum_before = 0.0f64;
    let mut sum_tax = 0.0f64;
    let mut sum_total = 0.0f64;
    for &idx in &filtered_indices {
        sum_before += app.invoices[idx].total_before_tax;
        sum_tax += app.invoices[idx].tax_amount;
        sum_total += app.invoices[idx].total_amount;
    }

    let mut pending_color_apply: Option<String> = None;
    let mut delete_selected = false;

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "Hiển thị {}/{} hóa đơn",
                filtered_indices.len(),
                app.invoices.len()
            ))
            .strong(),
        );
        ui.separator();
        ui.label(format!("Trước thuế: {} đ", format_vnd(sum_before)));
        ui.separator();
        ui.label(format!("Thuế GTGT: {} đ", format_vnd(sum_tax)));
        ui.separator();
        ui.label(
            RichText::new(format!("Tổng thanh toán: {} đ", format_vnd(sum_total)))
                .strong()
                .color(Color32::from_rgb(15, 118, 110)),
        );

        if !app.selected_keys.is_empty() {
            ui.separator();
            ui.label(format!("Đã chọn {}:", app.selected_keys.len()));
            for (label, hex) in TAG_COLOR_PALETTE {
                if ui.small_button(*label).clicked() {
                    pending_color_apply = Some((*hex).to_string());
                }
            }
            if ui
                .small_button(RichText::new("Xóa đã chọn").color(Color32::from_rgb(185, 28, 28)))
                .clicked()
            {
                delete_selected = true;
            }
        }
    });

    if let Some(hex) = pending_color_apply {
        for key in &app.selected_keys {
            if hex.is_empty() {
                app.portable_log.invoice_colors.remove(key);
            } else {
                app.portable_log
                    .invoice_colors
                    .insert(key.clone(), hex.clone());
            }
        }
        app.persist_portable_log();
    }

    if delete_selected {
        let selected = app.selected_keys.clone();
        app.invoices.retain(|inv| !selected.contains(&inv.unique_key));
        app.selected_keys.clear();
        app.status_message = format!("Đã xóa {} hóa đơn khỏi bảng kê.", selected.len());
    }

    ui.separator();

    if filtered_indices.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.heading("Chưa có hóa đơn XML nào phù hợp");
            ui.add_space(6.0);
            ui.label("Kéo thả file/thư mục XML vào cửa sổ này, chọn 'Mở File XML' / 'Mở Thư Mục', hoặc dùng 'Đồng Bộ Cổng Thuế GDT'.");
        });
        return;
    }

    let mut open_detail_key: Option<String> = None;
    let mut open_folder_path: Option<String> = None;
    let mut note_edited = false;

    let avail_h = ui.available_height().max(240.0);
    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .min_scrolled_height(avail_h)
        .max_scroll_height(avail_h)
        .column(Column::exact(32.0)) // checkbox
        .column(Column::exact(42.0)) // STT
        .column(Column::initial(92.0)) // Ngày
        .column(Column::initial(85.0)) // Ký hiệu
        .column(Column::initial(88.0)) // Số HĐ
        .column(Column::initial(110.0)) // MST Bán
        .column(Column::remainder().at_least(180.0)) // Tên Bên Bán
        .column(Column::initial(110.0)) // MST Mua
        .column(Column::initial(125.0)) // Trước thuế
        .column(Column::initial(105.0)) // Thuế
        .column(Column::initial(130.0)) // Tổng TT
        .column(Column::initial(160.0)) // Ghi chú
        .column(Column::exact(115.0)) // Thao tác
        .header(28.0, |mut header| {
            header.col(|ui| {
                let all_sel = !filtered_indices.is_empty()
                    && filtered_indices
                        .iter()
                        .all(|&i| app.selected_keys.contains(&app.invoices[i].unique_key));
                let mut checked = all_sel;
                if ui.checkbox(&mut checked, "").changed() {
                    if checked {
                        for &i in &filtered_indices {
                            app.selected_keys.insert(app.invoices[i].unique_key.clone());
                        }
                    } else {
                        for &i in &filtered_indices {
                            app.selected_keys.remove(&app.invoices[i].unique_key);
                        }
                    }
                }
            });
            header.col(|ui| {
                ui.strong("STT");
            });
            header.col(|ui| {
                if ui.selectable_label(app.sort_field == SortField::Date, "Ngày lập").clicked() {
                    app.toggle_sort(SortField::Date);
                }
            });
            header.col(|ui| {
                ui.strong("Ký hiệu");
            });
            header.col(|ui| {
                if ui.selectable_label(app.sort_field == SortField::Number, "Số HĐ").clicked() {
                    app.toggle_sort(SortField::Number);
                }
            });
            header.col(|ui| {
                ui.strong("MST Bán");
            });
            header.col(|ui| {
                if ui.selectable_label(app.sort_field == SortField::Seller, "Tên Bên Bán").clicked() {
                    app.toggle_sort(SortField::Seller);
                }
            });
            header.col(|ui| {
                ui.strong("MST Mua");
            });
            header.col(|ui| {
                ui.strong("Trước thuế");
            });
            header.col(|ui| {
                ui.strong("Tiền thuế");
            });
            header.col(|ui| {
                if ui.selectable_label(app.sort_field == SortField::Total, "Tổng cộng").clicked() {
                    app.toggle_sort(SortField::Total);
                }
            });
            header.col(|ui| {
                ui.strong("Ghi chú kế toán");
            });
            header.col(|ui| {
                ui.strong("Thao tác");
            });
        })
        .body(|body| {
            body.rows(30.0, filtered_indices.len(), |mut row| {
                let row_idx = row.index();
                let inv_idx = filtered_indices[row_idx];
                let inv = app.invoices[inv_idx].clone();
                let tag_bg = app
                    .portable_log
                    .invoice_colors
                    .get(&inv.unique_key)
                    .and_then(|hex| parse_hex_color(hex));

                row.col(|ui| {
                    let mut is_sel = app.selected_keys.contains(&inv.unique_key);
                    if ui.checkbox(&mut is_sel, "").changed() {
                        if is_sel {
                            app.selected_keys.insert(inv.unique_key.clone());
                        } else {
                            app.selected_keys.remove(&inv.unique_key);
                        }
                    }
                });
                row.col(|ui| {
                    if let Some(bg) = tag_bg {
                        ui.painter().rect_filled(ui.max_rect(), 2.0, bg);
                    }
                    ui.monospace(format!("{}", row_idx + 1));
                });
                row.col(|ui| {
                    ui.monospace(&inv.date);
                });
                row.col(|ui| {
                    ui.monospace(&inv.series);
                });
                row.col(|ui| {
                    ui.monospace(&inv.number);
                });
                row.col(|ui| {
                    ui.monospace(&inv.seller_tax);
                });
                row.col(|ui| {
                    ui.label(&inv.seller_name);
                });
                row.col(|ui| {
                    ui.monospace(&inv.buyer_tax);
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(format_vnd(inv.total_before_tax));
                    });
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(format_vnd(inv.tax_amount));
                    });
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.monospace(RichText::new(format_vnd(inv.total_amount)).strong());
                    });
                });
                row.col(|ui| {
                    let entry = app
                        .portable_log
                        .invoice_notes
                        .entry(inv.unique_key.clone())
                        .or_default();
                    let resp = ui.add(
                        egui::TextEdit::singleline(entry)
                            .desired_width(145.0)
                            .hint_text("Ghi chú..."),
                    );
                    if resp.lost_focus() {
                        note_edited = true;
                    }
                });
                row.col(|ui| {
                    if ui.small_button("Chi tiết").clicked() {
                        open_detail_key = Some(inv.unique_key.clone());
                    }
                    if ui.small_button("Thư mục").clicked() {
                        open_folder_path = Some(inv.full_path.clone());
                    }
                });
            });
        });

    if note_edited {
        app.portable_log
            .invoice_notes
            .retain(|_, v| !v.trim().is_empty());
        app.persist_portable_log();
    }

    if let Some(key) = open_detail_key {
        app.detail_invoice_key = Some(key);
    }
    if let Some(path) = open_folder_path {
        if let Err(err) = linux_os::open_in_file_manager(&path) {
            app.status_message = err;
        }
    }
}
