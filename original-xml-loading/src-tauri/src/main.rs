#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::Manager;

mod gdt;
mod portable_store;
mod xml_parser;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct XmlFileEntry {
    file_name: String,
    relative_path: String,
    full_path: String,
    root_folder: String,
    content: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PathResolveQuery {
    key: String,
    path: Option<String>,
    file_name: Option<String>,
    relative_path: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PathResolveResult {
    key: String,
    full_path: String,
}

fn read_xml_file_content(path: &Path) -> Result<String, String> {
    xml_parser::read_xml_file_content(path)
}

fn collect_xml_files_from_dir(root_dir: &Path, current_dir: &Path, out: &mut Vec<XmlFileEntry>) {
    let entries = match fs::read_dir(current_dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let root_folder_str = root_dir.to_string_lossy().to_string();
    let root_parent = root_dir.parent().unwrap_or(root_dir);

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_xml_files_from_dir(root_dir, &path, out);
        } else if path.is_file() {
            let is_xml = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("xml"))
                .unwrap_or(false);
            if is_xml {
                if let Ok(content) = read_xml_file_content(&path) {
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
                    let full_path = path.to_string_lossy().to_string();
                    out.push(XmlFileEntry {
                        file_name,
                        relative_path: rel_path,
                        full_path,
                        root_folder: root_folder_str.clone(),
                        content,
                    });
                }
            }
        }
    }
}

#[tauri::command]
async fn pick_xml_files() -> Result<Vec<XmlFileEntry>, String> {
    let files = tauri::api::dialog::blocking::FileDialogBuilder::new()
        .set_title("Chọn các tệp Hóa đơn Điện tử XML")
        .add_filter("Hóa đơn XML (*.xml)", &["xml", "XML"])
        .pick_files();

    let Some(file_paths) = files else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(file_paths.len());
    for path in file_paths {
        if path.is_file() {
            if let Ok(content) = read_xml_file_content(&path) {
                let file_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("hoadon.xml")
                    .to_string();
                let root_folder = path
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let full_path = path.to_string_lossy().to_string();
                out.push(XmlFileEntry {
                    file_name: file_name.clone(),
                    relative_path: file_name,
                    full_path,
                    root_folder,
                    content,
                });
            }
        }
    }
    Ok(out)
}

#[tauri::command]
async fn pick_xml_folder() -> Result<Vec<XmlFileEntry>, String> {
    let folder = tauri::api::dialog::blocking::FileDialogBuilder::new()
        .set_title("Chọn thư mục chứa Hóa đơn Điện tử XML")
        .pick_folder();

    let Some(folder_path) = folder else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    collect_xml_files_from_dir(&folder_path, &folder_path, &mut out);
    Ok(out)
}

#[tauri::command]
async fn read_dropped_paths(paths: Vec<String>) -> Result<Vec<XmlFileEntry>, String> {
    let mut out = Vec::new();
    for p_str in paths {
        let path = PathBuf::from(&p_str);
        if path.is_dir() {
            collect_xml_files_from_dir(&path, &path, &mut out);
        } else if path.is_file() {
            let is_xml = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("xml"))
                .unwrap_or(false);
            if is_xml {
                if let Ok(content) = read_xml_file_content(&path) {
                    let file_name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("hoadon.xml")
                        .to_string();
                    let root_folder = path
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let full_path = path.to_string_lossy().to_string();
                    out.push(XmlFileEntry {
                        file_name: file_name.clone(),
                        relative_path: file_name,
                        full_path,
                        root_folder,
                        content,
                    });
                }
            }
        }
    }
    Ok(out)
}

