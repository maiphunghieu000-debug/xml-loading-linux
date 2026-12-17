use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use futures_util::stream::{self, StreamExt};
use tauri::{AppHandle, Manager};
use zip::ZipArchive;

use super::auth::{
    cancellable_sleep, ensure_session_primed, random_f64_range, GdtClientState,
    EVENT_DOWNLOAD_PROGRESS, EVENT_SERVER_BLOCKED,
};
use super::models::{
    detect_is_sco, value_to_string, DownloadBatchRequest, DownloadBatchSummary,
    DownloadInvoiceResult, DownloadProgressEvent, DownloadSingleRequest, GdtError,
    GdtErrorOrStatusResponse, HtmlStatus, NormalizedInvoice, ServerBlockedEvent, StorageLayout,
    XmlStatus,
};

pub const CHUNK_SIZE_BYTES: usize = 10240;

/// Lọc ký tự không hợp lệ trong tên tệp Windows/macOS/Linux
pub fn sanitize_filename(input: &str) -> String {
    input
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// Dựng tên cơ sở của tệp hóa đơn (khớp 100% `TaxSyncService._process_extracted_zip`):
/// `{YYYY-MM-DD}_{nbmst}_{nmmst}_{khmshdon}{khhdon}_{shdon}`
pub fn build_invoice_base_filename(inv: &NormalizedInvoice) -> String {
    let date_part = if inv.sharding_date.trim().is_empty() {
        "UnknownDate"
    } else {
        inv.sharding_date.trim()
    };
    let nbmst = sanitize_filename(
        inv.dto
            .nbmst
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("NoMST"),
    );
    let nmmst = sanitize_filename(
        inv.dto
            .nmmst
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("NoMST"),
    );
    let khmshdon = sanitize_filename(&value_to_string(&inv.dto.khmshdon));
    let khhdon = sanitize_filename(inv.dto.khhdon.as_deref().unwrap_or(""));
    let shdon = sanitize_filename(&value_to_string(&inv.dto.shdon));

    format!(
        "{}_{}_{}_{}{}_{}",
        date_part, nbmst, nmmst, khmshdon, khhdon, shdon
    )
}

/// Xác định thư mục gốc và thư mục đích chứa tệp giải nén theo `StorageLayout`
pub fn resolve_target_dirs(
    app_root: &Path,
    output_dir: Option<&str>,
    username: &str,
    inv: &NormalizedInvoice,
    layout: StorageLayout,
) -> (PathBuf, PathBuf) {
    let base_root = match output_dir.map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => PathBuf::from(custom),
        None => app_root.join("runtime").join("downloads"),
    };

    let user_dir = base_root.join(sanitize_filename(username));
    let date_str = if inv.sharding_date.trim().is_empty() {
        "UnknownDate"
    } else {
        inv.sharding_date.trim()
    };

    let target_dir = match layout {
        StorageLayout::OriginalDateSharding => user_dir.join(date_str),
        StorageLayout::HierarchicalByMonthAndDirection => {
            let parts: Vec<&str> = date_str.split('-').collect();
            if parts.len() == 3 {
                user_dir
                    .join(parts[0]) // YYYY
                    .join(parts[1]) // MM
                    .join(inv.direction.as_folder_name()) // purchase | sold
            } else {
                user_dir
                    .join("UnknownDate")
                    .join(inv.direction.as_folder_name())
            }
        }
    };

    (user_dir, target_dir)
}

/// Xác thực cú pháp XML bằng `quick-xml` để đảm bảo tệp không bị cắt cụt hoặc hỏng
fn validate_xml_file(path: &Path) -> Result<(), GdtError> {
    let xml_content = fs::read_to_string(path)?;
    if xml_content.trim().is_empty() {
        return Err(GdtError::InvalidXml("Tệp XML rỗng".to_string()));
    }
    let mut reader = quick_xml::Reader::from_str(&xml_content);
    let mut buf = Vec::new();
    let mut has_start_tag = false;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(_)) | Ok(quick_xml::events::Event::Empty(_)) => {
                has_start_tag = true;
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => return Err(GdtError::InvalidXml(format!("Invalid XML syntax: {}", e))),
            _ => {}
        }
        buf.clear();
    }
    if !has_start_tag {
        return Err(GdtError::InvalidXml(
            "Invalid XML syntax: Không tìm thấy thẻ XML gốc".to_string(),
        ));
    }
    Ok(())
}

