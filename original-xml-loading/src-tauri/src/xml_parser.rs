use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use tauri::Window;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ParsedItem {
    pub stt: String,
    pub name: String,
    pub nature: String,
    pub nature_raw: String,
    pub unit: String,
    pub qty: f64,
    pub price: f64,
    pub amount: f64,
    pub tax_rate: String,
    pub tax_amount: f64,
    pub number: String,
    pub series: String,
    pub date: String,
    pub seller_name: String,
    pub seller_tax: String,
    pub buyer_name: String,
    pub buyer_tax: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ParsedInvoice {
    pub file_name: String,
    pub relative_path: String,
    pub full_path: String,
    pub root_folder: String,
    pub unique_key: String,
    pub lookup_url: String,
    pub lookup_code: String,
    pub series: String,
    pub number: String,
    pub date: String,
    pub seller_tax: String,
    pub seller_name: String,
    pub seller_address: String,
    pub buyer_tax: String,
    pub buyer_name: String,
    pub buyer_address: String,
    pub mccqt: String,
    pub payment_method: String,
    pub invoice_type_name: String,
    pub process_status: String,
    pub total_before_tax: f64,
    pub tax_amount: f64,
    pub total_amount: f64,
    pub items: Vec<ParsedItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ParsedErrorFile {
    pub file_name: String,
    pub relative_path: String,
    pub root_folder: String,
    pub full_path: String,
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ParsedDuplicateFile {
    pub file_name: String,
    pub relative_path: String,
    pub full_path: String,
    pub reason: String,
    pub unique_key: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BatchParseSummary {
    pub invoices: Vec<ParsedInvoice>,
    pub duplicates: Vec<ParsedDuplicateFile>,
    pub errors: Vec<ParsedErrorFile>,
    pub total_scanned: usize,
    pub skipped_existing: usize,
    pub root_folders: Vec<String>,
    pub elapsed_ms: u64,
    pub threads_used: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct XmlImportProgressPayload {
    pub processed: usize,
    pub total: usize,
    pub phase: String,
}

#[derive(Clone, Debug)]
pub struct XmlCandidate {
    pub path: PathBuf,
    pub file_name: String,
    pub relative_path: String,
    pub full_path: String,
    pub root_folder: String,
}

#[derive(Clone, Debug, Default)]
struct PrioritizedField {
    value: String,
    rank: Option<usize>,
}

impl PrioritizedField {
    fn set_if_better(&mut self, rank: usize, val: &str) {
        let trimmed = val.trim();
        if trimmed.is_empty() {
            return;
        }
        match self.rank {
            None => {
                self.value = trimmed.to_string();
                self.rank = Some(rank);
            }
            Some(cur) if rank < cur => {
                self.value = trimmed.to_string();
                self.rank = Some(rank);
            }
            _ => {}
        }
    }

    fn into_string(self) -> String {
        self.value
    }

    fn as_str(&self) -> &str {
        &self.value
    }
}

pub fn read_xml_file_content(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Lỗi đọc file: {}", e))?;
    Ok(decode_xml_bytes(&bytes))
}

pub fn decode_xml_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn normalize_path_str(raw: &str) -> String {
    raw.trim().replace('/', "\\").to_lowercase()
}

pub fn collect_xml_candidates_from_dir(root_dir: &Path, out: &mut Vec<XmlCandidate>) {
    if !root_dir.is_dir() {
        return;
    }
    let root_folder_str = root_dir.to_string_lossy().replace('/', "\\");
    let root_parent = root_dir.parent().unwrap_or(root_dir);
    let mut stack = vec![root_dir.to_path_buf()];

    while let Some(current_dir) = stack.pop() {
        let entries = match fs::read_dir(&current_dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                subdirs.push(path);
            } else if path.is_file() {
                let is_xml = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("xml"))
                    .unwrap_or(false);
                if is_xml {
                    let file_name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("hoadon.xml")
                        .to_string();
                    let rel_path = path
                        .strip_prefix(root_parent)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    let full_path = path.to_string_lossy().replace('/', "\\");
                    out.push(XmlCandidate {
                        path,
                        file_name,
                        relative_path: rel_path,
                        full_path,
                        root_folder: root_folder_str.clone(),
                    });
                }
            }
        }
        for sub in subdirs.into_iter().rev() {
            stack.push(sub);
        }
    }
}

pub fn build_candidates_from_paths(paths: &[String]) -> (Vec<XmlCandidate>, Vec<String>) {
    let mut candidates = Vec::new();
    let mut root_folders = Vec::new();
    let mut seen_roots = HashSet::new();

    for p_str in paths {
        let trimmed = p_str.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = PathBuf::from(trimmed);
        if path.is_dir() {
            let root_norm = path.to_string_lossy().replace('/', "\\");
            let root_key = root_norm.to_lowercase();
            if seen_roots.insert(root_key) {
                root_folders.push(root_norm);
            }
            collect_xml_candidates_from_dir(&path, &mut candidates);
        } else if path.is_file() {
            let is_xml = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("xml"))
                .unwrap_or(false);
            if is_xml {
                let file_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("hoadon.xml")
                    .to_string();
                let root_folder = path
                    .parent()
                    .map(|p| p.to_string_lossy().replace('/', "\\"))
                    .unwrap_or_default();
                if !root_folder.is_empty() {
                    let rk = root_folder.to_lowercase();
                    if seen_roots.insert(rk) {
                        root_folders.push(root_folder.clone());
                    }
                }
                let full_path = path.to_string_lossy().replace('/', "\\");
                candidates.push(XmlCandidate {
                    path,
                    file_name: file_name.clone(),
                    relative_path: file_name,
                    full_path,
                    root_folder,
                });
            }
        }
    }

    (candidates, root_folders)
}

fn local_lower_name(raw: &[u8]) -> String {
    let local = match raw.iter().rposition(|&b| b == b':') {
        Some(idx) => &raw[idx + 1..],
        None => raw,
    };
    String::from_utf8_lossy(local).to_ascii_lowercase()
}

fn decode_entities_fallback(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = s
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");

    if out.contains("&#") {
        let mut decoded = String::with_capacity(out.len());
        let bytes = out.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'&' && i + 2 < bytes.len() && bytes[i + 1] == b'#' {
                if let Some(semi_rel) = out[i + 2..].find(';') {
                    if semi_rel <= 10 {
                        let num_str = &out[i + 2..i + 2 + semi_rel];
                        let parsed_cp = if let Some(hex) = num_str.strip_prefix('x').or_else(|| num_str.strip_prefix('X')) {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            num_str.parse::<u32>().ok()
                        };
                        if let Some(cp) = parsed_cp.and_then(char::from_u32) {
                            decoded.push(cp);
                            i += 2 + semi_rel + 1;
                            continue;
                        }
                    }
                }
            }
            if let Some(ch) = out[i..].chars().next() {
                decoded.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        out = decoded;
    }
    out
}

pub fn clean_number_fast(val: &str) -> f64 {
    let mut s: String = val.chars().filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() {
        return 0.0;
    }
    if s.contains(',') && s.contains('.') {
        let first_dot = s.find('.').unwrap_or(usize::MAX);
        let first_comma = s.find(',').unwrap_or(usize::MAX);
        if first_dot < first_comma {
            s = s.replace('.', "").replace(',', ".");
        } else {
            s = s.replace(',', "");
        }
    } else if s.contains(',') {
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() == 2 && parts[1].len() <= 3 {
            s = s.replace(',', ".");
        } else {
            s = s.replace(',', "");
        }
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(0.0)
}

fn find_rank(tag: &str, list: &[&str]) -> Option<usize> {
    list.iter().position(|&t| t == tag)
}

fn is_nban_tag(tag: &str) -> bool {
    matches!(tag, "nban" | "seller" | "sellerinfo")
}

fn is_nmua_tag(tag: &str) -> bool {
    matches!(tag, "nmua" | "buyer" | "buyerinfo")
}

fn is_ttoan_tag(tag: &str) -> bool {
    matches!(tag, "ttoan" | "tonghop" | "payment" | "total")
}

fn is_hhdvu_tag(tag: &str) -> bool {
    matches!(tag, "hhdvu" | "item" | "invoiceitem")
}

fn is_ttin_tag(tag: &str) -> bool {
    tag == "ttin"
}

#[derive(Default)]
struct RawItemBuilder {
    stt: PrioritizedField,
    name: PrioritizedField,
    tax_rate: PrioritizedField,
    amount: PrioritizedField,
    qty: PrioritizedField,
    price: PrioritizedField,
    tax_amount: PrioritizedField,
    nature_raw: PrioritizedField,
    unit: PrioritizedField,
}

pub fn parse_xml_invoice(
    xml_str: &str,
    relative_path: &str,
    original_file_name: &str,
    root_folder_name: &str,
    full_path: &str,
) -> Result<ParsedInvoice, String> {
    let file_name = if !original_file_name.is_empty() {
        original_file_name.to_string()
    } else {
        relative_path
            .rsplit(|c| c == '/' || c == '\\')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("hoadon.xml")
            .to_string()
    };
    let rel_path = if !relative_path.is_empty() {
        relative_path.to_string()
    } else {
        file_name.clone()
    };
    let resolved_root_folder = if !root_folder_name.is_empty() {
        root_folder_name.to_string()
    } else if let Some(idx) = rel_path.find('/') {
        rel_path[..idx].to_string()
    } else {
        "ThuMucHoaDon".to_string()
    };

    let mut reader = Reader::from_str(xml_str);
    reader.config_mut().check_end_names = false;
    reader.config_mut().trim_text(false);

    let mut seller_tax = PrioritizedField::default();
    let mut seller_name = PrioritizedField::default();
    let mut seller_address = PrioritizedField::default();

    let mut buyer_tax = PrioritizedField::default();
    let mut buyer_name = PrioritizedField::default();
    let mut buyer_address = PrioritizedField::default();

    let mut series = PrioritizedField::default();
    let mut number = PrioritizedField::default();
    let mut date = PrioritizedField::default();
    let mut mccqt = PrioritizedField::default();
    let mut invoice_type_name = PrioritizedField::default();

    let mut lookup_url = PrioritizedField::default();
    let mut lookup_code = PrioritizedField::default();

    let mut ttoan_total_amount = PrioritizedField::default();
    let mut global_total_amount = PrioritizedField::default();
    let mut ttoan_before_tax = PrioritizedField::default();
    let mut global_before_tax = PrioritizedField::default();
    let mut ttoan_tax_amount = PrioritizedField::default();
    let mut global_tax_amount = PrioritizedField::default();
    let mut ttoan_payment_method = PrioritizedField::default();
    let mut global_payment_method = PrioritizedField::default();

    let mut ttin_ttruong = String::new();
    let mut ttin_dlieu = String::new();
    let mut ttin_url_fallback = String::new();
    let mut ttin_code_fallback = String::new();

    let mut raw_items: Vec<RawItemBuilder> = Vec::new();
    let mut current_item: Option<RawItemBuilder> = None;

    let mut tag_stack: Vec<String> = Vec::with_capacity(16);
    let mut text_stack: Vec<String> = Vec::with_capacity(16);

    let mut nban_depth: usize = 0;
    let mut nmua_depth: usize = 0;
    let mut ttoan_depth: usize = 0;
    let mut hhdvu_depth: usize = 0;
    let mut ttin_depth: usize = 0;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = local_lower_name(e.name().as_ref());
                if is_nban_tag(&tag) {
                    nban_depth += 1;
                } else if is_nmua_tag(&tag) {
                    nmua_depth += 1;
                } else if is_ttoan_tag(&tag) {
                    ttoan_depth += 1;
                } else if is_hhdvu_tag(&tag) {
                    hhdvu_depth += 1;
                    if hhdvu_depth == 1 {
                        current_item = Some(RawItemBuilder::default());
                    }
                } else if is_ttin_tag(&tag) {
                    ttin_depth += 1;
                    if ttin_depth == 1 {
                        ttin_ttruong.clear();
                        ttin_dlieu.clear();
                    }
                }
                tag_stack.push(tag);
                text_stack.push(String::new());
            }
            Ok(Event::Text(e)) => {
                if let Some(buf) = text_stack.last_mut() {
                    let decoded = match e.unescape() {
                        Ok(cow) => cow.into_owned(),
                        Err(_) => decode_entities_fallback(&String::from_utf8_lossy(e.as_ref())),
                    };
                    buf.push_str(&decoded);
                }
            }
            Ok(Event::CData(e)) => {
                if let Some(buf) = text_stack.last_mut() {
                    buf.push_str(&String::from_utf8_lossy(e.as_ref()));
                }
            }
            Ok(Event::End(_)) => {
                let Some(tag) = tag_stack.pop() else {
                    continue;
                };
                let raw_val = text_stack.pop().unwrap_or_default();
                let val = raw_val.trim();

                if !val.is_empty() {
                    if ttin_depth > 0 && !is_ttin_tag(&tag) {
                        if tag == "ttruong" && ttin_ttruong.is_empty() {
                            ttin_ttruong = val.to_ascii_lowercase();
                        } else if tag == "dlieu" && ttin_dlieu.is_empty() {
                            ttin_dlieu = val.to_string();
                        }
                    }

                    if hhdvu_depth > 0 && ttin_depth == 0 {
                        if let Some(item) = current_item.as_mut() {
                            if let Some(r) = find_rank(&tag, &["stt", "sothutu", "linenumber", "itemno"]) {
                                item.stt.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["thhdvu", "itemname", "ten"]) {
                                item.name.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["tsuat", "taxrate"]) {
                                item.tax_rate.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["thtien", "amount"]) {
                                item.amount.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["sluong", "quantity"]) {
                                item.qty.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["dgia", "unitprice"]) {
                                item.price.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["tienthue", "taxamount", "tthue"]) {
                                item.tax_amount.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["tchat", "nature", "itemtype"]) {
                                item.nature_raw.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["dvtinh", "unitname"]) {
                                item.unit.set_if_better(r, val);
                            }
                        }
                    } else if hhdvu_depth == 0 {
                        if nban_depth > 0 {
                            if let Some(r) = find_rank(&tag, &["mst", "taxcode"]) {
                                seller_tax.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["ten", "name", "sellername"]) {
                                seller_name.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["dchi", "address", "diachi"]) {
                                seller_address.set_if_better(r, val);
                            }
                        }
                        if nmua_depth > 0 {
                            if let Some(r) = find_rank(&tag, &["mst", "taxcode"]) {
                                buyer_tax.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["ten", "name", "buyername"]) {
                                buyer_name.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["dchi", "address", "diachi"]) {
                                buyer_address.set_if_better(r, val);
                            }
                        }
                        if ttin_depth == 0 {
                            if let Some(r) = find_rank(&tag, &["khhdon", "invoiceseries", "khmshdon"]) {
                                series.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["shdon", "invoicenumber", "sohdon"]) {
                                number.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["nlap", "issuedate", "invoicedate", "ngaylap"]) {
                                date.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["mccqt", "macqt", "mdcqthue"]) {
                                mccqt.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, &["thdon", "invoicename", "tenhdon"]) {
                                invoice_type_name.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(
                                &tag,
                                &[
                                    "urltracuu",
                                    "linktracuu",
                                    "trangtracuu",
                                    "trcuu",
                                    "trangthuvien",
                                    "url",
                                ],
                            ) {
                                lookup_url.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(
                                &tag,
                                &[
                                    "matracuu",
                                    "mtcuu",
                                    "mabaomat",
                                    "masobimat",
                                    "secretcode",
                                    "macqt",
                                    "mdcqthue",
                                ],
                            ) {
                                lookup_code.set_if_better(r, val);
                            }
                        }

                        const TOTAL_AMT_TAGS: &[&str] = &[
                            "tgtttoan",
                            "totalamount",
                            "tttoan",
                            "tongtienthanhtoan",
                            "sotienthanhtoan",
                            "sotienbangso",
                        ];
                        const BEFORE_TAX_TAGS: &[&str] = &[
                            "tgtcthue",
                            "totalbeforetax",
                            "tgthtien",
                            "tgtthtien",
                            "thtien",
                            "tongtienchuathue",
                        ];
                        const TAX_AMT_TAGS: &[&str] = &[
                            "tgtthue",
                            "taxamount",
                            "tienthue",
                            "tongtienthue",
                        ];
                        const PAYMENT_TAGS: &[&str] = &["httt", "paymentmethod", "hthuctt"];

                        if ttoan_depth > 0 {
                            if let Some(r) = find_rank(&tag, TOTAL_AMT_TAGS) {
                                ttoan_total_amount.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, BEFORE_TAX_TAGS) {
                                ttoan_before_tax.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, TAX_AMT_TAGS) {
                                ttoan_tax_amount.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, PAYMENT_TAGS) {
                                ttoan_payment_method.set_if_better(r, val);
                            }
                        } else if ttin_depth == 0 {
                            if let Some(r) = find_rank(&tag, TOTAL_AMT_TAGS) {
                                global_total_amount.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, BEFORE_TAX_TAGS) {
                                global_before_tax.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, TAX_AMT_TAGS) {
                                global_tax_amount.set_if_better(r, val);
                            }
                            if let Some(r) = find_rank(&tag, PAYMENT_TAGS) {
                                global_payment_method.set_if_better(r, val);
                            }
                        }
                    }
                }

                if is_nban_tag(&tag) {
                    nban_depth = nban_depth.saturating_sub(1);
                } else if is_nmua_tag(&tag) {
                    nmua_depth = nmua_depth.saturating_sub(1);
                } else if is_ttoan_tag(&tag) {
                    ttoan_depth = ttoan_depth.saturating_sub(1);
                } else if is_hhdvu_tag(&tag) {
                    hhdvu_depth = hhdvu_depth.saturating_sub(1);
                    if hhdvu_depth == 0 {
                        if let Some(item) = current_item.take() {
                            raw_items.push(item);
                        }
                    }
                } else if is_ttin_tag(&tag) {
                    ttin_depth = ttin_depth.saturating_sub(1);
                    if ttin_depth == 0 && !ttin_ttruong.is_empty() && !ttin_dlieu.is_empty() {
                        if ttin_url_fallback.is_empty()
                            && (ttin_ttruong.contains("url")
                                || ttin_ttruong.contains("tracuu")
                                || ttin_ttruong.contains("link")
                                || ttin_ttruong.contains("website"))
                            && (ttin_dlieu.starts_with("http")
                                || ttin_dlieu.contains(".vn")
                                || ttin_dlieu.contains(".com"))
                        {
                            ttin_url_fallback = ttin_dlieu.clone();
                        }
                        if ttin_code_fallback.is_empty()
                            && (ttin_ttruong.contains("matracuu")
                                || ttin_ttruong.contains("mabaomat")
                                || ttin_ttruong.contains("secret")
                                || ttin_ttruong == "mtcuu")
                        {
                            ttin_code_fallback = ttin_dlieu.clone();
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                // Only abort if we haven't extracted any invoice identity yet
                if number.as_str().is_empty()
                    && seller_tax.as_str().is_empty()
                    && seller_name.as_str().is_empty()
                {
                    return Err(format!("Lỗi cấu trúc XML: {}", e));
                }
                break;
            }
            _ => {}
        }
    }

    let seller_tax_s = seller_tax.into_string();
    let series_s = series.into_string();
    let number_s = number.into_string();
    let seller_name_s = seller_name.into_string();

    if number_s.is_empty() && seller_tax_s.is_empty() && seller_name_s.is_empty() {
        return Err("Không tìm thấy thông tin hóa đơn chuẩn (Thiếu Số HĐ hoặc MST).".to_string());
    }

    let seller_address_s = seller_address.into_string();
    let buyer_tax_s = buyer_tax.into_string();
    let buyer_name_s = buyer_name.into_string();
    let buyer_address_s = buyer_address.into_string();
    let date_s = date.into_string();
    let mccqt_s = mccqt.into_string();

    let mut lookup_url_s = lookup_url.into_string();
    if lookup_url_s.is_empty() {
        lookup_url_s = ttin_url_fallback;
    }
    if !lookup_url_s.is_empty() && !lookup_url_s.starts_with("http") {
        lookup_url_s = format!("https://{}", lookup_url_s);
    }

    let mut lookup_code_s = lookup_code.into_string();
    if lookup_code_s.is_empty() {
        lookup_code_s = ttin_code_fallback;
    }

    let total_amount_str = if !ttoan_total_amount.as_str().is_empty() {
        ttoan_total_amount.as_str()
    } else {
        global_total_amount.as_str()
    };
    let mut total_amount = clean_number_fast(total_amount_str);

    let before_tax_str = if !ttoan_before_tax.as_str().is_empty() {
        ttoan_before_tax.as_str()
    } else {
        global_before_tax.as_str()
    };
    let mut total_before_tax = clean_number_fast(before_tax_str);

    let tax_amount_str = if !ttoan_tax_amount.as_str().is_empty() {
        ttoan_tax_amount.as_str()
    } else {
        global_tax_amount.as_str()
    };
    let mut tax_amount = clean_number_fast(tax_amount_str);

    if total_amount <= 0.0 && (total_before_tax > 0.0 || tax_amount > 0.0) {
        total_amount = total_before_tax + tax_amount;
    }

    let payment_method_s = if !ttoan_payment_method.as_str().is_empty() {
        ttoan_payment_method.into_string()
    } else if !global_payment_method.as_str().is_empty() {
        global_payment_method.into_string()
    } else {
        "TM/CK".to_string()
    };

    let mut invoice_type_name_s = invoice_type_name.into_string();
    if invoice_type_name_s.is_empty() {
        if series_s.starts_with('1') {
            invoice_type_name_s = "Hóa đơn giá trị gia tăng (1C...)".to_string();
        } else if series_s.starts_with('2') {
            invoice_type_name_s = "Hóa đơn bán hàng (2C...)".to_string();
        } else if series_s.starts_with('M') {
            invoice_type_name_s = "Hóa đơn khởi tạo từ máy tính tiền (NĐ 123)".to_string();
        } else {
            invoice_type_name_s = "Hóa đơn giá trị gia tăng".to_string();
        }
    }

    let process_status = if series_s.starts_with('M') {
        "Hóa đơn khởi tạo từ máy tính tiền".to_string()
    } else if !mccqt_s.is_empty() {
        "Đã cấp mã CQT (Hợp lệ)".to_string()
    } else if series_s.contains('K') {
        "Hóa đơn không có mã của CQT".to_string()
    } else {
        "Đã tiếp nhận vào hệ thống CQT".to_string()
    };

    let mut items = Vec::with_capacity(raw_items.len());
    for raw_item in raw_items {
        let name = raw_item.name.into_string();
        if name.is_empty() {
            continue;
        }
        let tax_rate_str = raw_item.tax_rate.into_string();
        let amount = clean_number_fast(raw_item.amount.as_str());
        let qty = clean_number_fast(raw_item.qty.as_str());
        let mut price = clean_number_fast(raw_item.price.as_str());
        if price <= 0.0 && qty > 0.0 && amount > 0.0 {
            price = (amount / qty).round();
        }

        let mut calculated_tax_amount = clean_number_fast(raw_item.tax_amount.as_str());
        let tax_upper = tax_rate_str.to_uppercase();
        if !tax_rate_str.is_empty() && tax_upper != "KCT" && tax_upper != "KKKNT" {
            let digits: String = tax_rate_str
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(parsed_rate) = digits.parse::<f64>() {
                if calculated_tax_amount <= 0.0 {
                    calculated_tax_amount = (amount * (parsed_rate / 100.0)).round();
                }
            }
        }

        let raw_nature = {
            let s = raw_item.nature_raw.into_string();
            if s.is_empty() { "1".to_string() } else { s }
        };
        let lower_nature = raw_nature.to_lowercase();
        let nature = if raw_nature == "1" || lower_nature.contains("hàng") {
            "Hàng hóa, dịch vụ".to_string()
        } else if raw_nature == "2" || lower_nature.contains("khuyến") {
            "Khuyến mại".to_string()
        } else if raw_nature == "3" || lower_nature.contains("chiết") {
            "Chiết khấu".to_string()
        } else if raw_nature == "4" || lower_nature.contains("ghi chú") || lower_nature.contains("diễn giải") {
            "Ghi chú/Diễn giải".to_string()
        } else {
            raw_nature.clone()
        };

        let unit = {
            let u = raw_item.unit.into_string();
            if u.is_empty() { "Cái".to_string() } else { u }
        };

        let stt_val = {
            let s = raw_item.stt.into_string();
            if s.is_empty() {
                (items.len() + 1).to_string()
            } else {
                s
            }
        };

        let final_qty = if qty != 0.0 { qty } else { 1.0 };
        let final_amount = if amount != 0.0 { amount } else { final_qty * price };

        items.push(ParsedItem {
            stt: stt_val,
            name,
            nature,
            nature_raw: raw_nature,
            unit,
            qty: final_qty,
            price,
            amount: final_amount,
            tax_rate: tax_rate_str,
            tax_amount: calculated_tax_amount,
            number: number_s.clone(),
            series: series_s.clone(),
            date: date_s.clone(),
            seller_name: seller_name_s.clone(),
            seller_tax: seller_tax_s.clone(),
            buyer_name: buyer_name_s.clone(),
            buyer_tax: buyer_tax_s.clone(),
        });
    }

    if total_amount <= 0.0 && !items.is_empty() {
        let items_before_tax: f64 = items.iter().map(|it| it.amount).sum();
        let items_tax: f64 = items.iter().map(|it| it.tax_amount).sum();
        if items_before_tax > 0.0 {
            if total_before_tax <= 0.0 {
                total_before_tax = items_before_tax;
            }
            if tax_amount <= 0.0 {
                tax_amount = items_tax;
            }
            total_amount = total_before_tax + tax_amount;
        }
    }

    let stripped_num = number_s
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
    let norm_num = stripped_num.trim_start_matches('0');
    let norm_num_final = if norm_num.is_empty() { "0" } else { norm_num };
    let st_key = if seller_tax_s.is_empty() {
        "UNKNOWN"
    } else {
        seller_tax_s.as_str()
    };
    let ser_key = if series_s.is_empty() {
        "NOSERIES"
    } else {
        series_s.as_str()
    };
    let unique_key = format!("{}_{}_{}", st_key, ser_key, norm_num_final);

    Ok(ParsedInvoice {
        file_name,
        relative_path: rel_path,
        full_path: full_path.to_string(),
        root_folder: resolved_root_folder,
        unique_key,
        lookup_url: lookup_url_s,
        lookup_code: lookup_code_s,
        series: series_s,
        number: number_s,
        date: date_s,
        seller_tax: seller_tax_s,
        seller_name: seller_name_s,
        seller_address: seller_address_s,
        buyer_tax: buyer_tax_s,
        buyer_name: buyer_name_s,
        buyer_address: buyer_address_s,
        mccqt: mccqt_s,
        payment_method: payment_method_s,
        invoice_type_name: invoice_type_name_s,
        process_status,
        total_before_tax,
        tax_amount,
        total_amount,
        items,
    })
}

enum WorkerOutcome {
    Invoice(ParsedInvoice),
    Error(ParsedErrorFile),
}

pub fn parse_xml_inputs_parallel(
    candidates: Vec<XmlCandidate>,
    root_folders: Vec<String>,
    existing_keys: &[String],
    existing_paths: &[String],
    skip_existing_paths: bool,
    sync_mode: bool,
    window: Option<&Window>,
) -> BatchParseSummary {
    let start = Instant::now();
    let total_found = candidates.len();

    let mut skipped_existing = 0usize;
    let to_parse: Vec<XmlCandidate> = if skip_existing_paths && !existing_paths.is_empty() {
        let existing_path_set: HashSet<String> = existing_paths
            .iter()
            .map(|p| normalize_path_str(p))
            .filter(|p| !p.is_empty())
            .collect();
        let mut filtered = Vec::with_capacity(candidates.len());
        for cand in candidates {
            let norm = normalize_path_str(&cand.full_path);
            if existing_path_set.contains(&norm) {
                skipped_existing += 1;
            } else {
                filtered.push(cand);
            }
        }
        filtered
    } else {
        candidates
    };

    let total_to_parse = to_parse.len();
    if let Some(w) = window {
        let _ = w.emit(
            "xml://import-progress",
            XmlImportProgressPayload {
                processed: 0,
                total: total_to_parse,
                phase: "parsing".to_string(),
            },
        );
    }

    if total_to_parse == 0 {
        return BatchParseSummary {
            invoices: Vec::new(),
            duplicates: Vec::new(),
            errors: Vec::new(),
            total_scanned: total_found,
            skipped_existing,
            root_folders,
            elapsed_ms: start.elapsed().as_millis() as u64,
            threads_used: 0,
        };
    }

    let hw_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let threads_used = hw_threads.clamp(1, 16).min(total_to_parse);

    let next_idx = AtomicUsize::new(0);
    let processed_count = AtomicUsize::new(0);
    let mut slot_results: Vec<Option<WorkerOutcome>> = (0..total_to_parse).map(|_| None).collect();

    // Partition raw mutable slices? Instead, collect per-thread (index, WorkerOutcome) and assemble in order!
    let thread_buckets: Vec<std::sync::Mutex<Vec<(usize, WorkerOutcome)>>> = (0..threads_used)
        .map(|_| std::sync::Mutex::new(Vec::new()))
        .collect();

    std::thread::scope(|s| {
        for tid in 0..threads_used {
            let to_parse_ref = &to_parse;
            let next_ref = &next_idx;
            let proc_ref = &processed_count;
            let bucket_ref = &thread_buckets[tid];
            s.spawn(move || {
                let mut local = Vec::new();
                const CHUNK: usize = 16;
                loop {
                    let start_i = next_ref.fetch_add(CHUNK, Ordering::Relaxed);
                    if start_i >= total_to_parse {
                        break;
                    }
                    let end_i = (start_i + CHUNK).min(total_to_parse);
                    for i in start_i..end_i {
                        let cand = &to_parse_ref[i];
                        let outcome = match read_xml_file_content(&cand.path) {
                            Ok(content) => match parse_xml_invoice(
                                &content,
                                &cand.relative_path,
                                &cand.file_name,
                                &cand.root_folder,
                                &cand.full_path,
                            ) {
                                Ok(inv) => WorkerOutcome::Invoice(inv),
                                Err(err) => WorkerOutcome::Error(ParsedErrorFile {
                                    file_name: cand.file_name.clone(),
                                    relative_path: cand.relative_path.clone(),
                                    root_folder: cand.root_folder.clone(),
                                    full_path: cand.full_path.clone(),
                                    error: err,
                                }),
                            },
                            Err(err) => WorkerOutcome::Error(ParsedErrorFile {
                                file_name: cand.file_name.clone(),
                                relative_path: cand.relative_path.clone(),
                                root_folder: cand.root_folder.clone(),
                                full_path: cand.full_path.clone(),
                                error: err,
                            }),
                        };
                        local.push((i, outcome));
                        let done = proc_ref.fetch_add(1, Ordering::Relaxed) + 1;
                        if done % 64 == 0 || done == total_to_parse {
                            if let Some(w) = window {
                                let _ = w.emit(
                                    "xml://import-progress",
                                    XmlImportProgressPayload {
                                        processed: done,
                                        total: total_to_parse,
                                        phase: "parsing".to_string(),
                                    },
                                );
                            }
                        }
                    }
                }
                if let Ok(mut guard) = bucket_ref.lock() {
                    *guard = local;
                }
            });
        }
    });

    for bucket in thread_buckets {
        if let Ok(mut items) = bucket.into_inner() {
            for (idx, outcome) in items.drain(..) {
                slot_results[idx] = Some(outcome);
            }
        }
    }

    let pre_existing_set: HashSet<String> = existing_keys
        .iter()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();
    let mut active_keys = pre_existing_set.clone();

    let mut invoices = Vec::with_capacity(total_to_parse);
    let mut duplicates = Vec::new();
    let mut errors = Vec::new();

    for outcome_opt in slot_results {
        let Some(outcome) = outcome_opt else {
            continue;
        };
        match outcome {
            WorkerOutcome::Error(err) => errors.push(err),
            WorkerOutcome::Invoice(inv) => {
                let has_identity = !inv.seller_tax.is_empty() && !inv.number.is_empty();
                if active_keys.contains(&inv.unique_key) {
                    if sync_mode && pre_existing_set.contains(&inv.unique_key) {
                        skipped_existing += 1;
                    } else {
                        duplicates.push(ParsedDuplicateFile {
                            file_name: inv.file_name,
                            relative_path: inv.relative_path,
                            full_path: inv.full_path,
                            reason: format!(
                                "Trùng với hóa đơn số {} - Ký hiệu {} của MST {}",
                                inv.number, inv.series, inv.seller_tax
                            ),
                            unique_key: inv.unique_key,
                        });
                    }
                } else {
                    if has_identity {
                        active_keys.insert(inv.unique_key.clone());
                    }
                    invoices.push(inv);
                }
            }
        }
    }

    if let Some(w) = window {
        let _ = w.emit(
            "xml://import-progress",
            XmlImportProgressPayload {
                processed: total_to_parse,
                total: total_to_parse,
                phase: "done".to_string(),
            },
        );
    }

    BatchParseSummary {
        invoices,
        duplicates,
        errors,
        total_scanned: total_found,
        skipped_existing,
        root_folders,
        elapsed_ms: start.elapsed().as_millis() as u64,
        threads_used,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    const SAMPLE_TT78_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<HDon>
  <DLHDon>
    <TTChung>
      <THDon>Hóa đơn giá trị gia tăng</THDon>
      <KHHDon>1C24TAA</KHHDon>
      <SHDon>0000123</SHDon>
      <NLap>2024-05-15</NLap>
      <HTTToan>TM/CK</HTTToan>
    </TTChung>
    <NDHDon>
      <NBan>
        <Ten>Công ty TNHH Bán Hàng &amp; Thương Mại</Ten>
        <MST>0317264107</MST>
        <DChi>123 Lê Lợi, Q1, TP.HCM</DChi>
      </NBan>
      <NMua>
        <Ten>Công ty Cổ Phần Mua Hàng</Ten>
        <MST>0101234567</MST>
        <DChi>456 Hai Bà Trưng, Hà Nội</DChi>
      </NMua>
      <DSHHDVu>
        <HHDVu>
          <TChat>1</TChat>
          <STT>10</STT>
          <THHDVu><![CDATA[Máy tính xách tay Dell]]></THHDVu>
          <DVTinh>Chiếc</DVTinh>
          <SLuong>2</SLuong>
          <DGia>15000000</DGia>
          <ThTien>30000000</ThTien>
          <TSuat>8%</TSuat>
          <TThue>2400000</TThue>
        </HHDVu>
        <HHDVu>
          <TChat>2</TChat>
          <STT>20</STT>
          <THHDVu>Chuột không dây Logitech</THHDVu>
          <DVTinh>Cái</DVTinh>
          <SLuong>2</SLuong>
          <DGia>0</DGia>
          <ThTien>0</ThTien>
          <TSuat>KCT</TSuat>
        </HHDVu>
      </DSHHDVu>
      <TToan>
        <TgTCThue>30000000</TgTCThue>
        <TgTThue>2400000</TgTThue>
        <TgTTToan>32400000</TgTTToan>
      </TToan>
    </NDHDon>
    <TTKhac>
      <TTin>
        <TTruong>UrlTraCuu</TTruong>
        <DLieu>tracuu.example.vn/hd</DLieu>
      </TTin>
      <TTin>
        <TTruong>MaTraCuu</TTruong>
        <DLieu>ABC123XYZ</DLieu>
      </TTin>
    </TTKhac>
  </DLHDon>
  <MCCQT>001122334455</MCCQT>
</HDon>"#;

    #[test]
    fn test_parse_standard_tt78_and_item_stt() {
        let inv = parse_xml_invoice(
            SAMPLE_TT78_XML,
            "ThuMuc/hd1.xml",
            "hd1.xml",
            "C:\\ThuMuc",
            "C:\\ThuMuc\\hd1.xml",
        )
        .expect("Should parse valid TT78 invoice");

        assert_eq!(inv.number, "0000123");
        assert_eq!(inv.series, "1C24TAA");
        assert_eq!(inv.seller_tax, "0317264107");
        assert_eq!(inv.seller_name, "Công ty TNHH Bán Hàng & Thương Mại");
        assert_eq!(inv.buyer_tax, "0101234567");
        assert_eq!(inv.buyer_name, "Công ty Cổ Phần Mua Hàng");
        assert_eq!(inv.unique_key, "0317264107_1C24TAA_123");
        assert_eq!(inv.total_before_tax, 30_000_000.0);
        assert_eq!(inv.tax_amount, 2_400_000.0);
        assert_eq!(inv.total_amount, 32_400_000.0);
        assert_eq!(inv.lookup_url, "https://tracuu.example.vn/hd");
        assert_eq!(inv.lookup_code, "ABC123XYZ");
        assert_eq!(inv.items.len(), 2);
        assert_eq!(inv.items[0].stt, "10");
        assert_eq!(inv.items[0].name, "Máy tính xách tay Dell");
        assert_eq!(inv.items[0].nature, "Hàng hóa, dịch vụ");
        assert_eq!(inv.items[1].stt, "20");
        assert_eq!(inv.items[1].nature, "Khuyến mại");
    }

    #[test]
    fn test_parse_namespaced_and_utf16_bom() {
        let ns_xml = r#"<ns:HDon xmlns:ns="http://example.vn">
            <ns:DLHDon>
                <ns:TTChung><ns:KHHDon>2C24TBB</ns:KHHDon><ns:SHDon>99</ns:SHDon><ns:NLap>2024-06-01</ns:NLap></ns:TTChung>
                <ns:NDHDon>
                    <ns:NBan><ns:Ten>C&#244;ng ty A&#39;s</ns:Ten><ns:MST>0909090909</ns:MST></ns:NBan>
                    <ns:NMua><ns:Ten>Khách Hàng B</ns:Ten></ns:NMua>
                    <ns:DSHHDVu>
                        <ns:HHDVu>
                            <ns:THHDVu>Dịch vụ phần mềm</ns:THHDVu>
                            <ns:SLuong>1</ns:SLuong>
                            <ns:DGia>5000000</ns:DGia>
                            <ns:ThTien>5000000</ns:ThTien>
                            <ns:TSuat>10%</ns:TSuat>
                        </ns:HHDVu>
                    </ns:DSHHDVu>
                </ns:NDHDon>
            </ns:DLHDon>
        </ns:HDon>"#;

        let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
        for unit in ns_xml.encode_utf16() {
            utf16_bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let decoded = decode_xml_bytes(&utf16_bytes);
        let inv = parse_xml_invoice(&decoded, "ns.xml", "ns.xml", "", "").expect("Should parse namespaced UTF-16");
        assert_eq!(inv.seller_name, "Công ty A's");
        assert_eq!(inv.items.len(), 1);
        assert_eq!(inv.items[0].stt, "1"); // Fallback STT when omitted
        assert_eq!(inv.items[0].tax_amount, 500_000.0);
        assert_eq!(inv.total_amount, 5_500_000.0);
    }

    #[test]
    fn test_invalid_xml_returns_error() {
        let res = parse_xml_invoice("<Root><Foo>Bar</Foo></Root>", "bad.xml", "bad.xml", "", "");
        assert!(res.is_err());
    }

    #[test]
    fn test_parallel_batch_1000_files_and_incremental_sync() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp_dir = std::env::temp_dir().join(format!("xml_parser_bench_{}", nanos));
        fs::create_dir_all(&tmp_dir).unwrap();

        for i in 1..=1000 {
            let xml = format!(
                r#"<HDon><DLHDon><TTChung><KHHDon>1C24TAA</KHHDon><SHDon>{:07}</SHDon><NLap>2024-05-01</NLap></TTChung><NDHDon><NBan><Ten>NCC {}</Ten><MST>0317264107</MST></NBan><DSHHDVu><HHDVu><STT>1</STT><THHDVu>SP {}</THHDVu><SLuong>1</SLuong><DGia>10000</DGia><ThTien>10000</ThTien></HHDVu></DSHHDVu></NDHDon></DLHDon></HDon>"#,
                i, i, i
            );
            fs::write(tmp_dir.join(format!("inv_{:04}.xml", i)), xml).unwrap();
        }

        let dir_str = tmp_dir.to_string_lossy().to_string();
        let (cands, roots) = build_candidates_from_paths(&[dir_str.clone()]);
        assert_eq!(cands.len(), 1000);

        let summary = parse_xml_inputs_parallel(cands, roots, &[], &[], false, false, None);
        assert_eq!(summary.invoices.len(), 1000);
        assert_eq!(summary.errors.len(), 0);
        assert_eq!(summary.duplicates.len(), 0);
        assert!(summary.threads_used >= 1);

        // Add 2 new files and 1 duplicate-by-key file, then run incremental sync skipping existing paths
        let xml_new1 = r#"<HDon><DLHDon><TTChung><KHHDon>1C24TAA</KHHDon><SHDon>0001001</SHDon></TTChung><NDHDon><NBan><Ten>NCC New</Ten><MST>0317264107</MST></NBan><DSHHDVu><HHDVu><STT>1</STT><THHDVu>SP New 1</THHDVu><ThTien>20000</ThTien></HHDVu></DSHHDVu></NDHDon></DLHDon></HDon>"#;
        fs::write(tmp_dir.join("inv_1001.xml"), xml_new1).unwrap();

        let existing_paths: Vec<String> = summary.invoices.iter().map(|i| i.full_path.clone()).collect();
        let existing_keys: Vec<String> = summary.invoices.iter().map(|i| i.unique_key.clone()).collect();

        let (cands2, roots2) = build_candidates_from_paths(&[dir_str]);
        let sync_summary = parse_xml_inputs_parallel(
            cands2,
            roots2,
            &existing_keys,
            &existing_paths,
            true,
            true,
            None,
        );
        assert_eq!(sync_summary.skipped_existing, 1000);
        assert_eq!(sync_summary.invoices.len(), 1);
        assert_eq!(sync_summary.invoices[0].number, "0001001");

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