fn build_candidate_base_dirs(known_roots: &Option<Vec<String>>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !p.as_os_str().is_empty() && !dirs.contains(&p) {
            dirs.push(p);
        }
    };

    if let Some(roots) = known_roots {
        for r in roots {
            let trimmed = r.trim().replace('/', "\\");
            if !trimmed.is_empty() {
                let pb = PathBuf::from(&trimmed);
                if pb.is_dir() {
                    push_unique(pb.clone());
                    if let Some(parent) = pb.parent() {
                        push_unique(parent.to_path_buf());
                    }
                }
            }
        }
    }

    if let Ok(current) = env::current_dir() {
        push_unique(current.clone());
        if let Some(parent) = current.parent() {
            push_unique(parent.to_path_buf());
        }
    }

    if let Ok(user_profile) = env::var("USERPROFILE") {
        let up = PathBuf::from(&user_profile);
        push_unique(up.join("Downloads"));
        push_unique(up.join("Documents"));
        push_unique(up.join("Tài liệu"));
        push_unique(up.join("Desktop"));
        push_unique(up);
    }

    for drive_char in b'C'..=b'Z' {
        let drive_root = PathBuf::from(format!("{}:\\", drive_char as char));
        if drive_root.is_dir() {
            push_unique(drive_root.clone());
            let my_drive = drive_root.join("My Drive");
            if my_drive.is_dir() {
                push_unique(my_drive.clone());
                let html_dir = my_drive.join("HTML");
                if html_dir.is_dir() {
                    push_unique(html_dir);
                }
            }
            let dl_dir = drive_root.join("Downloads");
            if dl_dir.is_dir() {
                push_unique(dl_dir);
            }
        }
    }

    dirs
}

fn search_file_recursive_bounded(
    dir: &Path,
    target_file_name: &str,
    rel_suffix: &str,
    depth: usize,
    max_depth: usize,
    visited: &mut usize,
    fallback_match: &mut Option<PathBuf>,
) -> Option<PathBuf> {
    if depth > max_depth || *visited > 6000 {
        return None;
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return None,
    };

    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        *visited += 1;
        if *visited > 6000 {
            break;
        }
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.eq_ignore_ascii_case(target_file_name) {
                    if !rel_suffix.is_empty() {
                        let p_norm = p.to_string_lossy().replace('/', "\\").to_lowercase();
                        if p_norm.ends_with(&rel_suffix.to_lowercase()) {
                            return Some(p);
                        }
                    } else {
                        return Some(p);
                    }
                    if fallback_match.is_none() {
                        *fallback_match = Some(p);
                    }
                }
            }
        } else if p.is_dir() {
            if let Some(dname) = p.file_name().and_then(|s| s.to_str()) {
                let d_low = dname.to_lowercase();
                if d_low != "node_modules"
                    && d_low != ".git"
                    && d_low != "target"
                    && d_low != "windows"
                    && d_low != "program files"
                    && d_low != "program files (x86)"
                    && d_low != "appdata"
                    && !d_low.starts_with('$')
                {
                    subdirs.push(p);
                }
            }
        }
    }

    for sub in subdirs {
        if let Some(found) = search_file_recursive_bounded(
            &sub,
            target_file_name,
            rel_suffix,
            depth + 1,
            max_depth,
            visited,
            fallback_match,
        ) {
            return Some(found);
        }
    }
    None
}