/// Kiểm tra MD5 header (hỗ trợ cả hex 32 ký tự lẫn Base64 chuẩn RFC 1864 của Content-MD5)
fn verify_md5_header(expected: &str, digest_bytes: &[u8]) -> bool {
    let expected_trimmed = expected.trim();
    let hex_str: String = digest_bytes.iter().map(|b| format!("{:02x}", b)).collect();
    if expected_trimmed.eq_ignore_ascii_case(&hex_str) {
        return true;
    }
    let b64_str = BASE64.encode(digest_bytes);
    expected_trimmed == b64_str
}

/// Sao chép 3 tệp Viewer Assets offline (`details.js`, `sign-check.jpg`, `viewinvoice-bg.jpg`)
/// và gắn thuộc tính ẩn (`FILE_ATTRIBUTE_HIDDEN = 2`) trên Windows (khớp `_ensure_viewer_assets`)
fn ensure_viewer_assets(target_dir: &Path, assets_dir: Option<&Path>) {
    let Some(src_root) = assets_dir else {
        return;
    };
    if !src_root.exists() {
        return;
    }

    for filename in ["details.js", "sign-check.jpg", "viewinvoice-bg.jpg"] {
        let src = src_root.join(filename);
        let dst = target_dir.join(filename);
        if !src.exists() {
            continue;
        }
        let should_copy = match (fs::metadata(&src), fs::metadata(&dst)) {
            (Ok(sm), Ok(dm)) => sm.modified().ok() > dm.modified().ok(),
            (Ok(_), Err(_)) => true,
            _ => false,
        };
        if should_copy && fs::copy(&src, &dst).is_ok() {
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::ffi::OsStrExt;
                extern "system" {
                    fn SetFileAttributesW(lpFileName: *const u16, dwFileAttributes: u32) -> i32;
                }
                const FILE_ATTRIBUTE_HIDDEN: u32 = 2;
                let wide: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();
                unsafe {
                    SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_HIDDEN);
                }
            }
        }
    }
}

/// Giải nén tệp ZIP tải từ Cổng Thuế, chỉ giữ `.xml`, `.html`, `.pdf`, xác thực XML và chuẩn hóa tên tệp
fn process_extracted_zip(
    zip_path: &Path,
    target_dir: &Path,
    app_root: &Path,
    assets_dir: Option<&Path>,
    inv: &NormalizedInvoice,
) -> Result<(Option<String>, Option<String>, Option<String>), GdtError> {
    fs::create_dir_all(target_dir)?;
    let base_name = build_invoice_base_filename(inv);

    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut extracted_paths: Vec<PathBuf> = Vec::new();
    let mut final_xml: Option<PathBuf> = None;
    let mut final_html: Option<PathBuf> = None;
    let mut final_pdf: Option<PathBuf> = None;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let ext = Path::new(entry.name())
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_lowercase()))
            .unwrap_or_default();

        if ext != ".xml" && ext != ".html" && ext != ".pdf" {
            continue;
        }

        let out_path = target_dir.join(format!("{}{}", base_name, ext));
        let mut out_file = File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out_file)?;
        extracted_paths.push(out_path.clone());

        match ext.as_str() {
            ".xml" => final_xml = Some(out_path),
            ".html" => final_html = Some(out_path),
            ".pdf" => final_pdf = Some(out_path),
            _ => {}
        }
    }

    if let Some(ref xml_path) = final_xml {
        if let Err(e) = validate_xml_file(xml_path) {
            for p in extracted_paths {
                let _ = fs::remove_file(p);
            }
            return Err(e);
        }
    } else if final_html.is_none() && final_pdf.is_none() {
        return Err(GdtError::Api(
            "Lỗi xử lý file ZIP: Không tìm thấy tệp .xml/.html/.pdf bên trong".to_string(),
        ));
    }

    ensure_viewer_assets(target_dir, assets_dir);

    let normalize_path = |p: PathBuf| -> String {
        p.strip_prefix(app_root)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/")
    };

    Ok((
        final_xml.map(normalize_path),
        final_html.map(normalize_path),
        final_pdf.map(normalize_path),
    ))
}

