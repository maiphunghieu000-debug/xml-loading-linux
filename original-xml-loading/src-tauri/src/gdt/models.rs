use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// Chiều hóa đơn: Mua vào (purchase / inbound) hoặc Bán ra (sold / outbound)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceDirection {
    Purchase,
    Sold,
}

impl InvoiceDirection {
    pub fn as_sync_type(&self) -> &'static str {
        match self {
            InvoiceDirection::Purchase => "inbound",
            InvoiceDirection::Sold => "outbound",
        }
    }

    pub fn as_folder_name(&self) -> &'static str {
        match self {
            InvoiceDirection::Purchase => "purchase",
            InvoiceDirection::Sold => "sold",
        }
    }
}

/// Nhóm hóa đơn theo cơ chế truy vấn của Cổng Tổng cục Thuế (Nghị định 123)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceCategory {
    /// Hóa đơn điện tử chuẩn có mã CQT (ttxly == 5 cho Mua vào; chung nguồn sold cho Bán ra)
    StandardCoded,
    /// Hóa đơn điện tử chuẩn không có mã CQT (ttxly == 6 cho Mua vào; chung nguồn sold cho Bán ra)
    StandardUncoded,
    /// Hóa đơn có mã khởi tạo từ máy tính tiền (SCO - Nghị định 123, ttxly == 8 cho Mua vào)
    PosCashRegister,
}

/// Quy tắc tổ chức thư mục lưu trữ file XML/HTML/PDF tải về
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageLayout {
    /// Khớp 100% app gốc: `<root>/runtime/downloads/<username>/<YYYY-MM-DD>/`
    OriginalDateSharding,
    /// Phân cấp đầy đủ theo MST / Năm / Tháng / Chiều: `<root>/<username>/<YYYY>/<MM>/<purchase|sold>/`
    HierarchicalByMonthAndDirection,
}

impl Default for StorageLayout {
    fn default() -> Self {
        StorageLayout::OriginalDateSharding
    }
}

/// Trạng thái tệp XML (khớp XmlStatus IntEnum trong nhị phân gốc)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum XmlStatus {
    NotDownloaded = 0,
    Exist = 1,
    FileMissing = 2,
    NoRecord = 3,
    DownloadError = 4,
}

/// Trạng thái tệp HTML hiển thị (khớp HtmlStatus IntEnum trong nhị phân gốc)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum HtmlStatus {
    NotDownloaded = 0,
    Exist = 1,
    FileMissing = 2,
    RenderFailed = 3,
}

/// Bảng cấu hình Endpoint Cổng Tổng cục Thuế (có thể ghi đè động khi Cổng Thuế đổi route)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtEndpointsConfig {
    pub captcha: String,
    pub login: String,
    pub check_session: String,
    pub profile: String,
    pub sold_standard: String,
    pub sold_sco: String,
    pub purchase_standard: String,
    pub purchase_sco: String,
    pub detail_standard: String,
    pub detail_sco: String,
    pub export_xml_standard: String,
    pub export_xml_sco: String,
}

impl Default for GdtEndpointsConfig {
    fn default() -> Self {
        Self {
            captcha: "https://hoadondientu.gdt.gov.vn/api/captcha".to_string(),
            login: "https://hoadondientu.gdt.gov.vn/api/security-taxpayer/authenticate".to_string(),
            check_session: "https://hoadondientu.gdt.gov.vn/api/security-taxpayer/check-session"
                .to_string(),
            profile: "https://hoadondientu.gdt.gov.vn/api/security-taxpayer/profile".to_string(),
            sold_standard:
                "https://hoadondientu.gdt.gov.vn/api/query/invoices/sold?sort=tdlap:desc&size=50&search="
                    .to_string(),
            sold_sco:
                "https://hoadondientu.gdt.gov.vn/api/sco-query/invoices/sold?sort=tdlap:desc&size=15&search="
                    .to_string(),
            purchase_standard:
                "https://hoadondientu.gdt.gov.vn/api/query/invoices/purchase?sort=tdlap:desc&size=50&search="
                    .to_string(),
            purchase_sco:
                "https://hoadondientu.gdt.gov.vn/api/sco-query/invoices/purchase?sort=tdlap:desc&size=15&search="
                    .to_string(),
            detail_standard: "https://hoadondientu.gdt.gov.vn/api/query/invoices/detail"
                .to_string(),
            detail_sco: "https://hoadondientu.gdt.gov.vn/api/sco-query/invoices/detail".to_string(),
            export_xml_standard: "https://hoadondientu.gdt.gov.vn/api/query/invoices/export-xml?"
                .to_string(),
            export_xml_sco: "https://hoadondientu.gdt.gov.vn/api/sco-query/invoices/export-xml?"
                .to_string(),
        }
    }
}

