use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::time::Duration;

use chrono::{DateTime, Datelike, Duration as ChronoDuration, NaiveDate, NaiveDateTime};
use chrono_tz::Asia::Ho_Chi_Minh;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use super::auth::{cancellable_sleep, random_f64_range, GdtClientState, EVENT_SYNC_PROGRESS};
use super::models::{
    build_default_sync_sources, build_invoice_key, detect_is_sco, form_type_label, tthai_label,
    ttxly_label, value_to_i32, ChunkHashRecord, DateChunk, GdtError, GdtErrorOrStatusResponse,
    GdtInvoiceDto, GdtInvoiceListResponse, InvoiceCategory, InvoiceDirection, InvoiceQueryFilter,
    NormalizedInvoice, QueryAllResult, SourceQueryStat, SyncProgressEvent, SyncSourceConfig,
};

/// Số ngày cuối tháng dương lịch (thay thế `calendar.monthrange` của Python)
fn last_day_of_month(year: i32, month: u32) -> u32 {
    let next_month_first = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next_month_first
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

/// Chia khoảng ngày (khớp 100% `SyncCoordinator._split_date_range`):
/// - `max_days == 31` (hóa đơn thường): tách chính xác theo từng tháng dương lịch.
/// - `max_days < 31` (ví dụ SCO `max_days == 10`): cửa sổ tối đa `max_days` ngày (bao gồm 2 đầu mút).
pub fn split_date_range(
    from_ddmmyyyy: &str,
    to_ddmmyyyy: &str,
    max_days: i64,
) -> Result<Vec<DateChunk>, GdtError> {
    let start = NaiveDate::parse_from_str(from_ddmmyyyy.trim(), "%d/%m/%Y").map_err(|e| {
        GdtError::InvalidParam(format!(
            "Ngày bắt đầu '{}' phải đúng định dạng DD/MM/YYYY: {}",
            from_ddmmyyyy, e
        ))
    })?;
    let end = NaiveDate::parse_from_str(to_ddmmyyyy.trim(), "%d/%m/%Y").map_err(|e| {
        GdtError::InvalidParam(format!(
            "Ngày kết thúc '{}' phải đúng định dạng DD/MM/YYYY: {}",
            to_ddmmyyyy, e
        ))
    })?;
    if start > end {
        return Err(GdtError::InvalidParam(
            "Ngày bắt đầu không được lớn hơn ngày kết thúc".to_string(),
        ));
    }

    let mut chunks = Vec::new();
    let mut curr = start;

    while curr <= end {
        let chunk_end = if max_days >= 31 {
            let last_day = last_day_of_month(curr.year(), curr.month());
            let month_end = NaiveDate::from_ymd_opt(curr.year(), curr.month(), last_day)
                .unwrap_or(end);
            if month_end < end {
                month_end
            } else {
                end
            }
        } else {
            let step = (max_days - 1).max(0);
            let candidate = curr + ChronoDuration::days(step);
            if candidate < end {
                candidate
            } else {
                end
            }
        };

        let days = (chunk_end - curr).num_days() + 1;
        chunks.push(DateChunk {
            from_date: curr.format("%d/%m/%Y").to_string(),
            to_date: chunk_end.format("%d/%m/%Y").to_string(),
            days,
        });
        curr = chunk_end + ChronoDuration::days(1);
    }

    Ok(chunks)
}

/// Băm nhỏ lát ngày khi Trang 1 báo `total_gdt > 100` và `curr_days > 1` (Adaptive Splitting):
/// Công thức trích từ nhị phân: `days_per_chunk = max(1, floor(curr_days / ceil(total_gdt / 100)))`
pub fn adaptive_split_chunk(chunk: &DateChunk, total_gdt: i64) -> Result<Vec<DateChunk>, GdtError> {
    if chunk.days <= 1 || total_gdt <= 100 {
        return Ok(vec![chunk.clone()]);
    }
    let parts = ((total_gdt as f64) / 100.0).ceil().max(2.0);
    let days_per_chunk = ((chunk.days as f64) / parts).floor().max(1.0) as i64;
    let effective_days = if days_per_chunk >= chunk.days {
        (chunk.days / 2).max(1)
    } else {
        days_per_chunk
    };
    split_date_range(&chunk.from_date, &chunk.to_date, effective_days)
}

/// Quy đổi chuỗi ngày giờ ISO UTC của Cổng Thuế (`2026-04-02T08:00:00.000Z`) sang giờ Việt Nam (UTC+7)
/// Trả về `(DD/MM/YYYY, YYYY-MM-DD)`
pub fn parse_tax_date_vn(inv: &GdtInvoiceDto) -> (String, String) {
    let candidates = [
        inv.tdlap.as_deref(),
        inv.ntao.as_deref(),
        inv.nky.as_deref(),
        inv.ncma.as_deref(),
    ];

    for raw_opt in candidates {
        let Some(raw) = raw_opt.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let normalized_iso = raw.replace('Z', "+00:00");
        if let Ok(dt) = DateTime::parse_from_rfc3339(&normalized_iso) {
            let vn = dt.with_timezone(&Ho_Chi_Minh);
            return (
                vn.format("%d/%m/%Y").to_string(),
                vn.format("%Y-%m-%d").to_string(),
            );
        }
        for fmt in [
            "%Y-%m-%dT%H:%M:%S%.f",
            "%Y-%m-%dT%H:%M:%S",
            "%Y-%m-%d %H:%M:%S",
        ] {
            if let Ok(ndt) = NaiveDateTime::parse_from_str(raw, fmt) {
                return (
                    ndt.format("%d/%m/%Y").to_string(),
                    ndt.format("%Y-%m-%d").to_string(),
                );
            }
        }
        for fmt in ["%d/%m/%Y %H:%M:%S", "%d/%m/%Y"] {
            if let Ok(nd) = NaiveDate::parse_from_str(raw, fmt)
                .or_else(|_| NaiveDateTime::parse_from_str(raw, fmt).map(|d| d.date()))
            {
                return (
                    nd.format("%d/%m/%Y").to_string(),
                    nd.format("%Y-%m-%d").to_string(),
                );
            }
        }
    }

    ("".to_string(), "UnknownDate".to_string())
}

/// Dựng chuỗi RSQL `search=...` đúng chuẩn Cổng Tổng cục Thuế:
/// `tdlap=ge=DD/MM/YYYYT00:00:00;tdlap=le=DD/MM/YYYYT23:59:59[;ttxly==X][;khmshdon==Y][;tthai==Z]`
pub fn build_rsql_search(
    chunk: &DateChunk,
    source: &SyncSourceConfig,
    khmshdon_filter: &[i32],
    tthai_filter: &[i32],
) -> String {
    let mut rsql = format!(
        "tdlap=ge={}T00:00:00;tdlap=le={}T23:59:59",
        chunk.from_date, chunk.to_date
    );

    // Nguồn Mua vào bắt buộc truyền ;ttxly==5 | ;ttxly==6 | ;ttxly==8
    if source.direction != InvoiceDirection::Sold && !source.rsql_param.is_empty() {
        rsql.push(';');
        rsql.push_str(&source.rsql_param);
    }

    // Nếu người dùng chỉ chọn đúng 1 mẫu số (ví dụ chỉ GTGT = 1 hoặc chỉ Bán hàng = 2),
    // đẩy trực tiếp xuống RSQL server-side; nếu nhiều hơn 1 giá trị, lọc hậu kỳ client-side để tránh giới hạn RSQL.
    if khmshdon_filter.len() == 1 {
        rsql.push_str(&format!(";khmshdon=={}", khmshdon_filter[0]));
    }
    if tthai_filter.len() == 1 {
        rsql.push_str(&format!(";tthai=={}", tthai_filter[0]));
    }

    rsql
}

/// Ánh xạ GdtInvoiceDto -> NormalizedInvoice
pub fn normalize_invoice(dto: GdtInvoiceDto, source: &SyncSourceConfig) -> NormalizedInvoice {
    let invoice_key = build_invoice_key(&dto);
    let khmshdon_int = value_to_i32(&dto.khmshdon);
    let is_sco = detect_is_sco(
        source.requires_captcha || source.api_url.to_lowercase().contains("sco"),
        dto.khhdon.as_deref(),
        khmshdon_int,
        source.invoice_detail,
    );
    let (invoice_date_vn, sharding_date) = parse_tax_date_vn(&dto);

    NormalizedInvoice {
        invoice_key,
        direction: source.direction,
        source_config_key: source.config_key.clone(),
        invoice_detail: source.invoice_detail,
        is_sco,
        khmshdon_int,
        form_type_label: form_type_label(khmshdon_int).to_string(),
        ttxly_label: ttxly_label(dto.ttxly).to_string(),
        tthai_label: tthai_label(dto.tthai).to_string(),
        invoice_date_vn,
        sharding_date,
        dto,
    }
}

/// Tính mã băm SHA-256 khử trùng lặp một tập hóa đơn (khớp 100% `SyncCoordinator._calculate_hash`)
pub fn calculate_chunk_sha256(invoices: &[NormalizedInvoice]) -> String {
    let records: Vec<ChunkHashRecord> = invoices
        .iter()
        .map(|inv| ChunkHashRecord {
            invoice_key: inv.invoice_key.clone(),
            ncnhat: inv.dto.ncnhat.clone().unwrap_or_default(),
            ttxly: inv.dto.ttxly.unwrap_or(5),
            tthai: inv.dto.tthai.unwrap_or(1),
            total_final: inv.dto.tgtttbso.unwrap_or(0.0),
        })
        .collect();

    // Sắp xếp khóa JSON chuẩn hóa (k, u, x, t, f đã định nghĩa thứ tự cố định trong struct;
    // đổi sang serde_json::Map BTreeMap để khớp tuyệt đối `json.dumps(..., sort_keys=True)` của Python)
    let canonical_items: Vec<serde_json::Value> = records
        .into_iter()
        .map(|r| {
            let mut map = serde_json::Map::new();
            map.insert("f".to_string(), serde_json::json!(r.total_final));
            map.insert("k".to_string(), serde_json::json!(r.invoice_key));
            map.insert("t".to_string(), serde_json::json!(r.tthai));
            map.insert("u".to_string(), serde_json::json!(r.ncnhat));
            map.insert("x".to_string(), serde_json::json!(r.ttxly));
            serde_json::Value::Object(map)
        })
        .collect();

    let serialized = serde_json::to_string(&canonical_items).unwrap_or_else(|_| "[]".to_string());
    let mut hasher = Sha256::new();
    hasher.update(serialized.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Kết quả nội bộ khi quét 1 lát ngày
enum ChunkFetchOutcome {
    Completed(Vec<NormalizedInvoice>),
    NeedsAdaptiveSplit { total_gdt: i64 },
}

/// Thực thi quét phân trang bằng con trỏ `state` cho một lát ngày đơn lẻ
async fn fetch_single_chunk(
    state: &GdtClientState,
    app: Option<&AppHandle>,
    username: &str,
    source: &SyncSourceConfig,
    chunk: &DateChunk,
    khmshdon_filter: &[i32],
    tthai_filter: &[i32],
    sco_captcha_key: Option<&str>,
    sco_captcha_value: Option<&str>,
) -> Result<ChunkFetchOutcome, GdtError> {
    let token = state.get_token(username).await?;
    let rl = state.rate_limits.read().await.clone();

    let is_sco = source.requires_captcha
        || source.api_url.to_lowercase().contains("sco")
        || matches!(source.invoice_detail, 14 | 15 | 16 | 22);

    let action_label = match (source.direction, is_sco) {
        (InvoiceDirection::Sold, true) => "Tìm kiếm (hóa đơn máy tính tiền bán ra)",
        (InvoiceDirection::Sold, false) => "Tìm kiếm (hóa đơn bán ra)",
        (InvoiceDirection::Purchase, true) => "Tìm kiếm (hóa đơn máy tính tiền mua vào)",
        (InvoiceDirection::Purchase, false) => "Tìm kiếm (hóa đơn mua vào)",
    };

    let rsql = build_rsql_search(chunk, source, khmshdon_filter, tthai_filter);
    let encoded_search = urlencoding::encode(&rsql);

    let mut current_state: Option<String> = None;
    let mut accumulated: Vec<NormalizedInvoice> = Vec::new();
    let mut first_page_total: i64 = 0;

    for page in 1..=rl.max_pages_per_chunk {
        if state.is_cancelled() {
            return Err(GdtError::Cancelled);
        }

        // Điều tiết tốc độ giữa các trang + Long Pause định kỳ mỗi 20 request
        let req_idx = state.request_counter.fetch_add(1, Ordering::SeqCst);
        if req_idx > 0 && req_idx % rl.long_pause_interval == 0 {
            let pause = random_f64_range(rl.long_pause_min_secs, rl.long_pause_max_secs);
            cancellable_sleep(state, pause).await?;
        } else if req_idx > 0 {
            let delay = random_f64_range(rl.sync_delay_min_secs, rl.sync_delay_max_secs);
            cancellable_sleep(state, delay).await?;
        }

        let mut url = if source.api_url.contains("search=") {
            format!("{}{}", source.api_url, encoded_search)
        } else if source.api_url.contains('?') {
            format!("{}&search={}", source.api_url, encoded_search)
        } else {
            format!("{}?search={}", source.api_url, encoded_search)
        };

        if let Some(ref st) = current_state {
            if !st.is_empty() {
                url.push_str("&state=");
                url.push_str(&urlencoding::encode(st));
            }
        }
        if is_sco {
            if let (Some(ck), Some(cv)) = (sco_captcha_key, sco_captcha_value) {
                if !ck.trim().is_empty() && !cv.trim().is_empty() {
                    url.push_str(&format!(
                        "&ckey={}&cvalue={}",
                        urlencoding::encode(ck.trim()),
                        urlencoding::encode(cv.trim())
                    ));
                }
            }
        }

        // Timeout trang 1 = 120s, trang > 1 = 60s (khớp fetch_invoices gốc)
        let timeout_secs = if page == 1 { 120 } else { 60 };
        let mut page_data: Option<GdtInvoiceListResponse> = None;

        for attempt in 0..rl.query_max_retries {
            if state.is_cancelled() {
                return Err(GdtError::Cancelled);
            }
            let headers = GdtClientState::build_auth_headers(&token, Some(action_label), None)?;

            let send_res = state
                .client
                .get(&url)
                .headers(headers)
                .timeout(Duration::from_secs(timeout_secs))
                .send()
                .await;

            match send_res {
                Ok(resp) => {
                    let code = resp.status().as_u16();
                    let ctype = resp
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_lowercase();

                    match code {
                        200 => {
                            if !ctype.contains("application/json") {
                                return Err(GdtError::WafBlocked);
                            }
                            let parsed: GdtInvoiceListResponse = resp.json().await?;
                            page_data = Some(parsed);
                            break;
                        }
                        401 => {
                            state
                                .invalidate_session(
                                    app,
                                    username,
                                    "HTTP 401 khi truy vấn danh sách hóa đơn",
                                )
                                .await;
                            return Err(GdtError::Unauthorized(
                                "Token đã hết hạn, vui lòng đăng nhập lại".to_string(),
                            ));
                        }
                        400 => {
                            let text = resp.text().await.unwrap_or_default();
                            if text.to_lowercase().contains("captcha") {
                                return Err(GdtError::CaptchaMismatch(text));
                            }
                            return Err(GdtError::Api(format!(
                                "HTTP 400 Bad Request tại {} trang {}: {}",
                                source.config_key, page, text
                            )));
                        }
                        403 | 429 => {
                            if attempt + 1 >= rl.query_max_retries {
                                return Err(GdtError::RateLimited(code));
                            }
                            // Bảng backoff cố định từ nhị phân: (5, 30, 120)[min(attempt, 2)] + jitter
                            let base = [5u64, 30, 120][attempt.min(2)] as f64;
                            let jitter = random_f64_range(0.5, 1.5);
                            cancellable_sleep(state, base + jitter).await?;
                        }
                        408 | 500 | 502 | 503 | 504 => {
                            if attempt + 1 >= rl.query_max_retries {
                                let text = resp.text().await.unwrap_or_default();
                                return Err(GdtError::Api(format!(
                                    "HTTP {} quá tải sau {} lần thử tại trang {}: {}",
                                    code, rl.query_max_retries, page, text
                                )));
                            }
                            // Bảng backoff timeout từ nhị phân: (2, 6, 18)[min(attempt, 2)] + jitter
                            let base = [2u64, 6, 18][attempt.min(2)] as f64;
                            let jitter = random_f64_range(0.2, 1.0);
                            cancellable_sleep(state, base + jitter).await?;
                        }
                        _ => {
                            let text = resp.text().await.unwrap_or_default();
                            return Err(GdtError::Api(format!(
                                "HTTP {} không mong đợi tại trang {}: {}",
                                code, page, text
                            )));
                        }
                    }
                }
                Err(e) => {
                    if attempt + 1 >= rl.query_max_retries {
                        return Err(GdtError::Http(e));
                    }
                    let base = [2u64, 6, 18][attempt.min(2)] as f64;
                    let jitter = random_f64_range(0.2, 1.0);
                    cancellable_sleep(state, base + jitter).await?;
                }
            }
        }

        let data = page_data.ok_or_else(|| {
            GdtError::Api(format!(
                "Không lấy được dữ liệu trang {} cho chunk {}-{}",
                page, chunk.from_date, chunk.to_date
            ))
        })?;

        if page == 1 {
            first_page_total = data.total;
            // Adaptive Chunk Splitting: nếu tổng số hóa đơn > 100 trong lát > 1 ngày -> ngắt sớm để chia nhỏ
            if first_page_total > 100 && chunk.days > 1 {
                return Ok(ChunkFetchOutcome::NeedsAdaptiveSplit {
                    total_gdt: first_page_total,
                });
            }
        }

        for dto in data.datas {
            let norm = normalize_invoice(dto, source);
            // Lọc thêm theo khmshdon / tthai ở client-side nếu có nhiều tiêu chí
            if !khmshdon_filter.is_empty() {
                match norm.khmshdon_int {
                    Some(k) if khmshdon_filter.contains(&k) => {}
                    _ => continue,
                }
            }
            if !tthai_filter.is_empty() {
                match norm.dto.tthai {
                    Some(t) if tthai_filter.contains(&t) => {}
                    _ => continue,
                }
            }
            accumulated.push(norm);
        }

        if let Some(handle) = app {
            let _ = handle.emit_all(
                EVENT_SYNC_PROGRESS,
                SyncProgressEvent {
                    username: username.to_string(),
                    source_key: source.config_key.clone(),
                    source_label: source.label.clone(),
                    chunk_from: chunk.from_date.clone(),
                    chunk_to: chunk.to_date.clone(),
                    page,
                    total_in_chunk: first_page_total,
                    accumulated_in_chunk: accumulated.len(),
                    message: format!(
                        "[{}] {}-{}: Trang {} ({}/{})",
                        source.config_key,
                        chunk.from_date,
                        chunk.to_date,
                        page,
                        accumulated.len(),
                        first_page_total
                    ),
                },
            );
        }

        match data.state {
            Some(st) if !st.trim().is_empty() => current_state = Some(st),
            _ => break,
        }
    }

    Ok(ChunkFetchOutcome::Completed(accumulated))
}

/// Quét ĐẦY ĐỦ danh sách hóa đơn theo bộ lọc:
/// Hỗ trợ toàn bộ 2 chiều (Mua vào & Bán ra), hóa đơn GTGT (`khmshdon=1`), hóa đơn Bán hàng (`khmshdon=2`),
/// có mã CQT (`ttxly=5`), không có mã CQT (`ttxly=6`) và Máy tính tiền (`SCO`, `ttxly=8`).
pub async fn query_invoices_all(
    state: &GdtClientState,
    app: Option<&AppHandle>,
    filter: InvoiceQueryFilter,
) -> Result<QueryAllResult, GdtError> {
    state.reset_cancel();
    let _ = state.get_token(&filter.username).await?;

    let directions = if filter.directions.is_empty() {
        vec![InvoiceDirection::Purchase, InvoiceDirection::Sold]
    } else {
        filter.directions.clone()
    };

    let categories = if filter.categories.is_empty() {
        vec![
            InvoiceCategory::StandardCoded,
            InvoiceCategory::StandardUncoded,
            InvoiceCategory::PosCashRegister,
        ]
    } else {
        filter.categories.clone()
    };

    let endpoints = state.endpoints.read().await.clone();
    let all_sources = build_default_sync_sources(&endpoints);

    // Chọn đúng tập nguồn từ SYNC_SOURCES (tránh gọi trùng tax_api_sold 2 lần khi chọn cả StandardCoded và StandardUncoded)
    let want_standard = categories.contains(&InvoiceCategory::StandardCoded)
        || categories.contains(&InvoiceCategory::StandardUncoded);
    let selected_sources: Vec<SyncSourceConfig> = all_sources
        .into_iter()
        .filter(|src| {
            if !directions.contains(&src.direction) {
                return false;
            }
            match src.direction {
                InvoiceDirection::Sold => {
                    if src.category == InvoiceCategory::PosCashRegister {
                        categories.contains(&InvoiceCategory::PosCashRegister)
                    } else {
                        want_standard
                    }
                }
                InvoiceDirection::Purchase => categories.contains(&src.category),
            }
        })
        .collect();

    let mut unique_map: HashMap<String, NormalizedInvoice> = HashMap::new();
    let mut ordered_keys: Vec<String> = Vec::new();
    let mut source_stats: Vec<SourceQueryStat> = Vec::new();

    for source in selected_sources {
        if state.is_cancelled() {
            return Err(GdtError::Cancelled);
        }

        // Nếu nguồn SCO yêu cầu Captcha mà người dùng chưa cung cấp ckey/cvalue -> ghi nhận cảnh báo thay vì fail toàn bộ
        if source.requires_captcha
            && (filter.sco_captcha_key.as_deref().unwrap_or("").trim().is_empty()
                || filter
                    .sco_captcha_value
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty())
        {
            source_stats.push(SourceQueryStat {
                config_key: source.config_key.clone(),
                label: source.label.clone(),
                direction: source.direction,
                total_fetched: 0,
                chunks_processed: 0,
                chunk_sha256: calculate_chunk_sha256(&[]),
                skipped_reason: Some(
                    "Bỏ qua nguồn SCO (Máy tính tiền) do chưa truyền sco_captcha_key và sco_captcha_value"
                        .to_string(),
                ),
            });
            continue;
        }

        let initial_chunks = split_date_range(&filter.from_date, &filter.to_date, source.max_days)?;
        let mut queue: VecDeque<DateChunk> = initial_chunks.into_iter().collect();
        let mut source_invoices: Vec<NormalizedInvoice> = Vec::new();
        let mut chunks_processed = 0usize;

        while let Some(chunk) = queue.pop_front() {
            match fetch_single_chunk(
                state,
                app,
                &filter.username,
                &source,
                &chunk,
                &filter.khmshdon_filter,
                &filter.tthai_filter,
                filter.sco_captcha_key.as_deref(),
                filter.sco_captcha_value.as_deref(),
            )
            .await?
            {
                ChunkFetchOutcome::NeedsAdaptiveSplit { total_gdt } => {
                    let sub_chunks = adaptive_split_chunk(&chunk, total_gdt)?;
                    // Đưa các sub-chunk lên đầu hàng đợi theo đúng thứ tự thời gian
                    for sub in sub_chunks.into_iter().rev() {
                        queue.push_front(sub);
                    }
                }
                ChunkFetchOutcome::Completed(mut items) => {
                    chunks_processed += 1;
                    // Đối với Sold chuẩn, nếu người dùng chỉ yêu cầu riêng Có mã (5) hoặc Không mã (6)
                    if source.direction == InvoiceDirection::Sold
                        && source.category != InvoiceCategory::PosCashRegister
                    {
                        let want_coded = categories.contains(&InvoiceCategory::StandardCoded);
                        let want_uncoded = categories.contains(&InvoiceCategory::StandardUncoded);
                        if want_coded && !want_uncoded {
                            items.retain(|i| i.dto.ttxly == Some(5));
                        } else if !want_coded && want_uncoded {
                            items.retain(|i| i.dto.ttxly == Some(6) || i.dto.ttxly == Some(7));
                        }
                    }

                    for item in items {
                        let dedup_id =
                            format!("{}:{}", item.direction.as_folder_name(), item.invoice_key);
                        if !unique_map.contains_key(&dedup_id) {
                            ordered_keys.push(dedup_id.clone());
                        }
                        unique_map.insert(dedup_id, item.clone());
                        source_invoices.push(item);
                    }
                }
            }
        }

        let src_hash = calculate_chunk_sha256(&source_invoices);
        source_stats.push(SourceQueryStat {
            config_key: source.config_key,
            label: source.label,
            direction: source.direction,
            total_fetched: source_invoices.len(),
            chunks_processed,
            chunk_sha256: src_hash,
            skipped_reason: None,
        });
    }

    let invoices: Vec<NormalizedInvoice> = ordered_keys
        .into_iter()
        .filter_map(|k| unique_map.remove(&k))
        .collect();
    let combined_sha256 = calculate_chunk_sha256(&invoices);

    Ok(QueryAllResult {
        username: filter.username,
        from_date: filter.from_date,
        to_date: filter.to_date,
        total_unique_invoices: invoices.len(),
        combined_sha256,
        source_stats,
        invoices,
    })
}

/// Lấy chi tiết 1 hóa đơn (`GET /api/query/invoices/detail` hoặc `/api/sco-query/invoices/detail`)
/// Hỗ trợ tự động nhận diện MTT/SCO (`khhdon[3] == 'M'` hoặc `khmshdon == 6`) và Fallback khi gặp 404 / resultCode 404.
pub async fn fetch_invoice_detail(
    state: &GdtClientState,
    app: Option<&AppHandle>,
    username: &str,
    nbmst: &str,
    khhdon: &str,
    shdon: &str,
    khmshdon: i32,
    is_sco: bool,
) -> Result<GdtInvoiceDto, GdtError> {
    let token = state.get_token(username).await?;
    let ep = state.endpoints.read().await.clone();
    let rl = state.rate_limits.read().await.clone();

    let is_sco_detected = detect_is_sco(is_sco, Some(khhdon), Some(khmshdon), 0);
    let candidates = if is_sco_detected {
        [ep.detail_sco, ep.detail_standard]
    } else {
        [ep.detail_standard, ep.detail_sco]
    };

    let params = format!(
        "nbmst={}&khhdon={}&shdon={}&khmshdon={}",
        urlencoding::encode(nbmst.trim()),
        urlencoding::encode(khhdon.trim()),
        urlencoding::encode(shdon.trim()),
        khmshdon
    );

    let mut last_error: Option<GdtError> = None;

    for base_url in candidates {
        let url = format!("{}?{}", base_url, params);
        for attempt in 0..rl.detail_max_retries {
            if state.is_cancelled() {
                return Err(GdtError::Cancelled);
            }
            let pre_delay = random_f64_range(rl.detail_delay_min_secs, rl.detail_delay_max_secs);
            cancellable_sleep(state, pre_delay).await?;

            let headers = GdtClientState::build_auth_headers(
                &token,
                Some("Xem hóa đơn"),
                Some("https://hoadondientu.gdt.gov.vn/tra-cuu/tra-cuu-hoa-don"),
            )?;

            let resp = match state
                .client
                .get(&url)
                .headers(headers)
                .timeout(Duration::from_secs(15))
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    last_error = Some(GdtError::Http(e));
                    let jitter = random_f64_range(0.5, 1.5);
                    let backoff = rl.detail_base_backoff_secs * 2f64.powi(attempt as i32) + jitter;
                    cancellable_sleep(state, backoff).await?;
                    continue;
                }
            };

            let code = resp.status().as_u16();
            if code == 401 {
                state
                    .invalidate_session(app, username, "HTTP 401 khi lấy chi tiết hóa đơn")
                    .await;
                return Err(GdtError::Unauthorized(
                    "Token hết hạn khi lấy chi tiết hóa đơn".to_string(),
                ));
            }

            let text = resp.text().await.unwrap_or_default();

            if code == 200 {
                if text.trim_start().starts_with('{') {
                    if let Ok(check) = serde_json::from_str::<GdtErrorOrStatusResponse>(&text) {
                        if check.result_code == Some(404) {
                            last_error = Some(GdtError::Api(format!(
                                "API trả resultCode 404 tại {}",
                                base_url
                            )));
                            break; // Fallback sang endpoint thứ 2
                        }
                    }
                    let dto: GdtInvoiceDto = serde_json::from_str(&text).map_err(|e| {
                        GdtError::Api(format!("Lỗi parse JSON detail: {}", e))
                    })?;
                    return Ok(dto);
                }
                return Err(GdtError::WafBlocked);
            } else if code == 404 {
                last_error = Some(GdtError::Api(format!("HTTP 404 tại {}", base_url)));
                break; // Fallback sang endpoint thứ 2
            } else if code == 429 || code == 403 {
                last_error = Some(GdtError::RateLimited(code));
                let jitter = random_f64_range(0.5, 1.5);
                let backoff = rl.detail_base_backoff_secs * 2f64.powi(attempt as i32) + jitter;
                cancellable_sleep(state, backoff).await?;
            } else if code == 500 && text.contains("Không có quyền xem hóa đơn này") {
                return Err(GdtError::NoPermission);
            } else {
                last_error = Some(GdtError::Api(format!(
                    "Lỗi fetch_invoice_detail (HTTP {}): {}",
                    code,
                    text.chars().take(200).collect::<String>()
                )));
                if attempt + 1 < rl.detail_max_retries {
                    let backoff = rl.detail_base_backoff_secs * 2f64.powi(attempt as i32);
                    cancellable_sleep(state, backoff).await?;
                }
            }
        }
    }

    Err(last_error.unwrap_or_else(|| {
        GdtError::Api("Không thể lấy chi tiết hóa đơn ở cả endpoint Standard và SCO".to_string())
    }))
}
