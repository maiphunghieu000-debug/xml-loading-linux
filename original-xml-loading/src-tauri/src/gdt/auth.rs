use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rand::Rng;
use regex::Regex;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Client, StatusCode};
use tauri::{AppHandle, Manager};
use tokio::sync::{Mutex, RwLock, Semaphore};
use tokio::time::sleep;
use uuid::Uuid;

use super::models::{
    CaptchaChallenge, GdtCaptchaApiResponse, GdtEndpointsConfig, GdtError, GdtLoginRequest,
    GdtLoginResponse, LoginResult, RateLimitConfig, SessionExpiredEvent, SessionStatus,
    TaxpayerProfile,
};

pub const EVENT_SYNC_PROGRESS: &str = "gdt://sync-progress";
pub const EVENT_DOWNLOAD_PROGRESS: &str = "gdt://download-progress";
pub const EVENT_SESSION_EXPIRED: &str = "gdt://session-expired";
pub const EVENT_SERVER_BLOCKED: &str = "gdt://server-blocked";

/// Trạng thái quản lý kết nối, phiên đăng nhập và giới hạn tốc độ dùng chung trong Tauri State
pub struct GdtClientState {
    pub client: Client,
    pub endpoints: Arc<RwLock<GdtEndpointsConfig>>,
    pub rate_limits: Arc<RwLock<RateLimitConfig>>,
    pub access_tokens: Arc<Mutex<HashMap<String, String>>>,
    pub primed_sessions: Arc<Mutex<HashSet<String>>>,
    pub dlq_semaphore: Arc<Semaphore>,
    pub consecutive_blocks: Arc<Mutex<u32>>,
    pub cancel_flag: Arc<AtomicBool>,
    pub request_counter: Arc<AtomicU64>,
    pub app_root: PathBuf,
    pub assets_dir: Option<PathBuf>,
}

impl GdtClientState {
    /// Khởi tạo client HTTP với CookieJar lưu session cookie (jwt, TS01..., JSESSIONID)
    pub fn new(app_root: PathBuf, assets_dir: Option<PathBuf>) -> Result<Self, GdtError> {
        let rate_limits = RateLimitConfig::default();
        let client = Client::builder()
            .cookie_store(true)
            .gzip(true)
            .brotli(true)
            .deflate(true)
            .pool_max_idle_per_host(4)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(120))
            .build()?;

        Ok(Self {
            client,
            endpoints: Arc::new(RwLock::new(GdtEndpointsConfig::default())),
            dlq_semaphore: Arc::new(Semaphore::new(rate_limits.download_concurrency)),
            rate_limits: Arc::new(RwLock::new(rate_limits)),
            access_tokens: Arc::new(Mutex::new(HashMap::new())),
            primed_sessions: Arc::new(Mutex::new(HashSet::new())),
            consecutive_blocks: Arc::new(Mutex::new(0)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            request_counter: Arc::new(AtomicU64::new(0)),
            app_root,
            assets_dir,
        })
    }