/// Tham số chống chặn IP & điều tiết tốc độ (khớp RATE_LIMIT_CONFIG trong src.core.sync_config)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub sync_delay_min_secs: f64,
    pub sync_delay_max_secs: f64,
    pub xml_delay_min_secs: f64,
    pub xml_delay_max_secs: f64,
    pub detail_delay_min_secs: f64,
    pub detail_delay_max_secs: f64,
    pub detail_max_retries: usize,
    pub detail_base_backoff_secs: f64,
    pub long_pause_interval: u64,
    pub long_pause_min_secs: f64,
    pub long_pause_max_secs: f64,
    pub download_concurrency: usize,
    pub download_max_attempts: usize,
    pub query_max_retries: usize,
    pub max_pages_per_chunk: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            sync_delay_min_secs: 2.5,
            sync_delay_max_secs: 4.0,
            xml_delay_min_secs: 2.0,
            xml_delay_max_secs: 4.0,
            detail_delay_min_secs: 1.3,
            detail_delay_max_secs: 2.8,
            detail_max_retries: 3,
            detail_base_backoff_secs: 2.0,
            long_pause_interval: 20,
            long_pause_min_secs: 15.0,
            long_pause_max_secs: 30.0,
            download_concurrency: 2,
            download_max_attempts: 4,
            query_max_retries: 3,
            max_pages_per_chunk: 500,
        }
    }
}

/// Cấu hình một nguồn đồng bộ trong 5 nguồn chuẩn của SYNC_SOURCES
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSourceConfig {
    pub config_key: String,
    pub api_url: String,
    pub direction: InvoiceDirection,
    pub category: InvoiceCategory,
    pub label: String,
    pub rsql_param: String,
    pub invoice_detail: i32,
    pub max_days: i64,
    pub page_size: u32,
    pub requires_captcha: bool,
}

