use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PortableAppLog {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default = "default_app_name")]
    pub app: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub invoice_colors: BTreeMap<String, String>,
    #[serde(default)]
    pub invoice_notes: BTreeMap<String, String>,
    #[serde(default = "default_presets_obj")]
    pub saved_presets: serde_json::Value,
    #[serde(default)]
    pub active_preset_key: Option<String>,
    #[serde(default)]
    pub current_columns: Vec<serde_json::Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PortableLogResponse {
    pub path: String,
    pub existed_with_data: bool,
    pub data: PortableAppLog,
}

fn default_version() -> u32 {
    1
}

fn default_app_name() -> String {
    "XMLInvoiceParser".to_string()
}

fn default_presets_obj() -> serde_json::Value {
    serde_json::Value::Object(serde_json::Map::new())
}

impl Default for PortableAppLog {
    fn default() -> Self {
        Self {
            version: 1,
            app: default_app_name(),
            updated_at: Utc::now().to_rfc3339(),
            invoice_colors: BTreeMap::new(),
            invoice_notes: BTreeMap::new(),
            saved_presets: default_presets_obj(),
            active_preset_key: None,
            current_columns: Vec::new(),
        }
    }
}

/// Resolves `XMLInvoiceParser.log` cleanly on Linux & AppImage:
/// 1. When running inside an AppImage (`APPIMAGE` env var is set), store next to the `.AppImage` file
///    (true portable mode — survives AppImage mount temp dir teardown).
/// 2. Otherwise store next to the ELF binary if writable.
/// 3. Fallback to `$XDG_CONFIG_HOME/XMLInvoiceParser/XMLInvoiceParser.log` or `$HOME/.config/XMLInvoiceParser/`.
pub fn get_portable_log_path() -> PathBuf {
    if let Ok(appimage_path) = env::var("APPIMAGE") {
        let p = PathBuf::from(appimage_path);
        if let Some(parent) = p.parent() {
            if is_dir_writable(parent) {
                return parent.join("XMLInvoiceParser.log");
            }
        }
    }

    if let Ok(exe_path) = env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            if is_dir_writable(parent) {
                return parent.join("XMLInvoiceParser.log");
            }
        }
    }

    if let Ok(xdg_config) = env::var("XDG_CONFIG_HOME") {
        if !xdg_config.trim().is_empty() {
            return PathBuf::from(xdg_config)
                .join("XMLInvoiceParser")
                .join("XMLInvoiceParser.log");
        }
    }

    if let Ok(home) = env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join(".config")
                .join("XMLInvoiceParser")
                .join("XMLInvoiceParser.log");
        }
    }

    env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("XMLInvoiceParser.log")
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(".xml_parser_write_probe");
    if fs::write(&probe, b"").is_ok() {
        let _ = fs::remove_file(&probe);
        true
    } else {
        false
    }
}

fn has_meaningful_user_data(log: &PortableAppLog) -> bool {
    let has_presets = log
        .saved_presets
        .as_object()
        .map(|m| !m.is_empty())
        .unwrap_or(false);
    !log.invoice_colors.is_empty()
        || !log.invoice_notes.is_empty()
        || has_presets
        || !log.current_columns.is_empty()
}

fn atomic_write_json(path: &Path, json_str: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    let tmp_path = path.with_extension("log.tmp");
    if fs::write(&tmp_path, json_str.as_bytes()).is_ok() {
        if fs::rename(&tmp_path, path).is_ok() {
            return Ok(());
        }
        let _ = fs::remove_file(&tmp_path);
    }

    fs::write(path, json_str.as_bytes()).map_err(|e| format!("Không thể ghi file log: {}", e))
}

pub fn ensure_log_file_exists_at(path: &Path) -> Result<(PortableAppLog, bool), String> {
    if path.is_file() {
        let raw = fs::read_to_string(path).unwrap_or_default();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            let def = PortableAppLog::default();
            let json = serde_json::to_string_pretty(&def)
                .map_err(|e| format!("Lỗi serialize log: {}", e))?;
            atomic_write_json(path, &json)?;
            return Ok((def, false));
        }

        match serde_json::from_str::<PortableAppLog>(trimmed) {
            Ok(mut parsed) => {
                if parsed.version == 0 {
                    parsed.version = 1;
                }
                if parsed.app.is_empty() {
                    parsed.app = default_app_name();
                }
                if !parsed.saved_presets.is_object() {
                    parsed.saved_presets = default_presets_obj();
                }
                let has_data = has_meaningful_user_data(&parsed);
                Ok((parsed, has_data))
            }
            Err(_) => {
                let bak_path = path.with_extension("log.bak");
                let _ = fs::copy(path, &bak_path);
                let def = PortableAppLog::default();
                let json = serde_json::to_string_pretty(&def)
                    .map_err(|e| format!("Lỗi serialize log: {}", e))?;
                atomic_write_json(path, &json)?;
                Ok((def, false))
            }
        }
    } else {
        let def = PortableAppLog::default();
        let json = serde_json::to_string_pretty(&def)
            .map_err(|e| format!("Lỗi serialize log: {}", e))?;
        atomic_write_json(path, &json)?;
        Ok((def, false))
    }
}

pub fn save_log_file_at(path: &Path, data: &mut PortableAppLog) -> Result<String, String> {
    data.version = 1;
    data.app = default_app_name();
    data.updated_at = Utc::now().to_rfc3339();
    if !data.saved_presets.is_object() {
        data.saved_presets = default_presets_obj();
    }
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Lỗi serialize file log: {}", e))?;
    atomic_write_json(path, &json)?;
    Ok(path.to_string_lossy().to_string())
}

pub fn ensure_log_file_exists() -> Result<PortableLogResponse, String> {
    let path = get_portable_log_path();
    let (data, existed_with_data) = ensure_log_file_exists_at(&path)?;
    Ok(PortableLogResponse {
        path: path.to_string_lossy().to_string(),
        existed_with_data,
        data,
    })
}

pub fn save_log_file(mut data: PortableAppLog) -> Result<String, String> {
    let path = get_portable_log_path();
    save_log_file_at(&path, &mut data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_log_path(suffix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("portable_log_linux_test_{}_{}", suffix, nanos))
            .join("XMLInvoiceParser.log")
    }

    #[test]
    fn test_auto_create_and_roundtrip_portable_log() {
        let path = make_temp_log_path("roundtrip");
        assert!(!path.exists());

        let (initial, has_data) = ensure_log_file_exists_at(&path).expect("Should auto-create log");
        assert!(path.is_file());
        assert!(!has_data);
        assert_eq!(initial.version, 1);

        let mut updated = initial;
        updated
            .invoice_colors
            .insert("0317264107_1C24_12".to_string(), "#fef9c3".to_string());
        updated
            .invoice_notes
            .insert("0317264107_1C24_12".to_string(), "Đã kiểm tra thuế GTGT".to_string());

        save_log_file_at(&path, &mut updated).expect("Should save log");

        let (reloaded, has_data_after) = ensure_log_file_exists_at(&path).expect("Should reload log");
        assert!(has_data_after);
        assert_eq!(
            reloaded.invoice_colors.get("0317264107_1C24_12").map(|s| s.as_str()),
            Some("#fef9c3")
        );
        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn test_corrupt_log_recovers_cleanly() {
        let path = make_temp_log_path("corrupt");
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(&path, "{ invalid json !!!").unwrap();

        let (recovered, has_data) = ensure_log_file_exists_at(&path).expect("Should recover corrupt log");
        assert!(!has_data);
        assert_eq!(recovered.version, 1);
        assert!(path.with_extension("log.bak").is_file());

        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}