fn resolve_existing_xml_path(
    raw_path: &str,
    file_name: Option<&str>,
    relative_path: Option<&str>,
    known_roots: &Option<Vec<String>>,
) -> Option<PathBuf> {
    let clean_path = raw_path.trim().replace('/', "\\");
    if !clean_path.is_empty() {
        let p = Path::new(&clean_path);
        if p.is_file() {
            return Some(p.to_path_buf());
        }
    }

    let rel = relative_path
        .unwrap_or("")
        .trim()
        .replace('/', "\\")
        .trim_start_matches('\\')
        .to_string();

    if !rel.is_empty() {
        let p_rel = Path::new(&rel);
        if p_rel.is_file() {
            return Some(p_rel.to_path_buf());
        }
    }

    let rel_without_first = if let Some(idx) = rel.find('\\') {
        rel[idx + 1..].to_string()
    } else {
        String::new()
    };

    let clean_without_first = if let Some(idx) = clean_path.find('\\') {
        clean_path[idx + 1..].to_string()
    } else {
        String::new()
    };

    let f_name = file_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            Path::new(&clean_path)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_default();

    let base_dirs = build_candidate_base_dirs(known_roots);

    for base in &base_dirs {
        if !clean_path.is_empty() {
            let cand = base.join(&clean_path);
            if cand.is_file() {
                return Some(cand);
            }
        }
        if !clean_without_first.is_empty() {
            let cand = base.join(&clean_without_first);
            if cand.is_file() {
                return Some(cand);
            }
        }
        if !rel.is_empty() {
            let cand = base.join(&rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
        if !rel_without_first.is_empty() {
            let cand = base.join(&rel_without_first);
            if cand.is_file() {
                return Some(cand);
            }
        }
        if !f_name.is_empty() {
            let cand = base.join(&f_name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    // Tìm kiếm đệ quy nhanh trong các thư mục trọng tâm
    if !f_name.is_empty() {
        let mut visited = 0usize;
        let mut fallback_match: Option<PathBuf> = None;
        let suffix = if !rel_without_first.is_empty() {
            rel_without_first.as_str()
        } else {
            rel.as_str()
        };

        for base in base_dirs.iter().take(12) {
            if let Some(exact) = search_file_recursive_bounded(
                base,
                &f_name,
                suffix,
                0,
                3,
                &mut visited,
                &mut fallback_match,
            ) {
                return Some(exact);
            }
        }
        if fallback_match.is_some() {
            return fallback_match;
        }
    }

    None
}

#[tauri::command]
async fn resolve_batch_paths(
    items: Vec<PathResolveQuery>,
    known_roots: Option<Vec<String>>,
) -> Result<Vec<PathResolveResult>, String> {
    let mut results = Vec::new();
    for item in items {
        let raw_p = item.path.as_deref().unwrap_or("");
        if let Some(found) = resolve_existing_xml_path(
            raw_p,
            item.file_name.as_deref(),
            item.relative_path.as_deref(),
            &known_roots,
        ) {
            results.push(PathResolveResult {
                key: item.key,
                full_path: found.to_string_lossy().replace('/', "\\"),
            });
        }
    }
    Ok(results)
}

#[tauri::command]
fn show_in_folder(
    path: String,
    file_name: Option<String>,
    relative_path: Option<String>,
    xml_content: Option<String>,
    known_roots: Option<Vec<String>>,
) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        let mut target_file: Option<PathBuf> = resolve_existing_xml_path(
            &path,
            file_name.as_deref(),
            relative_path.as_deref(),
            &known_roots,
        );

        // Nếu file gốc đã bị di chuyển/xóa nhưng có nội dung XML lưu trong ứng dụng,
        // tự động khôi phục ra thư mục HoaDonXML_DaLuu để mở và tô đen ngay lập tức
        if target_file.is_none() {
            if let Some(content) = xml_content.as_deref() {
                if !content.trim().is_empty() {
                    let base_dir = env::var("USERPROFILE")
                        .map(|p| PathBuf::from(p).join("Downloads").join("HoaDonXML_DaLuu"))
                        .unwrap_or_else(|_| env::temp_dir().join("HoaDonXML_DaLuu"));
                    let _ = fs::create_dir_all(&base_dir);
                    let clean_fname = file_name
                        .as_deref()
                        .unwrap_or("hoadon.xml")
                        .split(&['/', '\\'][..])
                        .last()
                        .unwrap_or("hoadon.xml");
                    let safe_fname = if clean_fname.to_lowercase().ends_with(".xml") {
                        clean_fname.to_string()
                    } else {
                        format!("{}.xml", clean_fname)
                    };
                    let restored_path = base_dir.join(safe_fname);
                    if fs::write(&restored_path, content.as_bytes()).is_ok() {
                        target_file = Some(restored_path);
                    }
                }
            }
        }

        let Some(final_path) = target_file else {
            return Err(format!("Không tìm thấy tệp tin trên ổ cứng: {}", path));
        };

        let clean_final = final_path.to_string_lossy().replace('/', "\\");

        // Sử dụng raw_arg với cú pháp chuẩn của Windows Explorer: /select,"C:\duong\dan\file.xml"
        // Đảm bảo mở đúng thư mục chứa file và tô đen (highlight) chính xác file đó
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", clean_final))
            .spawn()
            .map_err(|e| format!("Không thể gọi Windows Explorer: {}", e))?;

        Ok(clean_final)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Tính năng này chỉ hỗ trợ trên Windows.".into())
    }
}

fn find_chrome_path() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        r"C:\Users\Default\AppData\Local\Google\Chrome\Application\chrome.exe",
    ];

    for c in &candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }

    if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local_app_data).join(r"Google\Chrome\Application\chrome.exe");
        if p.exists() {
            return Some(p);
        }
    }

    None
}

