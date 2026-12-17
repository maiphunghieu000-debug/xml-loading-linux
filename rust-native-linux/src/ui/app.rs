use crate::events::{AppEvent, EventSink};
use crate::excel_export::{default_export_columns, export_invoices_to_xlsx, ExportColumnConfig};
use crate::gdt::auth::GdtClientState;
use crate::gdt::models::{DownloadBatchRequest, InvoiceQueryFilter};
use crate::linux_os;
use crate::portable_store::{self, PortableAppLog};
use crate::ui::format::{format_qty, format_vnd};
use crate::ui::gdt_modal::{render_gdt_modal, GdtModalState};
use crate::ui::{issues_tab, items_tab, mapping_export_tab, summary_tab};
use crate::xml_parser::{
    build_candidates_from_paths, parse_xml_inputs_parallel, ParsedDuplicateFile,
    ParsedErrorFile, ParsedInvoice,
};
use egui::{Color32, RichText, TextureOptions};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use tokio::runtime::Runtime;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Summary,
    Items,
    Issues,
    MappingExport,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Date,
    Number,
    Seller,
    Total,
}

pub struct XmlInvoiceApp {
    pub runtime: Arc<Runtime>,
    pub gdt_state: Arc<GdtClientState>,
    pub sink: EventSink,
    rx: Receiver<AppEvent>,

    pub active_tab: ActiveTab,
    pub invoices: Vec<ParsedInvoice>,
    pub duplicates: Vec<ParsedDuplicateFile>,
    pub errors: Vec<ParsedErrorFile>,
    pub loaded_root_folders: Vec<String>,

    pub portable_log: PortableAppLog,
    pub portable_log_path: String,
    pub export_columns: Vec<ExportColumnConfig>,
    pub preset_name_input: String,

    // Filters & sorting
    pub summary_search: String,
    pub filter_buyer_tax: String,
    pub filter_min_amount: String,
    pub filter_max_amount: String,
    pub item_search: String,
    pub sort_field: SortField,
    pub sort_ascending: bool,
    pub selected_keys: HashSet<String>,

    // Modals & Progress
    pub detail_invoice_key: Option<String>,
    pub gdt: GdtModalState,
    pub is_importing: bool,
    pub import_progress: (usize, usize),
    pub status_message: String,
}