/// Tải 1 tệp hóa đơn gốc (ZIP -> XML/HTML/PDF) với giới hạn đồng thời, streaming 10KB, MD5/Size check và Retry
pub async fn download_single_invoice(
    state: &GdtClientState,
    app: Option<&AppHandle>,
    req: &DownloadSingleRequest,
) -> Result<DownloadInvoiceResult, GdtError> {
    if state.is_cancelled() {
        return Err(GdtError::Cancelled);
    }

    let (user_dir, target_dir) = resolve_target_dirs(
        &state.app_root,
        req.output_dir.as_deref(),
        &req.username,
        &req.invoice,
        req.storage_layout,
    );
    let base_name = build_invoice_base_filename(&req.invoice);
    let expected_xml = target_dir.join(format!("{}.xml", base_name));
    let expected_html = target_dir.join(format!("{}.html", base_name));
    let expected_pdf = target_dir.join(format!("{}.pdf", base_name));

    // Khử trùng lặp (Deduplication): Bỏ qua nếu file XML đã tồn tại hợp lệ trên ổ đĩa
    if req.skip_existing && expected_xml.exists() && validate_xml_file(&expected_xml).is_ok() {
        let to_rel = |p: &Path| -> Option<String> {
            if p.exists() {
                Some(
                    p.strip_prefix(&state.app_root)
                        .unwrap_or(p)
                        .to_string_lossy()
                        .replace('\\', "/"),
                )
            } else {
                None
            }
        };
        let html_p = to_rel(&expected_html);
        return Ok(DownloadInvoiceResult {
            invoice_key: req.invoice.invoice_key.clone(),
            xml_status: XmlStatus::Exist,
            html_status: if html_p.is_some() {
                HtmlStatus::Exist
            } else {
                HtmlStatus::NotDownloaded
            },
            skipped_existing: true,
            xml_path: to_rel(&expected_xml),
            html_path: html_p,
            pdf_path: to_rel(&expected_pdf),
            error_message: None,
        });
    }

    let _permit = state
        .dlq_semaphore
        .acquire()
        .await
        .map_err(|e| GdtError::Api(format!("Semaphore closed: {}", e)))?;

    let token = state.get_token(&req.username).await?;
    // Làm ấm phiên bằng check-session (nếu lỗi vẫn tiếp tục thử tải như app gốc)
    let _ = ensure_session_primed(state, &req.username, &token).await;

    let ep = state.endpoints.read().await.clone();
    let rl = state.rate_limits.read().await.clone();

    let is_sco = detect_is_sco(
        req.invoice.is_sco,
        req.invoice.dto.khhdon.as_deref(),
        req.invoice.khmshdon_int,
        req.invoice.invoice_detail,
    );

    let candidate_bases = if is_sco {
        vec![ep.export_xml_sco, ep.export_xml_standard]
    } else {
        vec![ep.export_xml_standard, ep.export_xml_sco]
    };

    let nbmst = req.invoice.dto.nbmst.as_deref().unwrap_or("").trim();
    let khhdon = req.invoice.dto.khhdon.as_deref().unwrap_or("").trim();
    let shdon = value_to_string(&req.invoice.dto.shdon);
    let khmshdon = value_to_string(&req.invoice.dto.khmshdon);

    if nbmst.is_empty() || khhdon.is_empty() || shdon.is_empty() || khmshdon.is_empty() {
        return Err(GdtError::InvalidParam(format!(
            "Thiếu bộ 4 tham số định danh hóa đơn (nbmst={}, khhdon={}, shdon={}, khmshdon={})",
            nbmst, khhdon, shdon, khmshdon
        )));
    }

    let query_suffix = format!(
        "nbmst={}&khhdon={}&shdon={}&khmshdon={}",
        urlencoding::encode(nbmst),
        urlencoding::encode(khhdon),
        urlencoding::encode(&shdon),
        urlencoding::encode(&khmshdon)
    );

    fs::create_dir_all(&user_dir)?;
    let zip_path = user_dir.join(format!(
        "temp_{}.zip",
        sanitize_filename(&req.invoice.invoice_key)
    ));

    let mut last_error: Option<GdtError> = None;

    'endpoint_loop: for mut base in candidate_bases {
        if !base.ends_with('?') {
            base.push('?');
        }
        let url = format!("{}{}", base, query_suffix);

        for attempt in 0..rl.download_max_attempts {
            if state.is_cancelled() {
                let _ = fs::remove_file(&zip_path);
                return Err(GdtError::Cancelled);
            }

            // Điều tiết tốc độ tải XML (2.0 - 4.0s) + Long Pause mỗi 20 request
            let req_idx = state.request_counter.fetch_add(1, Ordering::SeqCst);
            if req_idx > 0 && req_idx % rl.long_pause_interval == 0 {
                let pause = random_f64_range(rl.long_pause_min_secs, rl.long_pause_max_secs);
                cancellable_sleep(state, pause).await?;
            } else {
                let delay = random_f64_range(rl.xml_delay_min_secs, rl.xml_delay_max_secs);
                cancellable_sleep(state, delay).await?;
            }

            let headers =
                GdtClientState::build_auth_headers(&token, Some("vctt/hdon/export-xml"), None)?;

            let resp = match state
                .client
                .get(&url)
                .headers(headers)
                .timeout(Duration::from_secs(30))
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    last_error = Some(GdtError::Http(e));
                    if attempt + 1 < rl.download_max_attempts {
                        let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                        cancellable_sleep(state, backoff).await?;
                    }
                    continue;
                }
            };

            let status = resp.status().as_u16();
            let ctype = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_lowercase();

            if status == 401 {
                let _ = fs::remove_file(&zip_path);
                state
                    .invalidate_session(app, &req.username, "HTTP 401 khi tải export-xml")
                    .await;
                return Err(GdtError::Unauthorized(
                    "Phiên đăng nhập đã hết hạn khi tải XML".to_string(),
                ));
            }

            if status == 403 {
                let mut blocks = state.consecutive_blocks.lock().await;
                *blocks += 1;
                let count = *blocks;
                drop(blocks);
                if count >= 3 {
                    if let Some(handle) = app {
                        let _ = handle.emit_all(
                            EVENT_SERVER_BLOCKED,
                            ServerBlockedEvent {
                                username: req.username.clone(),
                                consecutive_blocks: count,
                                message: format!(
                                    "Phát hiện HTTP 403 liên tiếp {} lần từ Cổng Thuế",
                                    count
                                ),
                            },
                        );
                    }
                }
            } else if status == 200 {
                *state.consecutive_blocks.lock().await = 0;
            }

            // Kiểm tra trường hợp Cổng Thuế trả JSON "Không tồn tại hồ sơ gốc" (status 200 / 400 / 500)
            if (status == 200 || status == 400 || status == 500)
                && ctype.contains("application/json")
            {
                let text = resp.text().await.unwrap_or_default();
                if let Ok(err_json) = serde_json::from_str::<GdtErrorOrStatusResponse>(&text) {
                    if err_json
                        .message
                        .as_deref()
                        .unwrap_or("")
                        .contains("Không tồn tại hồ sơ gốc")
                    {
                        let _ = fs::remove_file(&zip_path);
                        return Ok(DownloadInvoiceResult {
                            invoice_key: req.invoice.invoice_key.clone(),
                            xml_status: XmlStatus::NoRecord,
                            html_status: HtmlStatus::NotDownloaded,
                            skipped_existing: false,
                            xml_path: None,
                            html_path: None,
                            pdf_path: None,
                            error_message: Some("Không tồn tại hồ sơ gốc trên Cổng Thuế".to_string()),
                        });
                    }
                }
                if matches!(status, 403 | 429 | 500 | 502 | 503 | 504)
                    && attempt + 1 < rl.download_max_attempts
                {
                    let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                    cancellable_sleep(state, backoff).await?;
                    continue;
                }
                last_error = Some(GdtError::Api(format!("HTTP {} từ GDT: {}", status, text)));
                continue;
            }

            // Nếu endpoint SCO trả 404 (hoặc ngược lại) -> fallback sang endpoint kia
            if status == 404 {
                last_error = Some(GdtError::Api(format!("HTTP 404 tại {}", base)));
                continue 'endpoint_loop;
            }

            if !resp.status().is_success() {
                last_error = Some(GdtError::RateLimited(status));
                if matches!(status, 403 | 429 | 500 | 502 | 503 | 504)
                    && attempt + 1 < rl.download_max_attempts
                {
                    let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                    cancellable_sleep(state, backoff).await?;
                    continue;
                }
                continue;
            }

            let expected_size = resp
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let expected_md5 = resp
                .headers()
                .get("content-md5")
                .or_else(|| resp.headers().get("x-checksum-md5"))
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());

            let mut stream = resp.bytes_stream();
            let mut buffer = Vec::with_capacity(CHUNK_SIZE_BYTES);
            let mut file = File::create(&zip_path)?;
            let mut md5_hasher = md5::Context::new();
            let mut actual_size = 0usize;
            let mut first_magic_checked = false;
            let mut stream_err: Option<GdtError> = None;

            while let Some(chunk_res) = stream.next().await {
                if state.is_cancelled() {
                    stream_err = Some(GdtError::Cancelled);
                    break;
                }
                let chunk = match chunk_res {
                    Ok(c) => c,
                    Err(e) => {
                        stream_err = Some(GdtError::Http(e));
                        break;
                    }
                };
                buffer.extend_from_slice(&chunk);

                if !first_magic_checked && buffer.len() >= 4 {
                    first_magic_checked = true;
                    if &buffer[..4] != b"PK\x03\x04" {
                        let preview =
                            String::from_utf8_lossy(&buffer[..buffer.len().min(500)]).to_string();
                        stream_err = Some(if preview.contains("bận") || preview.contains("truy cập") {
                            GdtError::Api(
                                "Hệ thống GDT đang bận hoặc từ chối yêu cầu (Phát hiện truy cập nhanh)"
                                    .to_string(),
                            )
                        } else {
                            GdtError::Api(format!(
                                "Dữ liệu trả về không hợp lệ (Không phải định dạng ZIP): {}",
                                preview.chars().take(200).collect::<String>()
                            ))
                        });
                        break;
                    }
                }

                if buffer.len() >= CHUNK_SIZE_BYTES {
                    file.write_all(&buffer)?;
                    md5_hasher.consume(&buffer);
                    actual_size += buffer.len();
                    buffer.clear();
                }
            }

            if stream_err.is_none() && !buffer.is_empty() {
                if !first_magic_checked && (buffer.len() < 4 || &buffer[..4] != b"PK\x03\x04") {
                    stream_err = Some(GdtError::Api(
                        "Server trả về body rỗng hoặc không phải định dạng ZIP".to_string(),
                    ));
                } else {
                    file.write_all(&buffer)?;
                    md5_hasher.consume(&buffer);
                    actual_size += buffer.len();
                }
            }
            drop(file);

            if let Some(err) = stream_err {
                let _ = fs::remove_file(&zip_path);
                if matches!(err, GdtError::Cancelled) {
                    return Err(err);
                }
                last_error = Some(err);
                if attempt + 1 < rl.download_max_attempts {
                    let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                    cancellable_sleep(state, backoff).await?;
                }
                continue;
            }

            if actual_size == 0 {
                let _ = fs::remove_file(&zip_path);
                last_error = Some(GdtError::Api("Server trả về body rỗng".to_string()));
                if attempt + 1 < rl.download_max_attempts {
                    let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                    cancellable_sleep(state, backoff).await?;
                }
                continue;
            }

            // Kiểm tra toàn vẹn kích thước Content-Length
            if expected_size > 0 && actual_size != expected_size {
                let _ = fs::remove_file(&zip_path);
                last_error = Some(GdtError::IntegrityError(format!(
                    "File size mismatch (Expected {}, Got {})",
                    expected_size, actual_size
                )));
                if attempt + 1 < rl.download_max_attempts {
                    let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                    cancellable_sleep(state, backoff).await?;
                }
                continue;
            }

            // Kiểm tra toàn vẹn Checksum MD5 (nếu server trả Content-MD5 / X-Checksum-MD5)
            if let Some(ref exp_md5) = expected_md5 {
                let digest = md5_hasher.compute();
                if !verify_md5_header(exp_md5, &digest.0) {
                    let _ = fs::remove_file(&zip_path);
                    last_error = Some(GdtError::IntegrityError("Checksum MD5 mismatch".to_string()));
                    if attempt + 1 < rl.download_max_attempts {
                        let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                        cancellable_sleep(state, backoff).await?;
                    }
                    continue;
                }
            }

            // Giải nén & kiểm tra cú pháp XML
            match process_extracted_zip(
                &zip_path,
                &target_dir,
                &state.app_root,
                state.assets_dir.as_deref(),
                &req.invoice,
            ) {
                Ok((xml_path, html_path, pdf_path)) => {
                    let _ = fs::remove_file(&zip_path);
                    return Ok(DownloadInvoiceResult {
                        invoice_key: req.invoice.invoice_key.clone(),
                        xml_status: if xml_path.is_some() {
                            XmlStatus::Exist
                        } else {
                            XmlStatus::DownloadError
                        },
                        html_status: if html_path.is_some() {
                            HtmlStatus::Exist
                        } else {
                            HtmlStatus::NotDownloaded
                        },
                        skipped_existing: false,
                        xml_path,
                        html_path,
                        pdf_path,
                        error_message: None,
                    });
                }
                Err(e) => {
                    let _ = fs::remove_file(&zip_path);
                    last_error = Some(e);
                    if attempt + 1 < rl.download_max_attempts {
                        let backoff = (2u64.pow(attempt as u32) * 2).min(30) as f64;
                        cancellable_sleep(state, backoff).await?;
                    }
                }
            }
        }
        // Chỉ fallback sang endpoint thứ 2 khi gặp 404; các lỗi khác dừng sau khi hết retry
        break;
    }

    let _ = fs::remove_file(&zip_path);
    Err(last_error.unwrap_or_else(|| {
        GdtError::Api("Tải hóa đơn thất bại sau khi hết số lần thử".to_string())
    }))
}