    /// Tạo bộ Header giả lập trình duyệt Chrome 123 (khớp 100% TaxSyncService gốc)
    /// Tự động cấp mới `request-id` (UUIDv4) trên từng HTTP request.
    pub fn build_base_headers() -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(
            "User-Agent",
            HeaderValue::from_static(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/123.0.0.0 Safari/537.36",
            ),
        );
        h.insert(
            "Accept",
            HeaderValue::from_static("application/json, text/plain, */*"),
        );
        h.insert(
            "Accept-Language",
            HeaderValue::from_static("vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7"),
        );
        h.insert(
            "Origin",
            HeaderValue::from_static("https://hoadondientu.gdt.gov.vn"),
        );
        h.insert(
            "Referer",
            HeaderValue::from_static("https://hoadondientu.gdt.gov.vn/"),
        );
        h.insert(
            "Sec-Ch-Ua",
            HeaderValue::from_static(
                "\"Google Chrome\";v=\"123\", \"Not:A-Brand\";v=\"8\", \"Chromium\";v=\"123\"",
            ),
        );
        h.insert("Sec-Ch-Ua-Mobile", HeaderValue::from_static("?0"));
        h.insert("Sec-Ch-Ua-Platform", HeaderValue::from_static("\"Windows\""));
        h.insert("Sec-Fetch-Site", HeaderValue::from_static("same-origin"));
        h.insert("Sec-Fetch-Mode", HeaderValue::from_static("cors"));
        h.insert("Sec-Fetch-Dest", HeaderValue::from_static("empty"));
        h.insert("Connection", HeaderValue::from_static("keep-alive"));
        h.insert("Cache-Control", HeaderValue::from_static("no-cache"));
        h.insert("Pragma", HeaderValue::from_static("no-cache"));
        h.insert("Priority", HeaderValue::from_static("u=1, i"));
        h.insert(
            HeaderName::from_static("end-point"),
            HeaderValue::from_static("/tra-cuu/tra-cuu-hoa-don"),
        );
        if let Ok(req_id) = HeaderValue::from_str(&Uuid::new_v4().to_string()) {
            h.insert(HeaderName::from_static("request-id"), req_id);
        }
        h
    }

    /// Đính kèm `Authorization: Bearer <token>` và `Action` (URL-encoded)
    pub fn build_auth_headers(
        token: &str,
        action_label: Option<&str>,
        referer_override: Option<&str>,
    ) -> Result<HeaderMap, GdtError> {
        let mut headers = Self::build_base_headers();
        let bearer = HeaderValue::from_str(&format!("Bearer {}", token))
            .map_err(|e| GdtError::InvalidParam(format!("Token chứa ký tự không hợp lệ: {}", e)))?;
        headers.insert("Authorization", bearer);

        if let Some(action) = action_label {
            let encoded = urlencoding::encode(action);
            if let Ok(val) = HeaderValue::from_str(&encoded) {
                headers.insert(HeaderName::from_static("action"), val);
            }
        }
        if let Some(referer) = referer_override {
            if let Ok(val) = HeaderValue::from_str(referer) {
                headers.insert("Referer", val);
            }
        }
        Ok(headers)
    }

    pub async fn get_token(&self, username: &str) -> Result<String, GdtError> {
        self.access_tokens
            .lock()
            .await
            .get(username)
            .cloned()
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                GdtError::Unauthorized(format!("Chưa có token cho MST {}", username))
            })
    }

    pub async fn set_token(&self, username: &str, token: String) {
        self.access_tokens
            .lock()
            .await
            .insert(username.to_string(), token);
        let mut primed = self.primed_sessions.lock().await;
        primed.remove(username);
        primed.remove(&format!("{}_primed", username));
    }

    /// Xóa token và đánh dấu hết phiên khi gặp HTTP 401 hoặc đăng xuất
    pub async fn invalidate_session(
        &self,
        app: Option<&AppHandle>,
        username: &str,
        reason: &str,
    ) {
        self.access_tokens.lock().await.remove(username);
        let mut primed = self.primed_sessions.lock().await;
        primed.remove(username);
        primed.remove(&format!("{}_primed", username));
        drop(primed);

        if let Some(handle) = app {
            let _ = handle.emit_all(
                EVENT_SESSION_EXPIRED,
                SessionExpiredEvent {
                    username: username.to_string(),
                    reason: reason.to_string(),
                },
            );
        }
    }

    pub fn reset_cancel(&self) {
        self.cancel_flag.store(false, Ordering::SeqCst);
    }

    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::SeqCst)
    }
}

/// Hàm tiện ích sinh số ngẫu nhiên an toàn cho async (không giữ ThreadRng qua `.await`)
pub fn random_f64_range(min: f64, max: f64) -> f64 {
    if max <= min {
        return min;
    }
    rand::thread_rng().gen_range(min..=max)
}

/// Nghỉ có kiểm tra cờ hủy mỗi 200ms để phản hồi nhanh khi người dùng bấm Hủy
pub async fn cancellable_sleep(state: &GdtClientState, total_secs: f64) -> Result<(), GdtError> {
    if total_secs <= 0.0 {
        return Ok(());
    }
    let mut remaining_ms = (total_secs * 1000.0) as u64;
    while remaining_ms > 0 {
        if state.is_cancelled() {
            return Err(GdtError::Cancelled);
        }
        let step = remaining_ms.min(200);
        sleep(Duration::from_millis(step)).await;
        remaining_ms -= step;
    }
    Ok(())
}

