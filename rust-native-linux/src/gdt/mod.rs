pub mod auth;
pub mod downloader;
pub mod models;
pub mod query;

use crate::events::EventSink;
use auth::GdtClientState;
use models::*;
use std::path::PathBuf;

/// Khởi tạo `GdtClientState` thuần Rust (không cần Tauri).
pub fn init_gdt_state(
    app_root: PathBuf,
    assets_dir: Option<PathBuf>,
) -> Result<GdtClientState, GdtError> {
    GdtClientState::new(app_root, assets_dir)
}

pub async fn get_captcha(
    state: &GdtClientState,
    is_sco: bool,
) -> Result<CaptchaChallenge, String> {
    auth::fetch_captcha(state, is_sco).await.map_err(Into::into)
}

pub async fn login(
    state: &GdtClientState,
    username: &str,
    password: &str,
    cvalue: &str,
    ckey: &str,
) -> Result<LoginResult, String> {
    auth::login(state, username, password, cvalue, ckey)
        .await
        .map_err(Into::into)
}

pub async fn set_manual_token(
    state: &GdtClientState,
    username: &str,
    token: &str,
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
    let primed = auth::ensure_session_primed(state, &clean_user, &clean_token)
        .await
        .unwrap_or(false);

    Ok(LoginResult {
        username: clean_user,
        token: clean_token,
        session_primed: primed,
    })
}

pub async fn fetch_profile(
    state: &GdtClientState,
    sink: Option<&EventSink>,
    username: &str,
) -> Result<TaxpayerProfile, String> {
    auth::fetch_profile(state, sink, username)
        .await
        .map_err(Into::into)
}

pub async fn logout(state: &GdtClientState, sink: Option<&EventSink>, username: &str) {
    state
        .invalidate_session(sink, username, "Người dùng chủ động đăng xuất")
        .await;
}

pub async fn query_invoices(
    state: &GdtClientState,
    sink: Option<&EventSink>,
    filter: InvoiceQueryFilter,
) -> Result<QueryAllResult, String> {
    query::query_invoices_all(state, sink, filter)
        .await
        .map_err(Into::into)
}

pub async fn download_batch(
    state: &GdtClientState,
    sink: Option<&EventSink>,
    request: DownloadBatchRequest,
) -> Result<DownloadBatchSummary, String> {
    downloader::download_invoices_batch(state, sink, request)
        .await
        .map_err(Into::into)
}

pub fn cancel_operations(state: &GdtClientState) {
    state.request_cancel();
}