impl XmlInvoiceApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("Không thể khởi tạo Tokio runtime"),
        );

        let (tx, rx) = mpsc::channel();
        let sink = EventSink::new(tx);

        let default_dir = linux_os::default_gdt_save_dir();
        let gdt_state = Arc::new(
            crate::gdt::init_gdt_state(default_dir.clone(), None)
                .expect("Không thể khởi tạo GdtClientState"),
        );

        let (portable_log, portable_log_path) = match portable_store::ensure_log_file_exists() {
            Ok(resp) => (resp.data, resp.path),
            Err(_) => (PortableAppLog::default(), String::from("XMLInvoiceParser.log")),
        };

        let export_columns = if !portable_log.current_columns.is_empty() {
            let parsed: Vec<ExportColumnConfig> = portable_log
                .current_columns
                .iter()
                .filter_map(|v| serde_json::from_value(v.clone()).ok())
                .collect();
            if parsed.is_empty() {
                default_export_columns()
            } else {
                parsed
            }
        } else {
            default_export_columns()
        };

        Self {
            runtime,
            gdt_state,
            sink,
            rx,
            active_tab: ActiveTab::Summary,
            invoices: Vec::new(),
            duplicates: Vec::new(),
            errors: Vec::new(),
            loaded_root_folders: Vec::new(),
            portable_log,
            portable_log_path,
            export_columns,
            preset_name_input: String::new(),
            summary_search: String::new(),
            filter_buyer_tax: String::new(),
            filter_min_amount: String::new(),
            filter_max_amount: String::new(),
            item_search: String::new(),
            sort_field: SortField::Date,
            sort_ascending: false,
            selected_keys: HashSet::new(),
            detail_invoice_key: None,
            gdt: GdtModalState::new(default_dir.to_string_lossy().to_string()),
            is_importing: false,
            import_progress: (0, 0),
            status_message: "Sẵn sàng. Kéo thả file/thư mục XML hoặc chọn nguồn dữ liệu.".to_string(),
        }
    }

    pub fn toggle_sort(&mut self, field: SortField) {
        if self.sort_field == field {
            self.sort_ascending = !self.sort_ascending;
        } else {
            self.sort_field = field;
            self.sort_ascending = false;
        }
    }

    pub fn persist_portable_log(&mut self) {
        if let Ok(path) = portable_store::save_log_file(self.portable_log.clone()) {
            self.portable_log_path = path;
        }
    }

    pub fn sync_columns_to_portable_log(&mut self) {
        self.portable_log.current_columns = self
            .export_columns
            .iter()
            .filter_map(|c| serde_json::to_value(c).ok())
            .collect();
        self.persist_portable_log();
    }

    pub fn save_current_as_preset(&mut self, name: &str) {
        let key = format!("preset_{}", chrono::Utc::now().timestamp_millis());
        let cols_json = serde_json::to_value(&self.export_columns).unwrap_or(serde_json::json!([]));
        if let Some(obj) = self.portable_log.saved_presets.as_object_mut() {
            obj.insert(
                key.clone(),
                serde_json::json!({
                    "name": name,
                    "columns": cols_json
                }),
            );
        }
        self.portable_log.active_preset_key = Some(key);
        self.persist_portable_log();
        self.status_message = format!("Đã lưu preset '{}'.", name);
    }

    pub fn load_preset(&mut self, key: &str) {
        if let Some(cols_val) = self
            .portable_log
            .saved_presets
            .get(key)
            .and_then(|p| p.get("columns"))
            .and_then(|c| c.as_array())
        {
            let parsed: Vec<ExportColumnConfig> = cols_val
                .iter()
                .filter_map(|v| serde_json::from_value(v.clone()).ok())
                .collect();
            if !parsed.is_empty() {
                self.export_columns = parsed;
                self.portable_log.active_preset_key = Some(key.to_string());
                self.sync_columns_to_portable_log();
            }
        }
    }

    pub fn delete_preset(&mut self, key: &str) {
        if let Some(obj) = self.portable_log.saved_presets.as_object_mut() {
            obj.remove(key);
        }
        if self.portable_log.active_preset_key.as_deref() == Some(key) {
            self.portable_log.active_preset_key = None;
        }
        self.persist_portable_log();
    }

    pub fn start_parse_paths(&mut self, paths: Vec<String>, append: bool, sync_mode: bool) {
        if paths.is_empty() {
            return;
        }
        self.is_importing = true;
        self.import_progress = (0, 0);
        self.status_message = "Đang quét và bóc tách tệp XML đa luồng...".to_string();

        let existing_keys: Vec<String> = if append {
            self.invoices.iter().map(|i| i.unique_key.clone()).collect()
        } else {
            Vec::new()
        };
        let existing_paths: Vec<String> = if append {
            self.invoices.iter().map(|i| i.full_path.clone()).collect()
        } else {
            Vec::new()
        };

        let sink = self.sink.clone();
        std::thread::spawn(move || {
            let (candidates, roots) = build_candidates_from_paths(&paths);
            if candidates.is_empty() {
                sink.emit(AppEvent::XmlImportError(
                    "Không tìm thấy tệp .xml nào trong lựa chọn.".to_string(),
                ));
                return;
            }
            let summary = parse_xml_inputs_parallel(
                candidates,
                roots,
                &existing_keys,
                &existing_paths,
                sync_mode,
                sync_mode,
                Some(&sink),
            );
            sink.emit(AppEvent::XmlBatchComplete { summary, append });
        });
    }

    pub fn trigger_xlsx_export(&mut self) {
        if self.invoices.is_empty() {
            self.status_message = "Chưa có hóa đơn để xuất Excel.".to_string();
            return;
        }
        let default_name = format!(
            "BangKeHoaDon_{}.xlsx",
            chrono::Local::now().format("%Y%m%d_%H%M")
        );
        let Some(save_path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("Excel Workbook", &["xlsx"])
            .save_file()
        else {
            return;
        };

        let invoices = self.invoices.clone();
        let columns = self.export_columns.clone();
        let notes = self.portable_log.invoice_notes.clone();
        let sink = self.sink.clone();
        self.status_message = "Đang xuất file Excel (.xlsx)...".to_string();

        std::thread::spawn(move || {
            let res = export_invoices_to_xlsx(&save_path, &invoices, &columns, &notes);
            sink.emit(AppEvent::ExcelExportFinished(res));
        });
    }

    pub fn spawn_gdt_captcha(&mut self, is_sco: bool) {
        let state = Arc::clone(&self.gdt_state);
        let sink = self.sink.clone();
        self.gdt.push_log(if is_sco {
            "Đang tải Captcha SCO từ Cổng Thuế..."
        } else {
            "Đang tải Captcha đăng nhập từ Cổng Thuế..."
        });
        self.runtime.spawn(async move {
            let result = crate::gdt::get_captcha(&state, is_sco).await;
            sink.emit(AppEvent::GdtCaptchaLoaded { is_sco, result });
        });
    }

    pub fn spawn_gdt_login(&mut self) {
        let state = Arc::clone(&self.gdt_state);
        let sink = self.sink.clone();
        let username = self.gdt.username.trim().to_string();
        let password = self.gdt.password.clone();
        let cvalue = self.gdt.captcha_input.trim().to_string();
        let ckey = self.gdt.captcha_key.clone();
        self.gdt.is_busy = true;
        self.gdt.push_log(format!("Đang đăng nhập MST {}...", username));
        self.runtime.spawn(async move {
            let res = crate::gdt::login(&state, &username, &password, &cvalue, &ckey).await;
            sink.emit(AppEvent::GdtLoginFinished(res));
        });
    }

    pub fn spawn_gdt_manual_token(&mut self) {
        let state = Arc::clone(&self.gdt_state);
        let sink = self.sink.clone();
        let username = self.gdt.username.trim().to_string();
        let token = self.gdt.manual_token_input.clone();
        self.gdt.is_busy = true;
        self.gdt.push_log(format!("Đang nạp JWT Token cho MST {}...", username));
        self.runtime.spawn(async move {
            let res = crate::gdt::set_manual_token(&state, &username, &token).await;
            sink.emit(AppEvent::GdtLoginFinished(res));
        });
    }

    pub fn spawn_gdt_logout(&mut self) {
        let state = Arc::clone(&self.gdt_state);
        let sink = self.sink.clone();
        let username = self.gdt.username.trim().to_string();
        self.gdt.is_logged_in = false;
        self.gdt.profile = None;
        self.gdt.step = 1;
        self.gdt.queried_invoices.clear();
        self.runtime.spawn(async move {
            crate::gdt::logout(&state, Some(&sink), &username).await;
        });
    }

    pub fn spawn_gdt_query(&mut self, filter: InvoiceQueryFilter) {
        let state = Arc::clone(&self.gdt_state);
        let sink = self.sink.clone();
        self.gdt.is_busy = true;
        self.gdt.queried_invoices.clear();
        self.gdt.push_log(format!(
            "Bắt đầu quét danh sách hóa đơn ({} -> {})...",
            filter.from_date, filter.to_date
        ));
        self.runtime.spawn(async move {
            let res = crate::gdt::query_invoices(&state, Some(&sink), filter).await;
            sink.emit(AppEvent::GdtQueryFinished(res));
        });
    }

    pub fn spawn_gdt_download(&mut self, req: DownloadBatchRequest, auto_ingest: bool) {
        let state = Arc::clone(&self.gdt_state);
        let sink = self.sink.clone();
        self.gdt.is_busy = true;
        self.gdt
            .push_log(format!("Bắt đầu tải {} hồ sơ XML gốc...", req.invoices.len()));
        self.runtime.spawn(async move {
            let result = crate::gdt::download_batch(&state, Some(&sink), req).await;
            sink.emit(AppEvent::GdtDownloadBatchFinished {
                result,
                auto_ingest,
            });
        });
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::XmlImportProgress(p) => {
                    self.import_progress = (p.processed, p.total);
                    self.status_message = format!("Đang bóc tách XML: {}/{}", p.processed, p.total);
                }
                AppEvent::XmlBatchComplete { summary, append } => {
                    self.is_importing = false;
                    if !append {
                        self.invoices = summary.invoices;
                        self.duplicates = summary.duplicates;
                        self.errors = summary.errors;
                        self.loaded_root_folders = summary.root_folders;
                        self.selected_keys.clear();
                    } else {
                        self.invoices.extend(summary.invoices);
                        self.duplicates.extend(summary.duplicates);
                        self.errors.extend(summary.errors);
                        for r in summary.root_folders {
                            if !self.loaded_root_folders.contains(&r) {
                                self.loaded_root_folders.push(r);
                            }
                        }
                    }
                    self.status_message = format!(
                        "Hoàn tất: {} hóa đơn hợp lệ, {} trùng, {} lỗi ({} ms, {} luồng).",
                        self.invoices.len(),
                        self.duplicates.len(),
                        self.errors.len(),
                        summary.elapsed_ms,
                        summary.threads_used
                    );
                }
                AppEvent::XmlImportError(msg) => {
                    self.is_importing = false;
                    self.status_message = msg;
                }
                AppEvent::GdtCaptchaLoaded { is_sco, result } => match result {
                    Ok(ch) => {
                        let decoded = linux_os::decode_captcha_to_color_image(
                            ch.is_svg,
                            Some(&ch.raw_content),
                            Some(&ch.data_url),
                        );
                        match decoded {
                            Ok(img) => {
                                let tex = ctx.load_texture(
                                    if is_sco { "gdt_sco_captcha" } else { "gdt_captcha" },
                                    img,
                                    TextureOptions::LINEAR,
                                );
                                if is_sco {
                                    self.gdt.sco_captcha_key = ch.ckey;
                                    self.gdt.sco_captcha_texture = Some(tex);
                                    self.gdt.push_log("Đã tải Captcha SCO.");
                                } else {
                                    self.gdt.captcha_key = ch.ckey;
                                    self.gdt.captcha_texture = Some(tex);
                                    self.gdt.push_log("Đã tải Captcha đăng nhập.");
                                }
                            }
                            Err(e) => self.gdt.push_log(format!("Lỗi giải mã ảnh Captcha: {}", e)),
                        }
                    }
                    Err(e) => self.gdt.push_log(format!("Lỗi tải Captcha: {}", e)),
                },
                AppEvent::GdtLoginFinished(res) => {
                    self.gdt.is_busy = false;
                    match res {
                        Ok(login_res) => {
                            self.gdt.is_logged_in = true;
                            self.gdt.username = login_res.username.clone();
                            self.gdt.step = 2;
                            self.gdt.push_log(format!(
                                "Đăng nhập thành công MST {} (primed={}).",
                                login_res.username, login_res.session_primed
                            ));
                            let state = Arc::clone(&self.gdt_state);
                            let sink = self.sink.clone();
                            let u = login_res.username;
                            self.runtime.spawn(async move {
                                let p = crate::gdt::fetch_profile(&state, Some(&sink), &u).await;
                                sink.emit(AppEvent::GdtProfileLoaded(p));
                            });
                        }
                        Err(err) => {
                            self.gdt.push_log(format!("Đăng nhập thất bại: {}", err));
                            self.spawn_gdt_captcha(false);
                        }
                    }
                }
                AppEvent::GdtProfileLoaded(res) => {
                    if let Ok(prof) = res {
                        self.gdt.push_log(format!(
                            "Hồ sơ NNT: {}",
                            prof.ten.as_deref().unwrap_or("—")
                        ));
                        self.gdt.profile = Some(prof);
                    }
                }
                AppEvent::GdtSyncProgress(ev) => {
                    self.gdt.progress_text = ev.message.clone();
                    self.gdt.push_log(ev.message);
                }
                AppEvent::GdtQueryFinished(res) => {
                    self.gdt.is_busy = false;
                    match res {
                        Ok(q) => {
                            let count = q.total_unique_invoices;
                            self.gdt.queried_invoices = q.invoices;
                            self.gdt.progress_text =
                                format!("Quét xong: tìm thấy {} hóa đơn duy nhất.", count);
                            self.gdt.push_log(self.gdt.progress_text.clone());
                        }
                        Err(e) => {
                            self.gdt.push_log(format!("Lỗi quét danh sách: {}", e));
                        }
                    }
                }
                AppEvent::GdtDownloadProgress(ev) => {
                    self.gdt.progress_text = format!(
                        "Đang tải XML: {}/{} ({})",
                        ev.completed, ev.total, ev.invoice_key
                    );
                }
                AppEvent::GdtDownloadBatchFinished {
                    result,
                    auto_ingest,
                } => {
                    self.gdt.is_busy = false;
                    match result {
                        Ok(sum) => {
                            let msg = format!(
                                "Tải xong: {} mới, {} bỏ qua, {} không có hồ sơ gốc, {} lỗi.",
                                sum.downloaded, sum.skipped, sum.no_record, sum.failed
                            );
                            self.gdt.progress_text = msg.clone();
                            self.gdt.push_log(msg);
                            if auto_ingest {
                                let xml_paths: Vec<String> = sum
                                    .results
                                    .into_iter()
                                    .filter_map(|r| r.xml_path)
                                    .map(|p| {
                                        let pb = PathBuf::from(&p);
                                        if pb.is_absolute() {
                                            p
                                        } else {
                                            self.gdt_state
                                                .app_root
                                                .join(pb)
                                                .to_string_lossy()
                                                .to_string()
                                        }
                                    })
                                    .collect();
                                if !xml_paths.is_empty() {
                                    self.gdt.push_log(format!(
                                        "Auto-Ingest: đang nạp {} tệp XML vào Bảng kê...",
                                        xml_paths.len()
                                    ));
                                    self.start_parse_paths(xml_paths, true, true);
                                }
                            }
                        }
                        Err(e) => {
                            self.gdt.push_log(format!("Lỗi tải hàng loạt: {}", e));
                        }
                    }
                }
                AppEvent::GdtSessionExpired(ev) => {
                    self.gdt.is_logged_in = false;
                    self.gdt.step = 1;
                    self.gdt
                        .push_log(format!("Phiên MST {} hết hạn: {}", ev.username, ev.reason));
                }
                AppEvent::GdtServerBlocked(ev) => {
                    self.gdt.push_log(format!("CẢNH BÁO WAF: {}", ev.message));
                }
                AppEvent::ExcelExportFinished(res) => match res {
                    Ok(path) => {
                        self.status_message = format!("Đã xuất Excel thành công: {}", path);
                    }
                    Err(e) => {
                        self.status_message = format!("Lỗi xuất Excel: {}", e);
                    }
                },
                AppEvent::LogMessage(msg) => {
                    self.status_message = msg;
                }
            }
        }
    }

    fn render_detail_modal(&mut self, ctx: &egui::Context) {
        let Some(key) = self.detail_invoice_key.clone() else {
            return;
        };
        let Some(inv) = self.invoices.iter().find(|i| i.unique_key == key).cloned() else {
            self.detail_invoice_key = None;
            return;
        };

        let mut open = true;
        egui::Window::new(format!("Chi tiết hóa đơn {} — {}", inv.series, inv.number))
            .open(&mut open)
            .default_size([720.0, 520.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&inv.invoice_type_name);
                    ui.separator();
                    ui.monospace(format!("Ngày lập: {}", inv.date));
                    ui.separator();
                    ui.monospace(format!("MCCQT: {}", inv.mccqt));
                });
                ui.separator();

                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.strong("BÊN BÁN");
                        ui.label(&inv.seller_name);
                        ui.monospace(format!("MST: {}", inv.seller_tax));
                        ui.small(&inv.seller_address);
                    });
                    cols[1].group(|ui| {
                        ui.strong("BÊN MUA");
                        ui.label(&inv.buyer_name);
                        ui.monospace(format!("MST: {}", inv.buyer_tax));
                        ui.small(&inv.buyer_address);
                    });
                });

                ui.add_space(6.0);
                ui.strong(format!("Danh sách hàng hóa / dịch vụ ({} dòng):", inv.items.len()));
                egui::ScrollArea::vertical()
                    .id_salt("detail_items_scroll")
                    .max_height(240.0)
                    .show(ui, |ui| {
                        egui::Grid::new("detail_items_grid")
                            .striped(true)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                for h in ["STT", "Tên hàng", "ĐVT", "SL", "Đơn giá", "Thành tiền", "Thuế"] {
                                    ui.strong(h);
                                }
                                ui.end_row();
                                for it in &inv.items {
                                    ui.monospace(&it.stt);
                                    ui.label(&it.name);
                                    ui.label(&it.unit);
                                    ui.monospace(format_qty(it.qty));
                                    ui.monospace(format_vnd(it.price));
                                    ui.monospace(format_vnd(it.amount));
                                    ui.monospace(&it.tax_rate);
                                    ui.end_row();
                                }
                            });
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(format!("Trước thuế: {} đ", format_vnd(inv.total_before_tax)));
                    ui.separator();
                    ui.label(format!("Thuế GTGT: {} đ", format_vnd(inv.tax_amount)));
                    ui.separator();
                    ui.strong(format!("Tổng cộng: {} đ", format_vnd(inv.total_amount)));
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if !inv.lookup_url.is_empty() && ui.button("Mở link tra cứu").clicked() {
                        let _ = linux_os::open_url_in_browser(&inv.lookup_url);
                    }
                    if ui.button("Mở thư mục chứa XML").clicked() {
                        let _ = linux_os::open_in_file_manager(&inv.full_path);
                    }
                    if !inv.lookup_code.is_empty() {
                        ui.monospace(format!("Mã tra cứu: {}", inv.lookup_code));
                    }
                });
            });

        if !open {
            self.detail_invoice_key = None;
        }
    }
}