/// Bước 1 của luồng xác thực (hoặc tra cứu SCO): Lấy ảnh Captcha + mã `ckey` từ `GET /api/captcha`
pub async fn fetch_captcha(
    state: &GdtClientState,
    is_sco: bool,
) -> Result<CaptchaChallenge, GdtError> {
    let url = state.endpoints.read().await.captcha.clone();
    let mut headers = GdtClientState::build_base_headers();

    if is_sco {
        headers.insert(
            "Accept-Language",
            HeaderValue::from_static("en-US,en;q=0.9"),
        );
        headers.insert(HeaderName::from_static("action"), HeaderValue::from_static(""));
        headers.insert(
            "Referer",
            HeaderValue::from_static("https://hoadondientu.gdt.gov.vn/tra-cuu/tra-cuu-hoa-don"),
        );
    } else {
        headers.insert(
            "X-Requested-With",
            HeaderValue::from_static("XMLHttpRequest"),
        );
    }

    let resp = state
        .client
        .get(&url)
        .headers(headers)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    let status = resp.status();
    if !status.is_success() {
        return Err(GdtError::Api(format!(
            "Lỗi lấy Captcha (HTTP {})",
            status.as_u16()
        )));
    }

    let ctype = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if !ctype.contains("application/json") {
        return Err(GdtError::WafBlocked);
    }

    let api_res: GdtCaptchaApiResponse = resp.json().await?;
    let is_svg = api_res.content.contains("<svg");

    let (image_bytes, data_url) = if is_svg {
        let bytes = api_res.content.as_bytes().to_vec();
        let encoded_svg = BASE64.encode(&bytes);
        (bytes, format!("data:image/svg+xml;base64,{}", encoded_svg))
    } else {
        let after_comma = api_res
            .content
            .split(',')
            .last()
            .unwrap_or(&api_res.content);
        let re = Regex::new(r"[^A-Za-z0-9+/=]").expect("valid static regex");
        let mut clean = re.replace_all(after_comma, "").to_string();
        let rem = clean.len() % 4;
        if rem != 0 {
            clean.push_str(&"=".repeat(4 - rem));
        }
        let decoded = BASE64
            .decode(&clean)
            .map_err(|e| GdtError::Api(format!("Lỗi giải mã Base64 ảnh Captcha: {}", e)))?;
        let data_url = if api_res.content.starts_with("data:image/") {
            api_res.content.clone()
        } else {
            format!("data:image/png;base64,{}", clean)
        };
        (decoded, data_url)
    };

    Ok(CaptchaChallenge {
        ckey: api_res.key,
        is_svg,
        raw_content: api_res.content,
        data_url,
        image_bytes,
    })
}

/// Bước 2: Đăng nhập cổng Thuế (`POST /api/security-taxpayer/authenticate`) bằng mã Captcha người dùng nhập
pub async fn login(
    state: &GdtClientState,
    username: &str,
    password: &str,
    cvalue: &str,
    ckey: &str,
) -> Result<LoginResult, GdtError> {
    // Nghỉ giả lập thao tác người dùng (khớp 1.0 - 2.5s trong login_legacy gốc)
    let human_delay = random_f64_range(1.0, 2.5);
    sleep(Duration::from_secs_f64(human_delay)).await;

    let url = state.endpoints.read().await.login.clone();
    let mut headers = GdtClientState::build_base_headers();
    headers.insert(
        "Content-Type",
        HeaderValue::from_static("application/json"),
    );
    headers.insert(
        "X-Requested-With",
        HeaderValue::from_static("XMLHttpRequest"),
    );
    let action_encoded = urlencoding::encode("Đăng nhập");
    headers.insert(
        HeaderName::from_static("action"),
        HeaderValue::from_str(&action_encoded).expect("valid encoded header"),
    );

    let payload = GdtLoginRequest {
        username: username.trim().to_string(),
        password: password.to_string(),
        cvalue: cvalue.trim().to_string(),
        ckey: ckey.trim().to_string(),
    };

    let resp = state
        .client
        .post(&url)
        .headers(headers)
        .json(&payload)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    let ctype = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if !ctype.contains("application/json") {
        return Err(GdtError::WafBlocked);
    }

    let status = resp.status();
    let body: GdtLoginResponse = resp.json().await?;

    if status == StatusCode::OK {
        if let Some(token) = body.token.filter(|t| !t.trim().is_empty()) {
            state.set_token(username.trim(), token.clone()).await;
            let primed = ensure_session_primed(state, username.trim(), &token)
                .await
                .unwrap_or(false);
            return Ok(LoginResult {
                username: username.trim().to_string(),
                token,
                session_primed: primed,
            });
        }
    }

    let err_msg = body
        .message
        .unwrap_or_else(|| "Sai tài khoản, mật khẩu hoặc mã captcha".to_string());
    if err_msg.to_lowercase().contains("captcha") {
        Err(GdtError::CaptchaMismatch(err_msg))
    } else if status == StatusCode::UNAUTHORIZED {
        Err(GdtError::Unauthorized(err_msg))
    } else {
        Err(GdtError::Api(format!(
            "Đăng nhập thất bại (HTTP {}): {}",
            status.as_u16(),
            err_msg
        )))
    }
}

