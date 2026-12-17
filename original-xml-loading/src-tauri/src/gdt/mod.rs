pub mod auth;
pub mod downloader;
pub mod models;
pub mod query;

use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

pub use auth::{
    GdtClientState, EVENT_DOWNLOAD_PROGRESS, EVENT_SERVER_BLOCKED, EVENT_SESSION_EXPIRED,
    EVENT_SYNC_PROGRESS,
};
pub use models::*;

/// Struct trả về nội dung file XML đã tải để tự động nạp thẳng vào Bảng kê hiện tại (tương thích XmlFileEntry)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedXmlEntry {
    pub file_name: String,
    pub relative_path: String,
    pub full_path: String,
    pub root_folder: String,
    pub content: String,
}

fn read_xml_text_bom_safe(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Lỗi đọc file XML: {}", e))?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return Ok(String::from_utf16_lossy(&u16s));
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return Ok(String::from_utf16_lossy(&u16s));
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Ok(String::from_utf8_lossy(&bytes[3..]).into_owned());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Khởi tạo `GdtClientState` để đăng ký vào Tauri qua `.manage(init_gdt_state(...)?)`
pub fn init_gdt_state(
    app_root: PathBuf,
    assets_dir: Option<PathBuf>,
) -> Result<GdtClientState, GdtError> {
    GdtClientState::new(app_root, assets_dir)
}

/// Command 1: Lấy Captcha (SVG hoặc ảnh Base64 + `ckey`) từ Cổng Thuế
/// - `is_sco = false`: Captcha đăng nhập chuẩn
/// - `is_sco = true`: Captcha phục vụ tra cứu hóa đơn khởi tạo từ máy tính tiền (SCO)
#[tauri::command]
pub async fn gdt_get_captcha(
    state: State<'_, GdtClientState>,
    is_sco: Option<bool>,
) -> Result<CaptchaChallenge, String> {
    auth::fetch_captcha(&state, is_sco.unwrap_or(false))
        .await
        .map_err(Into::into)
}

/// Command 2: Đăng nhập Cổng Thuế bằng MST (`username`), mật khẩu (`password`),
/// mã Captcha người dùng nhập (`cvalue`) và khóa Captcha (`ckey`).
#[tauri::command]
pub async fn gdt_login(
    state: State<'_, GdtClientState>,
    username: String,
    password: String,
    cvalue: String,
    ckey: String,
) -> Result<LoginResult, String> {
    auth::login(&state, &username, &password, &cvalue, &ckey)
        .await
        .map_err(Into::into)
}

/// Command bổ sung: Nạp thủ công JWT Token từ trình duyệt vào RAM của `GdtClientState`
#[tauri::command]
pub async fn gdt_set_manual_token(
    state: State<'_, GdtClientState>,
    username: String,
    token: String,
) -> Result<LoginResult, String> {
    let clean_user = username.trim().to_string();
    let clean_token = token
        .trim()
        .trim_start_matches("Bearer ")
        .trim_start_matches("bearer ")
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string();
    if clean_user.is_empty() || clean_token.is_empty() {
        return Err("Vui lòng nhập đầy đủ Mã số thuế và chuỗi JWT Token hợp lệ.".to_string());
    }
    state.set_token(&clean_user, clean_token.clone()).await;
    let primed = auth::ensure_session_primed(&state, &clean_user, &clean_token)
        .await
        .unwrap_or(false);
    Ok(LoginResult {
        username: clean_user,
        token: clean_token,
        session_primed: primed,
    })
}

/// Command 3: Kiểm tra trạng thái phiên đăng nhập và làm ấm phiên qua `/check-session`
#[tauri::command]
pub async fn gdt_check_session(
    app: AppHandle,
    state: State<'_, GdtClientState>,
    username: String,
) -> Result<SessionStatus, String> {
    auth::check_session_status(&state, Some(&app), &username)
        .await
        .map_err(Into::into)
}

/// Command 4: Lấy thông tin hồ sơ người nộp thuế từ `/security-taxpayer/profile`
#[tauri::command]
pub async fn gdt_get_profile(
    app: AppHandle,
    state: State<'_, GdtClientState>,
    username: String,
) -> Result<TaxpayerProfile, String> {
    auth::fetch_profile(&state, Some(&app), &username)
        .await
        .map_err(Into::into)
}

/// Command 5: Đăng xuất / xóa JWT Token lưu trong RAM của một MST
#[tauri::command]
pub async fn gdt_logout(
    app: AppHandle,
    state: State<'_, GdtClientState>,
    username: String,
) -> Result<bool, String> {
    state
        .invalidate_session(Some(&app), &username, "Người dùng chủ động đăng xuất")
        .await;
    Ok(true)
}

/// Command 6: Cập nhật động cấu hình Endpoint URL và/hoặc RateLimitConfig tại runtime
#[tauri::command]
pub async fn gdt_update_config(
    state: State<'_, GdtClientState>,
    endpoints: Option<GdtEndpointsConfig>,
    rate_limits: Option<RateLimitConfig>,
) -> Result<bool, String> {
    if let Some(ep) = endpoints {
        *state.endpoints.write().await = ep;
    }
    if let Some(rl) = rate_limits {
        *state.rate_limits.write().await = rl;
    }
    Ok(true)
}

/// Command 7: Quét đầy đủ danh sách hóa đơn theo bộ lọc:
/// Bao gồm GTGT (`khmshdon=1`), Bán hàng (`khmshdon=2`), có mã (`ttxly=5`), không mã (`ttxly=6`),
/// Máy tính tiền (`SCO`, `ttxly=8`) trên cả 2 chiều Mua vào (`purchase`) và Bán ra (`sold`).
#[tauri::command]
pub async fn gdt_query_invoices(
    app: AppHandle,
    state: State<'_, GdtClientState>,
    filter: InvoiceQueryFilter,
) -> Result<QueryAllResult, String> {
    query::query_invoices_all(&state, Some(&app), filter)
        .await
        .map_err(Into::into)
}

/// Command 8: Lấy JSON chi tiết đầy đủ (gồm danh sách dòng hàng `hdhhdvu`) của 1 hóa đơn.
/// Tự động nhận diện MTT/SCO và fallback giữa `/api/query/invoices/detail` <-> `/api/sco-query/invoices/detail`.
#[tauri::command]
pub async fn gdt_get_invoice_detail(
    app: AppHandle,
    state: State<'_, GdtClientState>,
    username: String,
    nbmst: String,
    khhdon: String,
    shdon: String,
    khmshdon: i32,
    is_sco: Option<bool>,
) -> Result<GdtInvoiceDto, String> {
    query::fetch_invoice_detail(
        &state,
        Some(&app),
        &username,
        &nbmst,
        &khhdon,
        &shdon,
        khmshdon,
        is_sco.unwrap_or(false),
    )
    .await
    .map_err(Into::into)
}

/// Command 9: Tải 1 hóa đơn gốc (ZIP -> XML/HTML/PDF), kiểm tra toàn vẹn & lưu vào thư mục đích
#[tauri::command]
pub async fn gdt_download_invoice(
    app: AppHandle,
    state: State<'_, GdtClientState>,
    request: DownloadSingleRequest,
) -> Result<DownloadInvoiceResult, String> {
    downloader::download_single_invoice(&state, Some(&app), &request)
        .await
        .map_err(Into::into)
}

/// Command 10: Tải hàng loạt hóa đơn gốc (concurrency mặc định = 2), bỏ qua hóa đơn đã tải,
/// và bắn sự kiện tiến trình `gdt://download-progress` liên tục về Frontend.
#[tauri::command]
pub async fn gdt_download_batch(
    app: AppHandle,
    state: State<'_, GdtClientState>,
    request: DownloadBatchRequest,
) -> Result<DownloadBatchSummary, String> {
    downloader::download_invoices_batch(&state, Some(&app), request)
        .await
        .map_err(Into::into)
}

/// Command 11: Gửi tín hiệu hủy tác vụ quét hoặc tải hàng loạt đang chạy
#[tauri::command]
pub async fn gdt_cancel_operations(state: State<'_, GdtClientState>) -> Result<bool, String> {
    state.request_cancel();
    Ok(true)
}

/// Command 12: Tính mã băm SHA-256 của một danh sách hóa đơn để kiểm tra thay đổi (Deduplication)
#[tauri::command]
pub fn gdt_calculate_chunk_hash(invoices: Vec<NormalizedInvoice>) -> String {
    query::calculate_chunk_sha256(&invoices)
}

/// Command 13: Đọc toàn bộ tệp XML vừa tải (hỗ trợ cả đường dẫn tuyệt đối lẫn tương đối theo `app_root`)
/// để nạp thẳng vào bảng kê hiện tại của ứng dụng (Auto-Ingest).
#[tauri::command]
pub async fn gdt_read_downloaded_xmls(
    state: State<'_, GdtClientState>,
    paths: Vec<String>,
) -> Result<Vec<DownloadedXmlEntry>, String> {
    let mut out = Vec::with_capacity(paths.len());
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut pb = PathBuf::from(trimmed);
        if !pb.is_absolute() {
            pb = state.app_root.join(&pb);
        }
        if !pb.is_file() {
            continue;
        }
        let is_xml = pb
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("xml"))
            .unwrap_or(false);
        if !is_xml {
            continue;
        }
        if let Ok(content) = read_xml_text_bom_safe(&pb) {
            let file_name = pb
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("hoadon.xml")
                .to_string();
            let root_folder = pb
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let full_path = pb.to_string_lossy().replace('/', "\\");
            out.push(DownloadedXmlEntry {
                file_name: file_name.clone(),
                relative_path: file_name,
                full_path,
                root_folder,
                content,
            });
        }
    }
    Ok(out)
}
