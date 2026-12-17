use crate::gdt::models::{
    DownloadBatchRequest, InvoiceCategory, InvoiceDirection, InvoiceQueryFilter, NormalizedInvoice,
    StorageLayout, TaxpayerProfile,
};
use crate::ui::app::XmlInvoiceApp;
use chrono::{Datelike, Local, NaiveDate};
use egui::{Color32, RichText, TextureHandle};

pub struct GdtModalState {
    pub open: bool,
    pub step: u8, // 1 = Login / Token, 2 = Query & Download
    pub username: String,
    pub password: String,
    pub captcha_input: String,
    pub captcha_key: String,
    pub captcha_texture: Option<TextureHandle>,
    pub manual_token_mode: bool,
    pub manual_token_input: String,
    pub is_logged_in: bool,
    pub profile: Option<TaxpayerProfile>,

    // Step 2: Query filters
    pub from_date: String,
    pub to_date: String,
    pub dir_purchase: bool,
    pub dir_sold: bool,
    pub cat_coded: bool,
    pub cat_uncoded: bool,
    pub cat_sco: bool,
    pub khmshdon_filter_mode: u8, // 0=Tất cả, 1=GTGT (1), 2=Bán hàng (2)
    pub sco_captcha_key: String,
    pub sco_captcha_input: String,
    pub sco_captcha_texture: Option<TextureHandle>,

    // Storage & Download options
    pub output_dir: String,
    pub storage_layout: StorageLayout,
    pub auto_ingest: bool,
    pub skip_existing: bool,

    // Runtime progress & results
    pub is_busy: bool,
    pub queried_invoices: Vec<NormalizedInvoice>,
    pub progress_text: String,
    pub console_logs: Vec<String>,
}

impl GdtModalState {
    pub fn new(default_save_dir: String) -> Self {
        let today = Local::now().date_naive();
        let first_of_month = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
        Self {
            open: false,
            step: 1,
            username: String::new(),
            password: String::new(),
            captcha_input: String::new(),
            captcha_key: String::new(),
            captcha_texture: None,
            manual_token_mode: false,
            manual_token_input: String::new(),
            is_logged_in: false,
            profile: None,
            from_date: first_of_month.format("%d/%m/%Y").to_string(),
            to_date: today.format("%d/%m/%Y").to_string(),
            dir_purchase: true,
            dir_sold: true,
            cat_coded: true,
            cat_uncoded: true,
            cat_sco: false,
            khmshdon_filter_mode: 0,
            sco_captcha_key: String::new(),
            sco_captcha_input: String::new(),
            sco_captcha_texture: None,
            output_dir: default_save_dir,
            storage_layout: StorageLayout::OriginalDateSharding,
            auto_ingest: true,
            skip_existing: true,
            is_busy: false,
            queried_invoices: Vec::new(),
            progress_text: String::new(),
            console_logs: Vec::new(),
        }
    }

    pub fn push_log(&mut self, line: impl Into<String>) {
        let ts = Local::now().format("%H:%M:%S");
        self.console_logs.push(format!("[{}] {}", ts, line.into()));
        if self.console_logs.len() > 250 {
            let excess = self.console_logs.len() - 250;
            self.console_logs.drain(0..excess);
        }
    }

    fn apply_date_preset(&mut self, preset: &str) {
        let today = Local::now().date_naive();
        match preset {
            "this_month" => {
                if let Some(d) = NaiveDate::from_ymd_opt(today.year(), today.month(), 1) {
                    self.from_date = d.format("%d/%m/%Y").to_string();
                    self.to_date = today.format("%d/%m/%Y").to_string();
                }
            }
            "prev_month" => {
                let (py, pm) = if today.month() == 1 {
                    (today.year() - 1, 12)
                } else {
                    (today.year(), today.month() - 1)
                };
                if let Some(start) = NaiveDate::from_ymd_opt(py, pm, 1) {
                    let next_month_first =
                        NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
                    let end = next_month_first
                        .pred_opt()
                        .unwrap_or(start);
                    self.from_date = start.format("%d/%m/%Y").to_string();
                    self.to_date = end.format("%d/%m/%Y").to_string();
                }
            }
            "this_quarter" => {
                let q_month = ((today.month() - 1) / 3) * 3 + 1;
                if let Some(d) = NaiveDate::from_ymd_opt(today.year(), q_month, 1) {
                    self.from_date = d.format("%d/%m/%Y").to_string();
                    self.to_date = today.format("%d/%m/%Y").to_string();
                }
            }
            "this_year" => {
                if let Some(d) = NaiveDate::from_ymd_opt(today.year(), 1, 1) {
                    self.from_date = d.format("%d/%m/%Y").to_string();
                    self.to_date = today.format("%d/%m/%Y").to_string();
                }
            }
            _ => {}
        }
    }
}

