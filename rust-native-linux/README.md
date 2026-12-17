# XMLInvoiceParser — 100% Native Rust Linux App & AppImage

Phiên bản **Rust Native hoàn toàn dành cho Linux** được port trực tiếp từ dự án gốc [Xml-loading](https://github.com/maiphunghieu000-debug/Xml-loading) (Windows Tauri v1.6 + HTML/JS/Luckysheet).

## Thay đổi kiến trúc sang Rust Native Linux

| Phân hệ | Bản gốc Windows (Tauri) | Bản mới Linux Native (100% Rust) |
| :--- | :--- | :--- |
| Giao diện Desktop | WebView2 + HTML/JS + Luckysheet | **`eframe` / `egui` + `egui_extras`** (Native OpenGL/Glow, X11 + Wayland) |
| Xuất Excel `.xlsx` | SheetJS (`xlsx.full.min.js`) | **`rust_xlsxwriter`** (thuần Rust, nhiều sheet, công thức `SUM`, format tiền tệ) |
| Hộp thoại File / Thư mục | `tauri::api::dialog` | **`rfd` (`xdg-portal`)** (thuần Rust D-Bus, không cần GTK3 C lib) |
| TLS / Cổng Thuế GDT | `reqwest` (native-tls) | **`reqwest` (`rustls-tls`)** (thuần Rust TLS, không lỗi lệch phiên bản OpenSSL) |
| Sự kiện tiến trình | `tauri::AppHandle` / `Window::emit` | **`EventSink` (`std::sync::mpsc`)** thuần Rust |
| Lưu cấu hình Portable | Cạnh file `.exe` | Cạnh file `.AppImage` (qua biến `APPIMAGE`) hoặc `$XDG_CONFIG_HOME/XMLInvoiceParser/` |
| Mở thư mục / trình duyệt | `explorer.exe /select,` | **`xdg-open`** chuẩn Freedesktop Linux |
| Đóng gói | NSIS `.exe` | **Linux `.AppImage` (`x86_64`)** + GitHub Actions auto-release |

## Build AppImage trực tiếp trên máy Linux

```bash
cd rust-native-linux
cargo test
chmod +x packaging/linux/build-appimage.sh
./packaging/linux/build-appimage.sh
```

File kết quả xuất ra tại:
- `rust-native-linux/dist-linux/XMLInvoiceParser-1.0.0-x86_64.AppImage`
- `rust-native-linux/dist-linux/XMLInvoiceParser-1.0.0-x86_64.AppImage.sha256`

Chạy ứng dụng:
```bash
chmod +x dist-linux/XMLInvoiceParser-1.0.0-x86_64.AppImage
./dist-linux/XMLInvoiceParser-1.0.0-x86_64.AppImage
```

## Tự động Build & Push AppImage lên GitHub Releases

Workflow `.github/workflows/build-linux-appimage.yml` sẽ tự động chạy trên `ubuntu-22.04` mỗi khi bạn push code lên nhánh `main` (hoặc chạy thủ công trong tab **Actions**):
1. Chạy toàn bộ unit test Rust (`cargo test`).
2. Biên dịch release binary thuần Rust và đóng gói `XMLInvoiceParser-1.0.0-x86_64.AppImage`.
3. Tự động phát hành tệp `.AppImage` và `.sha256` lên mục **Releases** trên kho GitHub của bạn.