/// Trả về đầy đủ 5 nguồn truy vấn hóa đơn khớp 100% SYNC_SOURCES của nhị phân gốc
pub fn build_default_sync_sources(ep: &GdtEndpointsConfig) -> Vec<SyncSourceConfig> {
    vec![
        SyncSourceConfig {
            config_key: "tax_api_sold".to_string(),
            api_url: ep.sold_standard.clone(),
            direction: InvoiceDirection::Sold,
            category: InvoiceCategory::StandardCoded,
            label: "Hóa đơn điện tử (Bán ra - GTGT & Bán hàng có mã/không mã)".to_string(),
            rsql_param: String::new(),
            invoice_detail: 21,
            max_days: 31,
            page_size: 50,
            requires_captcha: false,
        },
        SyncSourceConfig {
            config_key: "tax_api_sold_sco".to_string(),
            api_url: ep.sold_sco.clone(),
            direction: InvoiceDirection::Sold,
            category: InvoiceCategory::PosCashRegister,
            label: "Hóa đơn có mã khởi tạo từ máy tính tiền (Bán ra)".to_string(),
            rsql_param: String::new(),
            invoice_detail: 22,
            max_days: 10,
            page_size: 15,
            requires_captcha: true,
        },
        SyncSourceConfig {
            config_key: "tax_api_purchase_ttxly_5".to_string(),
            api_url: ep.purchase_standard.clone(),
            direction: InvoiceDirection::Purchase,
            category: InvoiceCategory::StandardCoded,
            label: "Hóa đơn điện tử - Đã cấp mã (Mua vào - GTGT & Bán hàng)".to_string(),
            rsql_param: "ttxly==5".to_string(),
            invoice_detail: 11,
            max_days: 31,
            page_size: 50,
            requires_captcha: false,
        },
        SyncSourceConfig {
            config_key: "tax_api_purchase_ttxly_6".to_string(),
            api_url: ep.purchase_standard.clone(),
            direction: InvoiceDirection::Purchase,
            category: InvoiceCategory::StandardUncoded,
            label: "Hóa đơn điện tử - Đã nhận không mã (Mua vào - GTGT & Bán hàng)".to_string(),
            rsql_param: "ttxly==6".to_string(),
            invoice_detail: 12,
            max_days: 31,
            page_size: 50,
            requires_captcha: false,
        },
        SyncSourceConfig {
            config_key: "tax_api_purchase_sco_ttxly_8".to_string(),
            api_url: ep.purchase_sco.clone(),
            direction: InvoiceDirection::Purchase,
            category: InvoiceCategory::PosCashRegister,
            label: "Hóa đơn có mã khởi tạo từ máy tính tiền - Đã nhận mã (Mua vào)".to_string(),
            rsql_param: "ttxly==8".to_string(),
            invoice_detail: 16,
            max_days: 10,
            page_size: 15,
            requires_captcha: true,
        },
    ]
}

/// Phản hồi thô từ GET /api/captcha
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtCaptchaApiResponse {
    #[serde(rename = "key")]
    pub key: String,
    #[serde(rename = "content")]
    pub content: String,
}

/// Kết quả Captcha đã chuẩn hóa gửi về Frontend để hiển thị cho người dùng nhập mã
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptchaChallenge {
    pub ckey: String,
    pub is_svg: bool,
    pub raw_content: String,
    /// Data URL sẵn sàng gắn trực tiếp vào `<img src="...">` trên giao diện web
    pub data_url: String,
    pub image_bytes: Vec<u8>,
}

/// Payload đăng nhập gửi lên POST /api/security-taxpayer/authenticate
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtLoginRequest {
    #[serde(rename = "username")]
    pub username: String,
    #[serde(rename = "password")]
    pub password: String,
    #[serde(rename = "cvalue")]
    pub cvalue: String,
    #[serde(rename = "ckey")]
    pub ckey: String,
}

/// Phản hồi từ POST /api/security-taxpayer/authenticate
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtLoginResponse {
    #[serde(rename = "token")]
    pub token: Option<String>,
    #[serde(rename = "message")]
    pub message: Option<String>,
}

/// Kết quả đăng nhập trả về cho Frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResult {
    pub username: String,
    pub token: String,
    pub session_primed: bool,
}

/// Trạng thái phiên làm việc của một MST
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStatus {
    pub username: String,
    pub is_logged_in: bool,
    pub is_valid_remote: bool,
    pub is_primed: bool,
}

/// Hồ sơ người nộp thuế từ GET /api/security-taxpayer/profile
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxpayerProfile {
    #[serde(rename = "mst")]
    pub mst: Option<String>,
    #[serde(rename = "ten")]
    pub ten: Option<String>,
    #[serde(rename = "dchi")]
    pub dchi: Option<String>,
    #[serde(rename = "dctdtu")]
    pub dctdtu: Option<String>,
    #[serde(rename = "sdthoai")]
    pub sdthoai: Option<String>,
    #[serde(rename = "cqt")]
    pub cqt: Option<String>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// Phản hồi chuẩn của API truy vấn danh sách hóa đơn (sold / purchase / sco-query)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtInvoiceListResponse {
    #[serde(rename = "total")]
    pub total: i64,
    #[serde(rename = "state")]
    pub state: Option<String>,
    #[serde(rename = "datas")]
    pub datas: Vec<GdtInvoiceDto>,
}