#[tauri::command]
fn open_invoice_in_chrome(url: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let chrome_opt = find_chrome_path();
        let target = if let Some(ref cp) = chrome_opt {
            cp.to_str().unwrap_or("chrome")
        } else {
            "chrome"
        };

        let clean_target = target.replace('\'', "''");
        let clean_url = url.replace('\'', "''");
        let script = format!("Start-Process '{}' -ArgumentList '{}'", clean_target, clean_url);

        let status = Command::new("powershell")
            .args(&["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .spawn();

        if status.is_ok() {
            return Ok(());
        }

        let fb_script = format!("Start-Process '{}'", clean_url);
        Command::new("powershell")
            .args(&["-NoProfile", "-WindowStyle", "Hidden", "-Command", &fb_script])
            .spawn()
            .map_err(|e| format!("Không thể mở trình duyệt: {}", e))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        open::that(&url).map_err(|e| format!("Không thể mở URL: {}", e))?;
        Ok(())
    }
}

#[tauri::command]
fn open_in_folder(path: String) -> Result<(), String> {
    let clean = path.trim().replace('/', "\\");
    if clean.is_empty() {
        return Err("Đường dẫn thư mục trống.".to_string());
    }
    let pb = PathBuf::from(&clean);
    if !pb.exists() {
        let _ = fs::create_dir_all(&pb);
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(&clean)
            .spawn()
            .map_err(|e| format!("Không thể mở Windows Explorer: {}", e))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Tính năng này chỉ hỗ trợ trên Windows.".into())
    }
}

#[tauri::command]
async fn pick_and_parse_xml_files(
    window: tauri::Window,
    existing_keys: Vec<String>,
    sync_mode: Option<bool>,
) -> Result<xml_parser::BatchParseSummary, String> {
    let is_sync = sync_mode.unwrap_or(false);
    tokio::task::spawn_blocking(move || {
        let files = tauri::api::dialog::blocking::FileDialogBuilder::new()
            .set_title("Chọn các tệp Hóa đơn Điện tử XML")
            .add_filter("Hóa đơn XML (*.xml)", &["xml", "XML"])
            .pick_files();

        let Some(file_paths) = files else {
            return xml_parser::BatchParseSummary {
                invoices: Vec::new(),
                duplicates: Vec::new(),
                errors: Vec::new(),
                total_scanned: 0,
                skipped_existing: 0,
                root_folders: Vec::new(),
                elapsed_ms: 0,
                threads_used: 0,
            };
        };

        let path_strs: Vec<String> = file_paths
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();

        let _ = window.emit(
            "xml://import-progress",
            xml_parser::XmlImportProgressPayload {
                processed: 0,
                total: path_strs.len(),
                phase: "scanning".to_string(),
            },
        );

        let (candidates, root_folders) = xml_parser::build_candidates_from_paths(&path_strs);
        xml_parser::parse_xml_inputs_parallel(
            candidates,
            root_folders,
            &existing_keys,
            &[],
            false,
            is_sync,
            Some(&window),
        )
    })
    .await
    .map_err(|e| format!("Lỗi tác vụ chọn & đọc file XML: {}", e))
}

#[tauri::command]
async fn pick_and_parse_xml_folder(
    window: tauri::Window,
    existing_keys: Vec<String>,
    sync_mode: Option<bool>,
) -> Result<xml_parser::BatchParseSummary, String> {
    let is_sync = sync_mode.unwrap_or(false);
    tokio::task::spawn_blocking(move || {
        let folder = tauri::api::dialog::blocking::FileDialogBuilder::new()
            .set_title("Chọn thư mục chứa Hóa đơn Điện tử XML")
            .pick_folder();

        let Some(folder_path) = folder else {
            return xml_parser::BatchParseSummary {
                invoices: Vec::new(),
                duplicates: Vec::new(),
                errors: Vec::new(),
                total_scanned: 0,
                skipped_existing: 0,
                root_folders: Vec::new(),
                elapsed_ms: 0,
                threads_used: 0,
            };
        };

        let _ = window.emit(
            "xml://import-progress",
            xml_parser::XmlImportProgressPayload {
                processed: 0,
                total: 0,
                phase: "scanning".to_string(),
            },
        );

        let folder_str = folder_path.to_string_lossy().to_string();
        let (candidates, root_folders) = xml_parser::build_candidates_from_paths(&[folder_str]);
        xml_parser::parse_xml_inputs_parallel(
            candidates,
            root_folders,
            &existing_keys,
            &[],
            false,
            is_sync,
            Some(&window),
        )
    })
    .await
    .map_err(|e| format!("Lỗi tác vụ quét thư mục XML: {}", e))
}

#[tauri::command]
async fn parse_dropped_paths(
    window: tauri::Window,
    paths: Vec<String>,
    existing_keys: Vec<String>,
    sync_mode: Option<bool>,
) -> Result<xml_parser::BatchParseSummary, String> {
    let is_sync = sync_mode.unwrap_or(false);
    tokio::task::spawn_blocking(move || {
        let _ = window.emit(
            "xml://import-progress",
            xml_parser::XmlImportProgressPayload {
                processed: 0,
                total: 0,
                phase: "scanning".to_string(),
            },
        );
        let (candidates, root_folders) = xml_parser::build_candidates_from_paths(&paths);
        xml_parser::parse_xml_inputs_parallel(
            candidates,
            root_folders,
            &existing_keys,
            &[],
            false,
            is_sync,
            Some(&window),
        )
    })
    .await
    .map_err(|e| format!("Lỗi tác vụ đọc kéo thả XML: {}", e))
}

#[tauri::command]
async fn scan_new_xmls_in_dirs(
    window: tauri::Window,
    dirs: Vec<String>,
    existing_paths: Vec<String>,
    existing_keys: Vec<String>,
) -> Result<xml_parser::BatchParseSummary, String> {
    tokio::task::spawn_blocking(move || {
        let _ = window.emit(
            "xml://import-progress",
            xml_parser::XmlImportProgressPayload {
                processed: 0,
                total: 0,
                phase: "scanning".to_string(),
            },
        );
        let (candidates, root_folders) = xml_parser::build_candidates_from_paths(&dirs);
        xml_parser::parse_xml_inputs_parallel(
            candidates,
            root_folders,
            &existing_keys,
            &existing_paths,
            true,
            true,
            Some(&window),
        )
    })
    .await
    .map_err(|e| format!("Lỗi tác vụ quét bổ sung thư mục XML: {}", e))
}

#[tauri::command]
async fn parse_xml_paths(
    window: tauri::Window,
    paths: Vec<String>,
    existing_keys: Vec<String>,
    sync_mode: Option<bool>,
) -> Result<xml_parser::BatchParseSummary, String> {
    let is_sync = sync_mode.unwrap_or(false);
    tokio::task::spawn_blocking(move || {
        let _ = window.emit(
            "xml://import-progress",
            xml_parser::XmlImportProgressPayload {
                processed: 0,
                total: paths.len(),
                phase: "scanning".to_string(),
            },
        );
        let (candidates, root_folders) = xml_parser::build_candidates_from_paths(&paths);
        xml_parser::parse_xml_inputs_parallel(
            candidates,
            root_folders,
            &existing_keys,
            &[],
            false,
            is_sync,
            Some(&window),
        )
    })
    .await
    .map_err(|e| format!("Lỗi tác vụ đọc danh sách XML: {}", e))
}

#[tauri::command]
async fn read_xml_content_by_path(
    path: String,
    file_name: Option<String>,
    relative_path: Option<String>,
    known_roots: Option<Vec<String>>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let target = resolve_existing_xml_path(
            &path,
            file_name.as_deref(),
            relative_path.as_deref(),
            &known_roots,
        )
        .ok_or_else(|| format!("Không tìm thấy tệp tin XML gốc trên ổ cứng: {}", path))?;
        xml_parser::read_xml_file_content(&target)
    })
    .await
    .map_err(|e| format!("Lỗi đọc nội dung XML: {}", e))?
}