pub fn render_gdt_modal(app: &mut XmlInvoiceApp, ctx: &egui::Context) {
    if !app.gdt.open {
        return;
    }

    let mut open = app.gdt.open;
    let mut trigger_fetch_captcha: Option<bool> = None;
    let mut trigger_login = false;
    let mut trigger_manual_token = false;
    let mut trigger_logout = false;
    let mut trigger_query = false;
    let mut trigger_download = false;
    let mut trigger_cancel = false;
    let mut trigger_pick_dir = false;

    egui::Window::new("Đồng Bộ Cổng Hóa Đơn Điện Tử Tổng Cục Thuế (GDT)")
        .open(&mut open)
        .default_size([760.0, 620.0])
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.gdt.step, 1, "Bước 1: Đăng nhập Cổng Thuế");
                ui.add_enabled_ui(app.gdt.is_logged_in, |ui| {
                    ui.selectable_value(&mut app.gdt.step, 2, "Bước 2: Quét & Tải XML gốc");
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.gdt.is_logged_in {
                        if ui.button("Đăng xuất").clicked() {
                            trigger_logout = true;
                        }
                        ui.colored_label(
                            Color32::from_rgb(22, 163, 74),
                            format!("Đã kết nối MST {}", app.gdt.username),
                        );
                    }
                });
            });
            ui.separator();

            if app.gdt.step == 1 {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut app.gdt.manual_token_mode,
                        false,
                        "Đăng nhập MST + Mật khẩu + Captcha",
                    );
                    ui.selectable_value(
                        &mut app.gdt.manual_token_mode,
                        true,
                        "Nạp JWT Token thủ công",
                    );
                });
                ui.add_space(8.0);

                egui::Grid::new("gdt_login_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Mã số thuế (MST):");
                        ui.add(
                            egui::TextEdit::singleline(&mut app.gdt.username)
                                .desired_width(260.0)
                                .hint_text("Ví dụ: 0317264107"),
                        );
                        ui.end_row();

                        if !app.gdt.manual_token_mode {
                            ui.label("Mật khẩu Cổng Thuế:");
                            ui.add(
                                egui::TextEdit::singleline(&mut app.gdt.password)
                                    .password(true)
                                    .desired_width(260.0),
                            );
                            ui.end_row();

                            ui.label("Ảnh Captcha:");
                            ui.horizontal(|ui| {
                                if let Some(tex) = &app.gdt.captcha_texture {
                                    ui.add(egui::Image::from_texture(egui::load::SizedTexture::from_handle(tex)).max_size(egui::vec2(210.0, 56.0)));
                                } else {
                                    ui.label("Chưa tải Captcha");
                                }
                                if ui.button("Tải lại Captcha").clicked() {
                                    trigger_fetch_captcha = Some(false);
                                }
                            });
                            ui.end_row();

                            ui.label("Mã Captcha:");
                            ui.add(
                                egui::TextEdit::singleline(&mut app.gdt.captcha_input)
                                    .desired_width(180.0)
                                    .hint_text("Nhập ký tự trong ảnh"),
                            );
                            ui.end_row();
                        } else {
                            ui.label("JWT Token (Cookie jwt):");
                            ui.add(
                                egui::TextEdit::multiline(&mut app.gdt.manual_token_input)
                                    .desired_rows(3)
                                    .desired_width(480.0)
                                    .hint_text("Dán chuỗi JWT từ hoadondientu.gdt.gov.vn..."),
                            );
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if !app.gdt.manual_token_mode {
                        if ui
                            .add_enabled(!app.gdt.is_busy, egui::Button::new("Đăng nhập Cổng Thuế"))
                            .clicked()
                        {
                            trigger_login = true;
                        }
                    } else if ui
                        .add_enabled(!app.gdt.is_busy, egui::Button::new("Xác thực JWT Token"))
                        .clicked()
                    {
                        trigger_manual_token = true;
                    }
                });

                if let Some(prof) = &app.gdt.profile {
                    ui.add_space(8.0);
                    ui.group(|ui| {
                        ui.strong("Hồ sơ người nộp thuế:");
                        ui.label(format!(
                            "Đơn vị: {}",
                            prof.ten.as_deref().unwrap_or("—")
                        ));
                        ui.label(format!(
                            "Địa chỉ: {}",
                            prof.dchi.as_deref().unwrap_or("—")
                        ));
                        ui.label(format!(
                            "Cơ quan thuế: {}",
                            prof.cqt.as_deref().unwrap_or("—")
                        ));
                    });
                }
            } else {
                // Step 2: Query & Download
                ui.horizontal_wrapped(|ui| {
                    ui.label("Khoảng ngày nhanh:");
                    if ui.small_button("Tháng này").clicked() {
                        app.gdt.apply_date_preset("this_month");
                    }
                    if ui.small_button("Tháng trước").clicked() {
                        app.gdt.apply_date_preset("prev_month");
                    }
                    if ui.small_button("Quý này").clicked() {
                        app.gdt.apply_date_preset("this_quarter");
                    }
                    if ui.small_button("Năm nay").clicked() {
                        app.gdt.apply_date_preset("this_year");
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Từ ngày (DD/MM/YYYY):");
                    ui.add(egui::TextEdit::singleline(&mut app.gdt.from_date).desired_width(110.0));
                    ui.label("Đến ngày:");
                    ui.add(egui::TextEdit::singleline(&mut app.gdt.to_date).desired_width(110.0));
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Chiều hóa đơn:");
                    ui.checkbox(&mut app.gdt.dir_purchase, "Mua vào (purchase)");
                    ui.checkbox(&mut app.gdt.dir_sold, "Bán ra (sold)");
                    ui.separator();
                    ui.label("Mẫu số:");
                    ui.radio_value(&mut app.gdt.khmshdon_filter_mode, 0, "Tất cả");
                    ui.radio_value(&mut app.gdt.khmshdon_filter_mode, 1, "GTGT (1)");
                    ui.radio_value(&mut app.gdt.khmshdon_filter_mode, 2, "Bán hàng (2)");
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Nhóm hóa đơn:");
                    ui.checkbox(&mut app.gdt.cat_coded, "Có mã CQT");
                    ui.checkbox(&mut app.gdt.cat_uncoded, "Không mã CQT");
                    ui.checkbox(&mut app.gdt.cat_sco, "Máy tính tiền (SCO)");
                });

                if app.gdt.cat_sco {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Captcha SCO:");
                            if let Some(tex) = &app.gdt.sco_captcha_texture {
                                ui.add(egui::Image::from_texture(egui::load::SizedTexture::from_handle(tex)).max_size(egui::vec2(170.0, 44.0)));
                            }
                            if ui.small_button("Lấy Captcha SCO").clicked() {
                                trigger_fetch_captcha = Some(true);
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut app.gdt.sco_captcha_input)
                                    .desired_width(120.0)
                                    .hint_text("Mã SCO"),
                            );
                        });
                    });
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Thư mục lưu:");
                    ui.add(egui::TextEdit::singleline(&mut app.gdt.output_dir).desired_width(380.0));
                    if ui.button("Chọn thư mục").clicked() {
                        trigger_pick_dir = true;
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Cấu trúc thư mục:");
                    ui.radio_value(
                        &mut app.gdt.storage_layout,
                        StorageLayout::OriginalDateSharding,
                        "Theo ngày (YYYY-MM-DD)",
                    );
                    ui.radio_value(
                        &mut app.gdt.storage_layout,
                        StorageLayout::HierarchicalByMonthAndDirection,
                        "Theo Tháng & Chiều (YYYY/MM/purchase|sold)",
                    );
                });

                ui.horizontal(|ui| {
                    ui.checkbox(&mut app.gdt.skip_existing, "Bỏ qua XML đã tải");
                    ui.checkbox(&mut app.gdt.auto_ingest, "Tự động nạp XML vừa tải vào Bảng kê");
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!app.gdt.is_busy, egui::Button::new("1. Quét danh sách hóa đơn"))
                        .clicked()
                    {
                        trigger_query = true;
                    }
                    let dl_label = format!(
                        "2. Tải {} hồ sơ XML gốc",
                        app.gdt.queried_invoices.len()
                    );
                    if ui
                        .add_enabled(
                            !app.gdt.is_busy && !app.gdt.queried_invoices.is_empty(),
                            egui::Button::new(RichText::new(dl_label).strong()),
                        )
                        .clicked()
                    {
                        trigger_download = true;
                    }
                    if app.gdt.is_busy {
                        if ui
                            .button(RichText::new("Hủy tác vụ").color(Color32::from_rgb(185, 28, 28)))
                            .clicked()
                        {
                            trigger_cancel = true;
                        }
                    }
                });
            }

            if !app.gdt.progress_text.is_empty() {
                ui.add_space(4.0);
                ui.colored_label(Color32::from_rgb(15, 118, 110), &app.gdt.progress_text);
            }

            ui.separator();
            ui.strong("Nhật ký kết nối Cổng Thuế (Live Console):");
            egui::ScrollArea::vertical()
                .id_salt("gdt_console_scroll")
                .max_height(150.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &app.gdt.console_logs {
                        ui.monospace(line);
                    }
                });
        });

    app.gdt.open = open;

    if let Some(is_sco) = trigger_fetch_captcha {
        app.spawn_gdt_captcha(is_sco);
    }
    if trigger_login {
        app.spawn_gdt_login();
    }
    if trigger_manual_token {
        app.spawn_gdt_manual_token();
    }
    if trigger_logout {
        app.spawn_gdt_logout();
    }
    if trigger_pick_dir {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            app.gdt.output_dir = folder.to_string_lossy().to_string();
        }
    }
    if trigger_query {
        let mut directions = Vec::new();
        if app.gdt.dir_purchase {
            directions.push(InvoiceDirection::Purchase);
        }
        if app.gdt.dir_sold {
            directions.push(InvoiceDirection::Sold);
        }
        let mut categories = Vec::new();
        if app.gdt.cat_coded {
            categories.push(InvoiceCategory::StandardCoded);
        }
        if app.gdt.cat_uncoded {
            categories.push(InvoiceCategory::StandardUncoded);
        }
        if app.gdt.cat_sco {
            categories.push(InvoiceCategory::PosCashRegister);
        }
        let khmshdon_filter = match app.gdt.khmshdon_filter_mode {
            1 => vec![1],
            2 => vec![2],
            _ => Vec::new(),
        };

        let filter = InvoiceQueryFilter {
            username: app.gdt.username.trim().to_string(),
            from_date: app.gdt.from_date.trim().to_string(),
            to_date: app.gdt.to_date.trim().to_string(),
            directions,
            categories,
            khmshdon_filter,
            tthai_filter: Vec::new(),
            sco_captcha_key: if app.gdt.sco_captcha_key.is_empty() {
                None
            } else {
                Some(app.gdt.sco_captcha_key.clone())
            },
            sco_captcha_value: if app.gdt.sco_captcha_input.trim().is_empty() {
                None
            } else {
                Some(app.gdt.sco_captcha_input.trim().to_string())
            },
        };
        app.spawn_gdt_query(filter);
    }
    if trigger_download {
        let req = DownloadBatchRequest {
            username: app.gdt.username.trim().to_string(),
            invoices: app.gdt.queried_invoices.clone(),
            output_dir: if app.gdt.output_dir.trim().is_empty() {
                None
            } else {
                Some(app.gdt.output_dir.trim().to_string())
            },
            storage_layout: app.gdt.storage_layout,
            skip_existing: app.gdt.skip_existing,
            max_concurrency: None,
        };
        app.spawn_gdt_download(req, app.gdt.auto_ingest);
    }
    if trigger_cancel {
        crate::gdt::cancel_operations(&app.gdt_state);
        app.gdt.push_log("Đã gửi tín hiệu hủy tác vụ Cổng Thuế...");
    }
}