/// Phản hồi lỗi / mã trạng thái kiểm tra hồ sơ gốc hoặc detail resultCode
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtErrorOrStatusResponse {
    #[serde(rename = "message")]
    pub message: Option<String>,
    #[serde(rename = "resultCode")]
    pub result_code: Option<i32>,
}

/// Cấu trúc đầy đủ một hóa đơn trả về từ API danh sách (datas[]) và API chi tiết (detail)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtInvoiceDto {
    #[serde(rename = "id")]
    pub id: Option<String>,
    #[serde(rename = "nbmst")]
    pub nbmst: Option<String>,
    #[serde(rename = "khmshdon")]
    pub khmshdon: Option<Value>,
    #[serde(rename = "khhdon")]
    pub khhdon: Option<String>,
    #[serde(rename = "shdon")]
    pub shdon: Option<Value>,
    #[serde(rename = "cqt")]
    pub cqt: Option<String>,
    #[serde(rename = "dvtte")]
    pub dvtte: Option<String>,
    #[serde(rename = "hdon")]
    pub hdon: Option<String>,
    #[serde(rename = "hsgcma")]
    pub hsgcma: Option<String>,
    #[serde(rename = "hsgoc")]
    pub hsgoc: Option<String>,
    #[serde(rename = "hthdon")]
    pub hthdon: Option<Value>,
    #[serde(rename = "htttoan")]
    pub htttoan: Option<Value>,
    #[serde(rename = "idtbao")]
    pub idtbao: Option<String>,
    #[serde(rename = "mhdon")]
    pub mhdon: Option<String>,
    #[serde(rename = "mtdiep")]
    pub mtdiep: Option<String>,
    #[serde(rename = "mtdtchieu")]
    pub mtdtchieu: Option<String>,
    #[serde(rename = "nbdchi")]
    pub nbdchi: Option<String>,
    #[serde(rename = "nbsdthoai")]
    pub nbsdthoai: Option<String>,
    #[serde(rename = "nbdctdtu")]
    pub nbdctdtu: Option<String>,
    #[serde(rename = "nbstkhoan")]
    pub nbstkhoan: Option<String>,
    #[serde(rename = "nbten")]
    pub nbten: Option<String>,
    #[serde(rename = "nbtnban")]
    pub nbtnban: Option<String>,
    #[serde(rename = "nbtnhang")]
    pub nbtnhang: Option<String>,
    #[serde(rename = "ncma")]
    pub ncma: Option<String>,
    #[serde(rename = "ncnhat")]
    pub ncnhat: Option<String>,
    #[serde(rename = "ngcnhat")]
    pub ngcnhat: Option<String>,
    #[serde(rename = "nky")]
    pub nky: Option<String>,
    #[serde(rename = "nmdchi")]
    pub nmdchi: Option<String>,
    #[serde(rename = "nmmst")]
    pub nmmst: Option<String>,
    #[serde(rename = "nmcccd")]
    pub nmcccd: Option<String>,
    #[serde(rename = "nmcmnd")]
    pub nmcmnd: Option<String>,
    #[serde(rename = "nmsdthoai")]
    pub nmsdthoai: Option<String>,
    #[serde(rename = "nmdctdtu")]
    pub nmdctdtu: Option<String>,
    #[serde(rename = "nmstkhoan")]
    pub nmstkhoan: Option<String>,
    #[serde(rename = "nmten")]
    pub nmten: Option<String>,
    #[serde(rename = "nmtnmua")]
    pub nmtnmua: Option<String>,
    #[serde(rename = "nmtnhang")]
    pub nmtnhang: Option<String>,
    #[serde(rename = "ntao")]
    pub ntao: Option<String>,
    #[serde(rename = "ntnhan")]
    pub ntnhan: Option<String>,
    #[serde(rename = "pban")]
    pub pban: Option<String>,
    #[serde(rename = "ptgui")]
    pub ptgui: Option<Value>,
    #[serde(rename = "tchat")]
    pub tchat: Option<Value>,
    #[serde(rename = "tdlap")]
    pub tdlap: Option<String>,
    #[serde(rename = "tgia")]
    pub tgia: Option<f64>,
    #[serde(rename = "tgtcthue")]
    pub tgtcthue: Option<f64>,
    #[serde(rename = "tgtthue")]
    pub tgtthue: Option<f64>,
    #[serde(rename = "tgtttbchu")]
    pub tgtttbchu: Option<String>,
    #[serde(rename = "tgtttbso")]
    pub tgtttbso: Option<f64>,
    #[serde(rename = "thdon")]
    pub thdon: Option<String>,
    #[serde(rename = "thlap")]
    pub thlap: Option<String>,
    #[serde(rename = "ttcktmai")]
    pub ttcktmai: Option<f64>,
    #[serde(rename = "ttxly")]
    pub ttxly: Option<i32>,
    #[serde(rename = "tthai")]
    pub tthai: Option<i32>,
    #[serde(rename = "tgtphi")]
    pub tgtphi: Option<f64>,
    #[serde(rename = "thtttoan")]
    pub thttoan: Option<String>,
    #[serde(rename = "msttcgp")]
    pub msttcgp: Option<String>,
    #[serde(rename = "cqtcks")]
    pub cqtcks: Option<Value>,
    #[serde(rename = "nbcks")]
    pub nbcks: Option<Value>,
    #[serde(rename = "kqcht")]
    pub kqcht: Option<Value>,
    #[serde(rename = "hdonLquans")]
    pub hdon_lquans: Option<Value>,
    #[serde(rename = "hdhhdvu")]
    pub hdhhdvu: Option<Vec<GdtInvoiceItemDto>>,
    #[serde(rename = "hdhdon")]
    pub hdhdon: Option<Vec<GdtInvoiceItemDto>>,
    #[serde(rename = "dshhdv")]
    pub dshhdv: Option<Vec<GdtInvoiceItemDto>>,
    #[serde(rename = "cchitiet")]
    pub cchitiet: Option<Vec<GdtInvoiceItemDto>>,
    #[serde(rename = "nbttkhac")]
    pub nbttkhac: Option<Vec<GdtExtraFieldDto>>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// Dòng hàng hóa dịch vụ trích xuất từ API detail
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtInvoiceItemDto {
    #[serde(rename = "ten")]
    pub ten: Option<String>,
    #[serde(rename = "thhdvu")]
    pub thhdvu: Option<String>,
    #[serde(rename = "thhhdvu")]
    pub thhhdvu: Option<String>,
    #[serde(rename = "dvtinh")]
    pub dvtinh: Option<String>,
    #[serde(rename = "sluong")]
    pub sluong: Option<Value>,
    #[serde(rename = "dgia")]
    pub dgia: Option<Value>,
    #[serde(rename = "thtien")]
    pub thtien: Option<Value>,
    #[serde(rename = "tthue")]
    pub tthue: Option<Value>,
    #[serde(rename = "tsuat")]
    pub tsuat: Option<Value>,
    #[serde(rename = "ltsuat")]
    pub ltsuat: Option<String>,
    #[serde(rename = "tchat")]
    pub tchat: Option<Value>,
    #[serde(rename = "mhhdvu")]
    pub mhhdvu: Option<String>,
    #[serde(rename = "mccqt")]
    pub mccqt: Option<String>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// Trường thông tin bổ sung trong `nbttkhac` (ví dụ `SoPhuongTien`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdtExtraFieldDto {
    #[serde(rename = "ttruong")]
    pub ttruong: Option<String>,
    #[serde(rename = "dlieu")]
    pub dlieu: Option<Value>,
}