#[tauri::command]
fn load_portable_log() -> Result<portable_store::PortableLogResponse, String> {
    portable_store::ensure_log_file_exists()
}

#[tauri::command]
fn save_portable_log(data: portable_store::PortableAppLog) -> Result<String, String> {
    portable_store::save_log_file(data)
}

#[tauri::command]
fn gdt_get_default_save_dir() -> Result<String, String> {
    if let Ok(profile) = env::var("USERPROFILE") {
        for cand in ["Downloads", "Documents", "Tài liệu"] {
            let p = Path::new(&profile).join(cand);
            if p.exists() && p.is_dir() {
                let target = p.join("HoaDonDienTu_GDT");
                return Ok(target.to_string_lossy().to_string());
            }
        }
        let fallback = Path::new(&profile).join("HoaDonDienTu_GDT");
        return Ok(fallback.to_string_lossy().to_string());
    }
    Ok("C:\\HoaDonDienTu_GDT".to_string())
}

fn configure_webview2_user_data_folder() {
    #[cfg(target_os = "windows")]
    {
        if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
            return;
        }
        let base_local = std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().to_string());
        let primary_dir = std::path::PathBuf::from(&base_local).join("XMLInvoiceParser_Data");
        let lock_file = primary_dir.join("EBWebView").join("lockfile");

        let is_locked = if lock_file.exists() {
            std::fs::remove_file(&lock_file).is_err()
        } else {
            false
        };

        if !is_locked {
            let _ = std::fs::create_dir_all(&primary_dir);
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &primary_dir);
        } else {
            let fallback_dir = std::path::PathBuf::from(&base_local)
                .join(format!("XMLInvoiceParser_Data_{}", std::process::id()));
            let _ = std::fs::create_dir_all(&fallback_dir);
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &fallback_dir);
        }
    }
}