impl eframe::App for XmlInvoiceApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);

        // Handle drag-and-drop XML files / folders directly onto the Linux window
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
                .collect()
        });
        if !dropped.is_empty() {
            let append = !self.invoices.is_empty();
            self.start_parse_paths(dropped, append, append);
        }

        // Top toolbar
        egui::TopBottomPanel::top("top_toolbar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading(RichText::new("XMLInvoiceParser").strong());
                ui.separator();

                if ui.button("Mở File XML").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("XML Hóa Đơn", &["xml", "XML"])
                        .pick_files()
                    {
                        let paths = files
                            .into_iter()
                            .map(|p| p.to_string_lossy().to_string())
                            .collect();
                        self.start_parse_paths(paths, false, false);
                    }
                }
                if ui.button("Mở Thư Mục XML").clicked() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.start_parse_paths(
                            vec![folder.to_string_lossy().to_string()],
                            false,
                            false,
                        );
                    }
                }
                if !self.loaded_root_folders.is_empty() && ui.button("Quét bổ sung").clicked() {
                    let roots = self.loaded_root_folders.clone();
                    self.start_parse_paths(roots, true, true);
                }
                if ui
                    .button(
                        RichText::new("Đồng Bộ Cổng Thuế GDT")
                            .strong()
                            .color(Color32::from_rgb(15, 118, 110)),
                    )
                    .clicked()
                {
                    self.gdt.open = true;
                    if self.gdt.captcha_texture.is_none() && !self.gdt.is_logged_in {
                        self.spawn_gdt_captcha(false);
                    }
                }
                if ui.button("Xuất Excel (.xlsx)").clicked() {
                    self.trigger_xlsx_export();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.invoices.is_empty() && ui.button("Làm mới bảng").clicked() {
                        self.invoices.clear();
                        self.duplicates.clear();
                        self.errors.clear();
                        self.selected_keys.clear();
                        self.status_message = "Đã làm mới dữ liệu bảng kê.".to_string();
                    }
                });
            });

            ui.add_space(4.0);
            ui.separator();

            // 4 Primary Tabs
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.active_tab,
                    ActiveTab::Summary,
                    format!("1. Bảng kê tổng hợp ({})", self.invoices.len()),
                );
                let total_items: usize = self.invoices.iter().map(|i| i.items.len()).sum();
                ui.selectable_value(
                    &mut self.active_tab,
                    ActiveTab::Items,
                    format!("2. Chi tiết mặt hàng ({})", total_items),
                );
                ui.selectable_value(
                    &mut self.active_tab,
                    ActiveTab::Issues,
                    format!(
                        "3. File lỗi / Trùng lặp ({}/{})",
                        self.errors.len(),
                        self.duplicates.len()
                    ),
                );
                ui.selectable_value(
                    &mut self.active_tab,
                    ActiveTab::MappingExport,
                    "4. Cấu hình cột & Bảng tính Excel",
                );
            });
            ui.add_space(2.0);
        });

        // Bottom status bar
        egui::TopBottomPanel::bottom("bottom_status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.is_importing || self.gdt.is_busy {
                    ui.spinner();
                }
                ui.label(&self.status_message);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(format!("Portable Log: {}", self.portable_log_path));
                });
            });
        });

        // Main central workspace
        egui::CentralPanel::default().show(ctx, |ui| match self.active_tab {
            ActiveTab::Summary => summary_tab::render_summary_tab(self, ui),
            ActiveTab::Items => items_tab::render_items_tab(self, ui),
            ActiveTab::Issues => issues_tab::render_issues_tab(self, ui),
            ActiveTab::MappingExport => mapping_export_tab::render_mapping_export_tab(self, ui),
        });

        self.render_detail_modal(ctx);
        render_gdt_modal(self, ctx);

        if self.is_importing || self.gdt.is_busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }
}