/// Tải hàng loạt hóa đơn gốc với giới hạn song song (mặc định concurrency = 2) và bắn sự kiện `gdt://download-progress`
pub async fn download_invoices_batch(
    state: &GdtClientState,
    app: Option<&AppHandle>,
    req: DownloadBatchRequest,
) -> Result<DownloadBatchSummary, GdtError> {
    state.reset_cancel();
    let _ = state.get_token(&req.username).await?;

    let default_conc = state.rate_limits.read().await.download_concurrency;
    let concurrency = req.max_concurrency.unwrap_or(default_conc).clamp(1, 4);
    let total = req.invoices.len();
    let completed_counter = Arc::new(std::sync::atomic::AtomicUsize::new(0));

    let results: Vec<DownloadInvoiceResult> = stream::iter(req.invoices.into_iter())
        .map(|inv| {
            let username = req.username.clone();
            let output_dir = req.output_dir.clone();
            let storage_layout = req.storage_layout;
            let skip_existing = req.skip_existing;
            let counter = Arc::clone(&completed_counter);
            async move {
                let inv_key = inv.invoice_key.clone();
                let single_req = DownloadSingleRequest {
                    username: username.clone(),
                    invoice: inv,
                    output_dir,
                    storage_layout,
                    skip_existing,
                };

                let res = match download_single_invoice(state, app, &single_req).await {
                    Ok(ok) => ok,
                    Err(err) => DownloadInvoiceResult {
                        invoice_key: inv_key.clone(),
                        xml_status: XmlStatus::DownloadError,
                        html_status: HtmlStatus::NotDownloaded,
                        skipped_existing: false,
                        xml_path: None,
                        html_path: None,
                        pdf_path: None,
                        error_message: Some(err.to_string()),
                    },
                };

                let done = counter.fetch_add(1, Ordering::SeqCst) + 1;
                if let Some(handle) = app {
                    let _ = handle.emit_all(
                        EVENT_DOWNLOAD_PROGRESS,
                        DownloadProgressEvent {
                            username,
                            completed: done,
                            total,
                            invoice_key: res.invoice_key.clone(),
                            xml_status: res.xml_status,
                            xml_path: res.xml_path.clone(),
                            error_message: res.error_message.clone(),
                        },
                    );
                }
                res
            }
        })
        .buffer_unordered(concurrency)
        .collect()
        .await;

    let mut downloaded = 0usize;
    let mut skipped = 0usize;
    let mut no_record = 0usize;
    let mut failed = 0usize;

    for r in &results {
        if r.skipped_existing {
            skipped += 1;
        } else {
            match r.xml_status {
                XmlStatus::Exist => downloaded += 1,
                XmlStatus::NoRecord => no_record += 1,
                _ => failed += 1,
            }
        }
    }

    Ok(DownloadBatchSummary {
        total,
        downloaded,
        skipped,
        no_record,
        failed,
        cancelled: state.is_cancelled(),
        results,
    })
}