/// Hóa đơn đã chuẩn hóa (kèm thông tin phân loại GTGT/Bán hàng/MTT & ngày giờ Việt Nam UTC+7)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedInvoice {
    pub invoice_key: String,
    pub direction: InvoiceDirection,
    pub source_config_key: String,
    pub invoice_detail: i32,
    pub is_sco: bool,
    pub khmshdon_int: Option<i32>,
    pub form_type_label: String,
    pub ttxly_label: String,
    pub tthai_label: String,
    /// Ngày lập định dạng DD/MM/YYYY theo múi giờ Việt Nam (UTC+7)
    pub invoice_date_vn: String,
    /// Ngày lập định dạng YYYY-MM-DD dùng để chia thư mục lưu trữ
    pub sharding_date: String,
    pub dto: GdtInvoiceDto,
}

/// Tham số truy vấn tổng hợp cho lệnh `gdt_query_invoices`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceQueryFilter {
    /// Mã số thuế tài khoản đang đăng nhập
    pub username: String,
    /// Ngày bắt đầu định dạng DD/MM/YYYY (ví dụ "01/01/2026")
    pub from_date: String,
    /// Ngày kết thúc định dạng DD/MM/YYYY (ví dụ "31/03/2026")
    pub to_date: String,
    /// Các chiều muốn quét (mặc định cả Purchase và Sold nếu bỏ trống)
    #[serde(default)]
    pub directions: Vec<InvoiceDirection>,
    /// Các nhóm hóa đơn muốn quét (mặc định cả 3: StandardCoded, StandardUncoded, PosCashRegister)
    #[serde(default)]
    pub categories: Vec<InvoiceCategory>,
    /// Tùy chọn lọc mẫu số: ví dụ `[1]` (chỉ GTGT), `[2]` (chỉ Bán hàng), rỗng = lấy tất cả
    #[serde(default)]
    pub khmshdon_filter: Vec<i32>,
    /// Tùy chọn lọc trạng thái hóa đơn `tthai` (`1..=6`), rỗng = lấy tất cả
    #[serde(default)]
    pub tthai_filter: Vec<i32>,
    /// Captcha `ckey` dành cho nguồn SCO (Máy tính tiền) khi `categories` có `PosCashRegister`
    pub sco_captcha_key: Option<String>,
    /// Captcha `cvalue` người dùng nhập dành cho nguồn SCO (Máy tính tiền)
    pub sco_captcha_value: Option<String>,
}

