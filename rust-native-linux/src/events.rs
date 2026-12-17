use std::sync::mpsc::Sender;

use crate::gdt::models::{
    CaptchaChallenge, DownloadBatchSummary, DownloadProgressEvent, LoginResult, QueryAllResult,
    ServerBlockedEvent, SessionExpiredEvent, SyncProgressEvent, TaxpayerProfile,
};
use crate::xml_parser::{BatchParseSummary, XmlImportProgressPayload};

/// Pure Rust event channel replacing Tauri's `Window::emit` and `AppHandle::emit_all`.
#[derive(Clone, Debug)]
pub enum AppEvent {
    XmlImportProgress(XmlImportProgressPayload),
    XmlBatchComplete {
        summary: BatchParseSummary,
        append: bool,
    },
    XmlImportError(String),
    GdtSyncProgress(SyncProgressEvent),
    GdtDownloadProgress(DownloadProgressEvent),
    GdtSessionExpired(SessionExpiredEvent),
    GdtServerBlocked(ServerBlockedEvent),
    GdtCaptchaLoaded {
        is_sco: bool,
        result: Result<CaptchaChallenge, String>,
    },
    GdtLoginFinished(Result<LoginResult, String>),
    GdtProfileLoaded(Result<TaxpayerProfile, String>),
    GdtQueryFinished(Result<QueryAllResult, String>),
    GdtDownloadBatchFinished {
        result: Result<DownloadBatchSummary, String>,
        auto_ingest: bool,
    },
    ExcelExportFinished(Result<String, String>),
    LogMessage(String),
}

/// Thread-safe event sink passed into XML parser and GDT async workers.
#[derive(Clone)]
pub struct EventSink {
    tx: Sender<AppEvent>,
}

impl EventSink {
    pub fn new(tx: Sender<AppEvent>) -> Self {
        Self { tx }
    }

    pub fn emit(&self, event: AppEvent) {
        let _ = self.tx.send(event);
    }

    pub fn log(&self, msg: impl Into<String>) {
        let _ = self.tx.send(AppEvent::LogMessage(msg.into()));
    }
}