/// Kiểm tra và làm ấm phiên (`GET /api/security-taxpayer/check-session`) trước khi tải XML
pub async fn ensure_session_primed(
    state: &GdtClientState,
    username: &str,
    token: &str,
) -> Result<bool, GdtError> {
    let prime_key = format!("{}_primed", username);
    if state.primed_sessions.lock().await.contains(&prime_key) {
        return Ok(true);
    }

    let url = state.endpoints.read().await.check_session.clone();
    let headers = GdtClientState::build_auth_headers(
        token,
        Some("Lấy thông tin người nộp thuế"),
        None,
    )?;

    let resp = state
        .client
        .get(&url)
        .headers(headers)
        .timeout(Duration::from_secs(10))
        .send()
        .await?;

    if resp.status() == StatusCode::UNAUTHORIZED {
        return Err(GdtError::Unauthorized(
            "Token hết hạn khi kiểm tra check-session".to_string(),
        ));
    }

    if resp.status().is_success() {
        let mut primed = state.primed_sessions.lock().await;
        primed.insert(prime_key);
        primed.insert(username.to_string());
        return Ok(true);
    }

    Ok(false)
}

/// Chủ động kiểm tra trạng thái phiên từ xa với Cổng Thuế
pub async fn check_session_status(
    state: &GdtClientState,
    app: Option<&AppHandle>,
    username: &str,
) -> Result<SessionStatus, GdtError> {
    let token_opt = state.access_tokens.lock().await.get(username).cloned();
    let Some(token) = token_opt else {
        return Ok(SessionStatus {
            username: username.to_string(),
            is_logged_in: false,
            is_valid_remote: false,
            is_primed: false,
        });
    };

    let url = state.endpoints.read().await.check_session.clone();
    let headers = GdtClientState::build_auth_headers(
        &token,
        Some("Lấy thông tin người nộp thuế"),
        None,
    )?;

    let resp = state
        .client
        .get(&url)
        .headers(headers)
        .timeout(Duration::from_secs(10))
        .send()
        .await?;

    if resp.status() == StatusCode::UNAUTHORIZED {
        state
            .invalidate_session(app, username, "HTTP 401 từ /check-session")
            .await;
        return Ok(SessionStatus {
            username: username.to_string(),
            is_logged_in: false,
            is_valid_remote: false,
            is_primed: false,
        });
    }

    let ok = resp.status().is_success();
    if ok {
        let mut primed = state.primed_sessions.lock().await;
        primed.insert(format!("{}_primed", username));
        primed.insert(username.to_string());
    }
    let is_primed = state
        .primed_sessions
        .lock()
        .await
        .contains(&format!("{}_primed", username));

    Ok(SessionStatus {
        username: username.to_string(),
        is_logged_in: true,
        is_valid_remote: ok,
        is_primed,
    })
}

/// Lấy hồ sơ người nộp thuế (`GET /api/security-taxpayer/profile`)
pub async fn fetch_profile(
    state: &GdtClientState,
    app: Option<&AppHandle>,
    username: &str,
) -> Result<TaxpayerProfile, GdtError> {
    let token = state.get_token(username).await?;
    let url = state.endpoints.read().await.profile.clone();
    let headers = GdtClientState::build_auth_headers(
        &token,
        Some("Lấy thông tin người nộp thuế"),
        None,
    )?;

    let resp = state
        .client
        .get(&url)
        .headers(headers)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    if resp.status() == StatusCode::UNAUTHORIZED {
        state
            .invalidate_session(app, username, "HTTP 401 từ /profile")
            .await;
        return Err(GdtError::Unauthorized(
            "Token hết hạn khi lấy profile".to_string(),
        ));
    }

    if !resp.status().is_success() {
        return Err(GdtError::Api(format!(
            "Lỗi lấy profile người nộp thuế (HTTP {})",
            resp.status().as_u16()
        )));
    }

    let profile: TaxpayerProfile = resp.json().await?;
    Ok(profile)
}