/// Lát ngày sau khi chia theo tháng (31 ngày) hoặc cửa sổ SCO (10 ngày) / Adaptive Split
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateChunk {
    pub from_date: String,
    pub to_date: String,
    pub days: i64,
}

/// Thống kê kết quả quét trên từng nguồn trong `SYNC_SOURCES`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceQueryStat {
    pub config_key: String,
    pub label: String,
    pub direction: InvoiceDirection,
    pub total_fetched: usize,
    pub chunks_processed: usize,
    pub chunk_sha256: String,
    pub skipped_reason: Option<String>,
}

/// Kết quả trả về của `gdt_query_invoices`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryAllResult {
    pub username: String,
    pub from_date: String,
    pub to_date: String,
    pub total_unique_invoices: usize,
    pub combined_sha256: String,
    pub source_stats: Vec<SourceQueryStat>,
    pub invoices: Vec<NormalizedInvoice>,
}

/// Bản ghi tối giản dùng để tính SHA-256 phát hiện thay đổi dữ liệu (khớp `_calculate_hash`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkHashRecord {
    #[serde(rename = "k")]
    pub invoice_key: String,
    #[serde(rename = "u")]
    pub ncnhat: String,
    #[serde(rename = "x")]
    pub ttxly: i32,
    #[serde(rename = "t")]
    pub tthai: i32,
    #[serde(rename = "f")]
    pub total_final: f64,
}

/// Tham số tải một hóa đơn gốc XML/ZIP
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadSingleRequest {
    pub username: String,
    pub invoice: NormalizedInvoice,
    /// Thư mục gốc lưu trữ (nếu bỏ trống sẽ dùng `app_root/runtime/downloads`)
    pub output_dir: Option<String>,
    #[serde(default)]
    pub storage_layout: StorageLayout,
    /// Bỏ qua nếu file `.xml` đã tồn tại hợp lệ trên ổ đĩa (Deduplication)
    #[serde(default = "default_true")]
    pub skip_existing: bool,
}