fn configure_webview2_gpu_acceleration() {
    #[cfg(target_os = "windows")]
    {
        let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
        let mut args: Vec<String> = existing
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        let gpu_flags = [
            "--enable-gpu-rasterization",
            "--enable-zero-copy",
            "--enable-accelerated-2d-canvas",
            "--enable-smooth-scrolling",
        ];
        for flag in gpu_flags {
            if !args.iter().any(|a| a == flag) {
                args.push(flag.to_string());
            }
        }
        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", args.join(" "));
    }
}

fn main() {
    configure_webview2_user_data_folder();
    configure_webview2_gpu_acceleration();
    tauri::Builder::default()
        .setup(|app| {
            let _ = portable_store::ensure_log_file_exists();
            let app_root: PathBuf = app
                .path_resolver()
                .app_data_dir()
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let gdt_state = gdt::init_gdt_state(app_root, None)
                .expect("Không thể khởi tạo GdtClientState");
            app.manage(gdt_state);
            Ok(())
        })
        .on_window_event(|event| {
            if let tauri::WindowEvent::FileDrop(drop_ev) = event.event() {
                let win = event.window();
                match drop_ev {
                    tauri::FileDropEvent::Hovered(_) => {
                        let _ = win.eval("if(window.onTauriFileDropHover) window.onTauriFileDropHover(true);");
                    }
                    tauri::FileDropEvent::Cancelled => {
                        let _ = win.eval("if(window.onTauriFileDropHover) window.onTauriFileDropHover(false);");
                    }
                    tauri::FileDropEvent::Dropped(paths) => {
                        let _ = win.eval("if(window.onTauriFileDropHover) window.onTauriFileDropHover(false);");
                        let path_strings: Vec<String> = paths
                            .iter()
                            .map(|p| p.to_string_lossy().to_string())
                            .collect();
                        if let Ok(json) = serde_json::to_string(&path_strings) {
                            let js = format!(
                                "if(window.onTauriFilesDropped) window.onTauriFilesDropped({});",
                                json
                            );
                            let _ = win.eval(&js);
                        }
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            show_in_folder,
            open_in_folder,
            open_invoice_in_chrome,
            pick_xml_files,
            pick_xml_folder,
            read_dropped_paths,
            pick_and_parse_xml_files,
            pick_and_parse_xml_folder,
            parse_dropped_paths,
            scan_new_xmls_in_dirs,
            parse_xml_paths,
            read_xml_content_by_path,
            load_portable_log,
            save_portable_log,
            resolve_batch_paths,
            gdt_get_default_save_dir,
            gdt::gdt_get_captcha,
            gdt::gdt_login,
            gdt::gdt_set_manual_token,
            gdt::gdt_check_session,
            gdt::gdt_get_profile,
            gdt::gdt_logout,
            gdt::gdt_update_config,
            gdt::gdt_query_invoices,
            gdt::gdt_get_invoice_detail,
            gdt::gdt_download_invoice,
            gdt::gdt_download_batch,
            gdt::gdt_cancel_operations,
            gdt::gdt_calculate_chunk_hash,
            gdt::gdt_read_downloaded_xmls
        ])
        .run(tauri::generate_context!())
        .expect("Lỗi khi khởi chạy ứng dụng Tauri");
}