/// Tham số tải hàng loạt hóa đơn gốc XML/ZIP
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadBatchRequest {
    pub username: String,
    pub invoices: Vec<NormalizedInvoice>,
    pub output_dir: Option<String>,
    #[serde(default)]
    pub storage_layout: StorageLayout,
    #[serde(default = "default_true")]
    pub skip_existing: bool,
    /// Số luồng tải song song tối đa (nếu bỏ trống dùng cấu hình mặc định = 2)
    pub max_concurrency: Option<usize>,
}

fn default_true() -> bool {
    true
}

/// Kết quả tải và giải nén một hóa đơn
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadInvoiceResult {
    pub invoice_key: String,
    pub xml_status: XmlStatus,
    pub html_status: HtmlStatus,
    pub skipped_existing: bool,
    pub xml_path: Option<String>,
    pub html_path: Option<String>,
    pub pdf_path: Option<String>,
    pub error_message: Option<String>,
}

/// Tổng hợp kết quả tải hàng loạt
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadBatchSummary {
    pub total: usize,
    pub downloaded: usize,
    pub skipped: usize,
    pub no_record: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub results: Vec<DownloadInvoiceResult>,
}

/// Sự kiện tiến trình đồng bộ danh sách bắn về Frontend (`gdt://sync-progress`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncProgressEvent {
    pub username: String,
    pub source_key: String,
    pub source_label: String,
    pub chunk_from: String,
    pub chunk_to: String,
    pub page: u32,
    pub total_in_chunk: i64,
    pub accumulated_in_chunk: usize,
    pub message: String,
}

/// Sự kiện tiến trình tải XML bắn về Frontend (`gdt://download-progress`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgressEvent {
    pub username: String,
    pub completed: usize,
    pub total: usize,
    pub invoice_key: String,
    pub xml_status: XmlStatus,
    pub xml_path: Option<String>,
    pub error_message: Option<String>,
}

/// Sự kiện cảnh báo phiên hết hạn 401 (`gdt://session-expired`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionExpiredEvent {
    pub username: String,
    pub reason: String,
}

/// Sự kiện cảnh báo WAF/IP bị chặn liên tiếp HTTP 403 >= 3 lần (`gdt://server-blocked`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerBlockedEvent {
    pub username: String,
    pub consecutive_blocks: u32,
    pub message: String,
}

/// Lỗi chuẩn hóa của module GDT Downloader
#[derive(Debug, thiserror::Error)]
pub enum GdtError {
    #[error("HTTP_ERROR: {0}")]
    Http(#[from] reqwest::Error),
    #[error("CAPTCHA_MISMATCH: {0}")]
    CaptchaMismatch(String),
    #[error("UNAUTHORIZED: Phiên đăng nhập đã hết hạn hoặc chưa đăng nhập ({0})")]
    Unauthorized(String),
    #[error("WAF_BLOCKED: Cổng Thuế trả về phản hồi không phải JSON hợp lệ (WAF hoặc bảo trì)")]
    WafBlocked,
    #[error("RATE_LIMITED: Bị giới hạn tần suất (HTTP {0})")]
    RateLimited(u16),
    #[error("NO_PERMISSION: Không có quyền xem hóa đơn này")]
    NoPermission,
    #[error("INTEGRITY_ERROR: {0}")]
    IntegrityError(String),
    #[error("INVALID_XML: {0}")]
    InvalidXml(String),
    #[error("CANCELLED: Tác vụ đã bị hủy bởi người dùng")]
    Cancelled,
    #[error("IO_ERROR: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP_ERROR: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("INVALID_PARAM: {0}")]
    InvalidParam(String),
    #[error("API_ERROR: {0}")]
    Api(String),
}

impl From<GdtError> for String {
    fn from(err: GdtError) -> Self {
        err.to_string()
    }
}

/// Giải mã tên mẫu số hóa đơn `khmshdon`
pub fn form_type_label(khmshdon: Option<i32>) -> &'static str {
    match khmshdon {
        Some(1) => "Hóa đơn giá trị gia tăng",
        Some(2) => "Hóa đơn bán hàng",
        Some(3) => "Hóa đơn bán tài sản công",
        Some(4) => "Hóa đơn bán hàng dự trữ quốc gia",
        Some(5) => "Các loại hóa đơn khác",
        Some(6) => "Phiếu xuất kho kiêm vận chuyển nội bộ / Chứng từ",
        _ => "Không xác định",
    }
}

/// Giải mã mã trạng thái xử lý `ttxly` (khớp 100% `ttxly_map` trong nhị phân gốc)
pub fn ttxly_label(code: Option<i32>) -> &'static str {
    match code {
        Some(0) => "Cục Thuế đã nhận",
        Some(1) => "Đang tiến hành kiểm tra điều kiện cấp mã",
        Some(2) => "CQT từ chối hóa đơn theo từng lần phát sinh",
        Some(3) => "Hóa đơn đủ điều kiện cấp mã",
        Some(4) => "Hóa đơn không đủ điều kiện cấp mã",
        Some(5) => "Đã cấp mã hóa đơn",
        Some(6) => "Cục Thuế đã nhận không mã",
        Some(7) => "Đã kiểm tra định kỳ HĐĐT không có mã",
        Some(8) => "Cục Thuế đã nhận hóa đơn có mã khởi tạo từ máy tính tiền",
        _ => "Không xác định",
    }
}

/// Giải mã mã trạng thái hóa đơn `tthai` (khớp 100% `tthai_map` trong nhị phân gốc)
pub fn tthai_label(code: Option<i32>) -> &'static str {
    match code {
        Some(1) => "Hóa đơn mới",
        Some(2) => "Hóa đơn thay thế",
        Some(3) => "Hóa đơn điều chỉnh",
        Some(4) => "Hóa đơn đã bị thay thế",
        Some(5) => "Hóa đơn đã bị điều chỉnh",
        Some(6) => "Hóa đơn đã bị hủy",
        _ => "Không xác định",
    }
}

/// Tiện ích chuyển Value (String hoặc Number) về chuỗi sạch
pub fn value_to_string(v: &Option<Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Tiện ích chuyển Value (String hoặc Number) sang i32
pub fn value_to_i32(v: &Option<Value>) -> Option<i32> {
    match v {
        Some(Value::Number(n)) => n.as_i64().map(|x| x as i32),
        Some(Value::String(s)) => s.trim().parse::<i32>().ok(),
        _ => None,
    }
}

/// Sinh khóa định danh hóa đơn (khớp `TaxSyncService.map_api_invoices`)
pub fn build_invoice_key(inv: &GdtInvoiceDto) -> String {
    if let Some(ref id) = inv.id {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let khmshdon = value_to_string(&inv.khmshdon);
    let khhdon = inv.khhdon.as_deref().unwrap_or("").trim();
    let shdon = value_to_string(&inv.shdon);
    format!("{}-{}-{}", khmshdon, khhdon, shdon).replace('/', "")
}

/// Tự động nhận diện hóa đơn khởi tạo từ máy tính tiền (SCO / Nghị định 123)
pub fn detect_is_sco(
    explicit_sco: bool,
    khhdon: Option<&str>,
    khmshdon: Option<i32>,
    invoice_detail: i32,
) -> bool {
    if explicit_sco || matches!(invoice_detail, 14 | 15 | 16 | 22) {
        return true;
    }
    if khmshdon == Some(6) {
        return true;
    }
    if let Some(kh) = khhdon {
        let upper = kh.trim().to_uppercase();
        if upper.chars().count() >= 4 && upper.chars().nth(3) == Some('M') {
            return true;
        }
    }
    false
}
