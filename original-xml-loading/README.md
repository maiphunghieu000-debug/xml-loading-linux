# Trình Bóc Tách Hóa Đơn Điện Tử XML (TT78 / NĐ123) & Đồng Bộ Cổng Thuế GDT

Ứng dụng desktop Windows (**Tauri v1.6 + Rust + Vanilla JS/HTML 100% Offline**) dùng để bóc tách hàng loạt hóa đơn điện tử XML chuẩn **Thông tư 78/2021/TT-BTC** & **Nghị định 123/2020/NĐ-CP**, chống trùng lặp, tùy biến cột & công thức xuất Excel, nhúng bảng tính trực tiếp (**Luckysheet**), lưu trạng thái portable (`XMLInvoiceParser.log`), và kết nối trực tiếp Cổng Hóa đơn điện tử Tổng cục Thuế (`https://hoadondientu.gdt.gov.vn`) để quét & tải hồ sơ XML gốc.

---

## 1. Cấu Trúc Thư Mục Hiện Tại

```text
.
├── package.json                  # Cấu hình npm & Tauri CLI v1.6 (`dev`, `build`)
├── package-lock.json
├── download_libs.py              # Script tải lại toàn bộ 16 thư viện offline vào `dist/libs/`
├── generate_icons.py             # Script sinh bộ icon PNG/ICO vào `src-tauri/icons/`
├── README.md                     # Tài liệu kỹ thuật hợp nhất duy nhất của dự án
├── dist/                         # Frontend tĩnh 100% offline được Tauri đóng gói
│   ├── index.html                # Giao diện chính + toàn bộ logic JS UI, bảng kê, mapping, GDT modal
│   ├── gdt_bridge.js             # ESM Bridge (`GdtDownloaderBridge` / `window.gdtBridge`) gọi Tauri GDT API
│   ├── favicon.ico
│   └── libs/                     # Thư viện vendored offline (jQuery, Luckysheet, SheetJS xlsx, Sortable, Lucide, Tailwind)
├── src-tauri/                    # Backend Rust + cấu hình Tauri Desktop
│   ├── Cargo.toml                # Crates Rust (`tauri 1.6`, `reqwest 0.12`, `tokio`, `quick-xml`, `zip`, ...)
│   ├── Cargo.lock
│   ├── build.rs                  # Thiết lập PATH cho `llvm-mingw` & `.winres-bin` khi build trên Windows
│   ├── tauri.conf.json           # Cấu hình cửa sổ, allowlist (`shell.open`, `dialog.all`), bundle NSIS (`XMLInvoiceParser`)
│   ├── icons/                    # Icon ứng dụng (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico`)
│   └── src/
│       ├── main.rs               # Entrypoint Tauri, WebView2 setup, FileDrop, Shell/Explorer, đăng ký 30 commands
│       ├── xml_parser.rs         # Engine bóc tách XML đa luồng (`quick-xml`), giải mã BOM, khử trùng lặp
│       ├── portable_store.rs     # Lưu/đọc cấu hình portable `XMLInvoiceParser.log` cạnh file `.exe`
│       └── gdt/                  # Module đồng bộ & tải hóa đơn từ Cổng Thuế (`hoadondientu.gdt.gov.vn`)
│           ├── mod.rs            # Export 14 Tauri commands `gdt_*` & đọc XML vừa tải
│           ├── models.rs         # Structs, Enums, `GdtEndpointsConfig`, `RateLimitConfig`, 5 `SYNC_SOURCES`
│           ├── auth.rs           # `GdtClientState`, CookieJar, Chrome 123 headers, Captcha, Login, Check/Prime session
│           ├── query.rs          # Chia lát ngày, Adaptive Splitting, phân trang con trỏ `state`, RSQL, `detail`
│           └── downloader.rs     # Tải ZIP stream (`/export-xml`), kiểm tra MD5/ZIP/XML, concurrency=2
└── AutoXmlViewer/                # Chrome Extension Manifest V3 hỗ trợ xem hóa đơn trực quan trên tracuuhoadon.vn
    ├── manifest.json             # Quyền `storage`, `tabs`, host `file:///*` & `https://tracuuhoadon.vn/*`
    ├── background.js             # Service worker bắt tab `file:///*.xml` và chuyển hướng sang tracuuhoadon.vn
    └── content_tracuu.js         # Tự động giải mã `?auto_xml=<base64>` (hoặc storage) và nạp vào input upload
```

---

## 2. Lệnh Build, Chạy & Kiểm Thử

- **Cài dependencies Node:** `npm install`
- **Chạy chế độ phát triển (Dev):** `npm run dev` (hoặc `npx tauri dev`)
- **Build bản Release + bộ cài NSIS:** `npm run build` (hoặc `npx tauri build`)
  - File thực thi xuất ra tại `src-tauri/target/release/XMLInvoiceParser.exe`
  - Bộ cài NSIS xuất ra tại `src-tauri/target/release/bundle/nsis/XMLInvoiceParser_1.0.0_x64-setup.exe`
- **Chạy unit test Rust:** `cargo test --manifest-path src-tauri/Cargo.toml`
  - Có sẵn unit test trong `xml_parser.rs` (parse XML, `unique_key`, đa luồng) và `portable_store.rs` (auto-create, roundtrip, phục hồi file log lỗi).
- **Lưu ý môi trường build Windows (`src-tauri/build.rs`):**
  - `build.rs` tự thêm `C:\Users\maiph\.llvm-mingw\llvm-mingw-20261104-ucrt-x86_64\bin;C:\Users\maiph\.winres-bin` vào `PATH` để biên dịch resource Windows. Nếu chuyển sang máy khác hoặc dùng MSVC toolchain, cần cập nhật hoặc bỏ đoạn set `PATH` cứng này trong `src-tauri/build.rs`.
  - Khi chạy `cargo test` / `cargo build` trực tiếp bằng GNU toolchain từ shell, cần có thư mục `llvm-mingw\bin` trong `PATH` để các crate phụ thuộc gọi được `dlltool.exe`. Ngoài ra, `windres.exe`/`clang-23` của `llvm-mingw` có thể lỗi đường dẫn chứa dấu tiếng Việt (ví dụ `Tài liệu\...\out\resource.rc` bị biến thành `Tài li?u`) nếu `target/` nằm trong thư mục có ký tự Unicode; khi gặp lỗi này hãy đặt biến môi trường `CARGO_TARGET_DIR` trỏ tới đường dẫn không dấu (ASCII) hoặc đặt repo ở thư mục không dấu.
- **Script tiện ích:**
  - `python download_libs.py`: Tải lại 16 tệp thư viện JS/CSS/font offline vào `dist/libs/`.
  - `python generate_icons.py`: Tạo lại toàn bộ icon trong `src-tauri/icons/`.

---

## 3. Kiến Trúc Chi Tiết Các Phân Hệ

### 3.1. Khởi Động & Tích Hợp Hệ Điều Hành (`src-tauri/src/main.rs`)

1. **Tối ưu WebView2 trên Windows:**
   - `configure_webview2_user_data_folder()`: Gán `WEBVIEW2_USER_DATA_FOLDER` vào `%LOCALAPPDATA%\XMLInvoiceParser_Data`. Nếu phát hiện `EBWebView\lockfile` đang bị khóa bởi tiến trình khác, tự động chuyển sang thư mục riêng theo PID (`XMLInvoiceParser_Data_<pid>`) để tránh lỗi treo/không mở được nhiều cửa sổ.
   - `configure_webview2_gpu_acceleration()`: Bật các cờ `--enable-gpu-rasterization`, `--enable-zero-copy`, `--enable-accelerated-2d-canvas`, `--enable-smooth-scrolling`.
2. **Kéo thả File/Thư mục Native (`tauri::WindowEvent::FileDrop`):**
   - Bắt sự kiện `Hovered`, `Cancelled`, `Dropped` ở tầng native và gọi `window.onTauriFileDropHover(...)` / `window.onTauriFilesDropped(paths)` trên frontend.
3. **Tìm lại đường dẫn XML & Mở Chrome/Explorer:**
   - `resolve_existing_xml_path` + `resolve_batch_paths`: Dò tìm lại file `.xml` theo đường dẫn tuyệt đối, tương đối, `known_roots`, `USERPROFILE` (`Downloads`, `Documents`, `Tài liệu`, `Desktop`), các ổ `C:\..Z:\` (`My Drive`, `HTML`, `Downloads`) với tìm kiếm đệ quy giới hạn độ sâu `3` (tối đa `6000` mục).
   - `show_in_folder`: Gọi `explorer.exe /select,"<path>"` để mở thư mục và tô đen đúng file XML. Nếu file gốc trên đĩa đã bị xóa nhưng còn nội dung `xml_content` trong app, tự khôi phục ra `%USERPROFILE%\Downloads\HoaDonXML_DaLuu\` rồi mở Explorer.
   - `open_invoice_in_chrome`: Tìm `chrome.exe` và mở URL `https://tracuuhoadon.vn/#/?auto_xml=<base64>&file_name=<name>` để extension `AutoXmlViewer` tự nạp hóa đơn.

### 3.2. Engine Bóc Tách XML Đa Luồng (`src-tauri/src/xml_parser.rs`)

- **Giải mã linh hoạt (`decode_xml_bytes`):** Hỗ trợ UTF-16 LE (`FF FE`), UTF-16 BE (`FE FF`), UTF-8 BOM (`EF BB BF`) và UTF-8 thường.
- **Xử lý song song (`parse_xml_inputs_parallel`):**
  - Tự chia lô bằng `std::thread::scope` với số luồng `hw_threads.clamp(1, 16).min(total_to_parse)`, giữ nguyên thứ tự file gốc sau khi thu thập kết quả.
  - Phát sự kiện tiến trình `xml://import-progress` (`{ processed, total, phase: "scanning" | "parsing" | "done" }`).
- **Chuẩn hóa & Bóc tách TT78/NĐ123 (`parse_xml_invoice`):**
  - Sử dụng `quick_xml::Reader` kết hợp hệ thống xếp hạng thẻ ưu tiên (`PrioritizedField`) để hỗ trợ nhiều biến thể XML hóa đơn điện tử tại Việt Nam (thẻ chuẩn `<HDon>`/`<TTChung>`/`<NDHDon>`/`<DSHHDVu>`/`<TToan>` và các thẻ mở rộng trong `<TTKhac>`/`<TTin>`).
  - Tách biệt rõ ngữ cảnh `<NBan>` (bên bán), `<NMua>` (bên mua), `<HHDVu>` (từng dòng hàng hóa/dịch vụ), `<TToan>` (tổng cộng).
  - **Khóa chống trùng lặp (`unique_key`):**
    `{seller_tax_normalized}_{series_normalized}_{number_normalized}` (ví dụ `0317264107_1C24TAA_123`).
  - Hỗ trợ 2 chế độ: nhập mới (báo trùng trong `duplicates`) và **quét bổ sung** (`sync_mode = true` trong `scan_new_xmls_in_dirs`, tự bỏ qua file trùng đường dẫn hoặc trùng `unique_key` với dữ liệu đang có trên UI).

### 3.3. Lưu Trữ Portable (`src-tauri/src/portable_store.rs`)

- Tự động tạo và đồng bộ file **`XMLInvoiceParser.log`** (định dạng JSON) nằm **cùng thư mục với file `.exe`** (`env::current_exe().parent()`).
- Ghi an toàn (atomic write qua `XMLInvoiceParser.log.tmp` rồi `rename`). Nếu file `.log` bị hỏng JSON, tự sao lưu sang `XMLInvoiceParser.log.bak` và khởi tạo lại mặc định.
- Dữ liệu lưu trữ (`PortableAppLog`, camelCase):
  - `version` (`1`), `app` (`"XMLInvoiceParser"`), `updatedAt` (RFC3339)
  - `invoiceColors`: `Map<uniqueKey, hexColor>` (đánh dấu màu dòng hóa đơn)
  - `invoiceNotes`: `Map<uniqueKey, string>` (ghi chú kế toán từng hóa đơn)
  - `savedPresets`: Các mẫu cấu hình cột ánh xạ người dùng tự lưu
  - `activePresetKey`: Mẫu cột đang kích hoạt
  - `currentColumns`: Cấu hình danh sách cột hiện tại

### 3.4. Giao Diện Frontend (`dist/index.html` & `dist/gdt_bridge.js`)

- **100% Offline:** Tất cả thư viện nằm trong `dist/libs/` (không gọi CDN khi chạy app).
- **Shim `window.localforage` trong bộ nhớ (`dist/index.html` dòng 33–81):** Ngăn triệt để lỗi treo IndexedDB trong WebView2 khiến bảng tính Luckysheet bị trắng trang.
- **4 Tab làm việc chính:**
  1. **Bảng kê tổng hợp:** Virtual Windowing render mượt hàng chục nghìn hóa đơn; lọc đa điều kiện kiểu Excel theo từng cột (Sort, ngày, khoảng tiền, tìm kiếm checkbox); lọc liên kết động Tên Bên Mua & MST Bên Mua; chọn nhiều để tô màu / ghi chú / mở thư mục / xóa.
  2. **Chi tiết mặt hàng:** Bóc phẳng toàn bộ dòng hàng `HHDVu` từ các hóa đơn, hỗ trợ autocomplete gợi ý tên mặt hàng khi tìm kiếm.
  3. **File lỗi / Trùng lặp:** Liệt kê chi tiết các file XML không hợp lệ hoặc bị trùng `unique_key` kèm lý do.
  4. **Bảng tính trực tiếp (Luckysheet):** Đổ dữ liệu trực tiếp từ bảng ánh xạ cột sang spreadsheet tương tác có công thức Excel thật (`SUM`, biểu thức công thức tùy biến) và xuất file `.xlsx` nhiều sheet qua `SheetJS` (`xlsx.full.min.js`).
- **Dynamic Column Mapping & Formula Builder:** Cho phép kéo thả sắp xếp cột (`SortableJS`), chọn trường XML (`XML_FIELDS`), định nghĩa cột công thức, xuất/nhập cấu hình JSON, lưu preset vào `XMLInvoiceParser.log`.
- **Popup Xem Chi Tiết Hóa Đơn & Mở Chrome:** Hiển thị đầy đủ thông tin Bên Bán / Bên Mua / Bảng hàng hóa / Tổng thanh toán trong modal, kèm nút mở nhanh trên `tracuuhoadon.vn` qua Chrome + `AutoXmlViewer`.
- **Modal Đồng Bộ Cổng Thuế GDT:**
  - Bước 1: Đăng nhập bằng MST + Mật khẩu + Captcha SVG/PNG, hoặc nạp trực tiếp JWT Token lấy từ trình duyệt (`gdt_set_manual_token`, có sẵn snippet copy cookie `jwt`).
  - Bước 2: Chọn khoảng ngày (hoặc preset tháng này/tháng trước/quý này/năm nay), chiều (`purchase` / `sold` / cả 2), nhóm hóa đơn (Có mã CQT, Không mã CQT, Máy tính tiền SCO + Captcha SCO riêng), lọc `khmshdon`, chọn cấu trúc thư mục lưu (`original_date_sharding` hoặc `hierarchical_by_month_and_direction`), bật/tắt tự động nạp XML vừa tải thẳng vào Bảng kê (`Auto-Ingest` qua `parse_xml_paths`), và Live Console theo dõi tiến trình thời gian thực.

---

## 4. Đặc Tả Kỹ Thuật Kết Nối Cổng Thuế (`src-tauri/src/gdt/`)

### 4.1. Quy Tắc Gateway, WAF F5 & Headers Bắt Buộc

1. **Gateway duy nhất:** Toàn bộ API đi qua **`https://hoadondientu.gdt.gov.vn/api/...`**. *(Cổng `:30000` đã bị đóng trên Internet công cộng — không sử dụng).*
2. **CookieJar & Session Priming:** `GdtClientState` khởi tạo `reqwest::Client` với `.cookie_store(true)` để tự giữ các cookie phiên (`TS01...`, `f5avra...`, `jwt`). Sau khi đăng nhập hoặc nạp manual token, backend gọi `GET /api/security-taxpayer/check-session` để làm ấm phiên.
3. **Browser Emulation Headers (`build_base_headers` / `build_auth_headers`):**
   - Giả lập Chrome 123: `User-Agent`, `Accept: application/json, text/plain, */*`, `Accept-Language: vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7`, `Origin: https://hoadondientu.gdt.gov.vn`, `Referer: https://hoadondientu.gdt.gov.vn/` (hoặc `/tra-cuu/tra-cuu-hoa-don`), `Sec-Ch-Ua*`, `Sec-Fetch-*`, `Cache-Control: no-cache`, `Pragma: no-cache`, `Priority: u=1, i`.
   - **`request-id`**: Sinh mới `Uuid::new_v4()` cho **mỗi request**.
   - **`end-point`**: `/tra-cuu/tra-cuu-hoa-don` (khi đăng nhập là `/`).
   - **`action`**: Chuỗi hành động tiếng Việt đã URL-encode (ví dụ `Đăng nhập`, `Lấy thông tin người nộp thuế`, `vctt/hdon/export-xml`, ...).
   - **`Authorization`**: `Bearer <jwt_token>` (luôn loại bỏ tiền tố `Bearer `, dấu ngoặc kép `"`/`'`, whitespace và decode nếu bị URL-encode).
4. **Chuẩn hóa Captcha:** `cvalue` khi gửi lên `/authenticate` tự động chuyển về chữ thường (`to_lowercase()`) vì `svg-captcha` trên Cổng Thuế phân biệt hoa/thường theo chữ thường.
5. **Quy tắc RSQL `search=` (sống còn với WAF F5):**
   - Chuỗi RSQL: `tdlap=ge=DD/MM/YYYYT00:00:00;tdlap=le=DD/MM/YYYYT23:59:59` + điều kiện `;ttxly==...`, `;khmshdon==...`, `;tthai==...`.
   - **Không encode** các ký tự cấu trúc `=`, `;`, `/`, `:` trong tham số `search=` (chỉ tách/xây chuỗi RSQL thuần); nếu encode thành `%3D`, `%3B` sẽ bị WAF/backend từ chối.

### 4.2. Toàn Bộ Endpoints Cổng Thuế (`GdtEndpointsConfig`)

| Mục đích | Method & URL mặc định |
| :--- | :--- |
| Lấy Captcha (chuẩn & SCO) | `GET https://hoadondientu.gdt.gov.vn/api/captcha` |
| Đăng nhập lấy JWT | `POST https://hoadondientu.gdt.gov.vn/api/security-taxpayer/authenticate` |
| Kiểm tra / Prime phiên | `GET https://hoadondientu.gdt.gov.vn/api/security-taxpayer/check-session` |
| Lấy hồ sơ NNT | `GET https://hoadondientu.gdt.gov.vn/api/security-taxpayer/profile` |
| Danh sách Bán ra (thường) | `GET https://hoadondientu.gdt.gov.vn/api/query/invoices/sold?sort=tdlap:desc&size=50&search=` |
| Danh sách Bán ra (MTT/SCO) | `GET https://hoadondientu.gdt.gov.vn/api/sco-query/invoices/sold?sort=tdlap:desc&size=15&search=` |
| Danh sách Mua vào (thường) | `GET https://hoadondientu.gdt.gov.vn/api/query/invoices/purchase?sort=tdlap:desc&size=50&search=` |
| Danh sách Mua vào (MTT/SCO) | `GET https://hoadondientu.gdt.gov.vn/api/sco-query/invoices/purchase?sort=tdlap:desc&size=15&search=` |
| Chi tiết hóa đơn (`hdhhdvu`) | `GET https://hoadondientu.gdt.gov.vn/api/{query\|sco-query}/invoices/detail` |
| Tải XML gốc (ZIP stream) | `GET https://hoadondientu.gdt.gov.vn/api/{query\|sco-query}/invoices/export-xml?` |

### 4.3. 5 Nguồn Đồng Bộ Chuẩn (`SYNC_SOURCES` trong `models.rs`)

| `config_key` | Chiều | Nhóm (`category`) | `rsql_param` | `max_days` | `page_size` | `requires_captcha` (SCO) |
| :--- | :---: | :--- | :---: | :---: | :---: | :---: |
| `tax_api_sold` | `sold` | `standard_coded` / `standard_uncoded` | *(rỗng)* | `31` (theo tháng) | `50` | Không |
| `tax_api_sold_sco` | `sold` | `pos_cash_register` (MTT) | *(rỗng)* | `10` | `15` | **Có** (`ckey`/`cvalue`) |
| `tax_api_purchase_ttxly_5` | `purchase` | `standard_coded` (Có mã CQT) | `ttxly==5` | `31` (theo tháng) | `50` | Không |
| `tax_api_purchase_ttxly_6` | `purchase` | `standard_uncoded` (Không mã CQT) | `ttxly==6` | `31` (theo tháng) | `50` | Không |
| `tax_api_purchase_sco_ttxly_8` | `purchase` | `pos_cash_register` (MTT) | `ttxly==8` | `10` | `15` | **Có** (`ckey`/`cvalue`) |

**Chiến lược quét & phân trang (`query.rs`):**
- **Mua vào (`purchase`) bắt buộc truyền `ttxly`** (`5`, `6`, `8`) vì Cổng Thuế phân vùng dữ liệu theo `ttxly` và không có tùy chọn "Tất cả".
- **Chia lát ngày & Adaptive Splitting:** Nguồn chuẩn tách theo từng tháng dương lịch (`max_days = 31`); nguồn SCO tách cửa sổ trượt `10` ngày. Nếu trang 1 của lát `> 1` ngày trả về `total > 100`, hệ thống ngắt sớm và tự chia nhỏ lát ngày (`days_per_chunk = max(1, floor(curr_days / ceil(total / 100)))`).
- **Phân trang con trỏ `state`:** Lặp tối đa `500` trang/chunk dựa hoàn toàn vào trường `state` trả về (không dừng sớm khi `datas.len() < page_size` vì Cassandra filter partition có thể trả ít phần tử hơn `size` dù vẫn còn trang tiếp theo).
- **Khử trùng lặp:** Hợp nhất mọi pha qua khóa `build_invoice_key` (`nbmst_khmshdon_khhdon_shdon`).
- **Từ điển tham chiếu:**
  - `khmshdon`: `1` GTGT, `2` Bán hàng, `3` Bán tài sản công, `4` Dự trữ QG, `5` Khác, `6` Phiếu xuất kho/Chứng từ.
  - `ttxly`: `0` Cục Thuế đã nhận, `1` Đang kiểm tra ĐK cấp mã, `2` Từ chối theo lần phát sinh, `3` Đủ ĐK cấp mã, `4` Không đủ ĐK cấp mã, `5` Đã cấp mã, `6` Đã nhận không mã, `7` Đã kiểm tra định kỳ không mã, `8` Đã nhận HĐ có mã từ máy tính tiền.
  - `tthai`: `1` Mới, `2` Thay thế, `3` Điều chỉnh, `4` Đã bị thay thế, `5` Đã bị điều chỉnh, `6` Đã bị hủy.

### 4.4. Luồng Tải File Gốc & Điều Tiết Tốc Độ (`downloader.rs`)

- **Định tuyến & Fallback `query` <-> `sco-query`:** Dựa vào `detect_is_sco` (`explicit_sco || matches!(invoice_detail, 14 | 15 | 16 | 22)` hoặc ký tự thứ 4 của `khhdon` là `'M'` hoặc `khmshdon == 6`). Nếu endpoint ưu tiên trả `404`, tự thử fallback sang endpoint còn lại.
- **Xử lý không có hồ sơ gốc:** Nếu Cổng Thuế trả JSON chứa `"Không tồn tại hồ sơ gốc"` (thường gặp ở hóa đơn bảng tổng hợp xăng dầu, vé, cước...), trả về `XmlStatus::NoRecord` (`3`) và bỏ qua mềm (`no_record += 1`), không crash/không làm văng phiên. *(Lưu ý: API `gdt_get_invoice_detail` đã có sẵn để lấy JSON `hdhhdvu` khi cần, nhưng bản `downloader.rs` hiện tại đánh dấu `NoRecord` chứ chưa tự tổng hợp file XML giả lập từ `/detail`).*
- **Streaming & Xác thực:** Stream từng `10240` bytes ra file tạm `.zip`, kiểm tra magic `PK\x03\x04`, đối chiếu `Content-Length` và `Content-MD5`/`X-Checksum-MD5`, giải nén chọn lọc `.xml`/`.html`/`.pdf`, kiểm tra cú pháp XML bằng `quick-xml`, đặt tên `{YYYY-MM-DD}_{nbmst}_{nmmst}_{khmshdon}{khhdon}_{shdon}.{ext}`.
- **2 Kiểu lưu thư mục (`StorageLayout`):**
  - `original_date_sharding`: `<output_dir>/<username>/<YYYY-MM-DD>/`
  - `hierarchical_by_month_and_direction`: `<output_dir>/<username>/<YYYY>/<MM>/<purchase|sold>/`
- **Rate Limit mặc định (`RateLimitConfig`):**
  - Concurrency tải: `2` luồng (`dlq_semaphore`).
  - Trễ giữa các request: Query `2.5–4.0s`, XML download `2.0–4.0s`, Detail `1.3–2.8s`; nghỉ dài `15–30s` sau mỗi `20` request.
  - Backoff: Query `403/429` chờ `(5, 30, 120)s + jitter`; Query `408/5xx`/lỗi mạng chờ `(2, 6, 18)s + jitter`; Download retry tối đa `4` lần với `(2^attempt * 2).min(30)s`. Nếu nhận `403` liên tiếp `>= 3` lần sẽ phát `gdt://server-blocked`.

---

## 5. Danh Mục Tauri Commands & Events Hiện Hành

### 5.1. Tauri Commands (30 commands đăng ký trong `src-tauri/src/main.rs`)

- **Hệ thống tệp, Shell & XML nội bộ (16 commands):**
  - `pick_xml_files`, `pick_xml_folder`, `read_dropped_paths` (đọc raw `XmlFileEntry`)
  - `pick_and_parse_xml_files`, `pick_and_parse_xml_folder`, `parse_dropped_paths`, `parse_xml_paths`, `scan_new_xmls_in_dirs` (đọc + bóc tách song song trả `BatchParseSummary`)
  - `read_xml_content_by_path`, `resolve_batch_paths`, `show_in_folder`, `open_in_folder`, `open_invoice_in_chrome`
  - `load_portable_log`, `save_portable_log`
  - `gdt_get_default_save_dir` (mặc định `%USERPROFILE%\{Downloads|Documents|Tài liệu}\HoaDonDienTu_GDT`)
- **Cổng Thuế GDT (`src-tauri/src/gdt/mod.rs` — 14 commands):**
  - `gdt_get_captcha(is_sco?)`
  - `gdt_login(username, password, cvalue, ckey)`
  - `gdt_set_manual_token(username, token)`
  - `gdt_check_session(username)`
  - `gdt_get_profile(username)`
  - `gdt_logout(username)`
  - `gdt_update_config(endpoints?, rate_limits?)`
  - `gdt_query_invoices(filter)`
  - `gdt_get_invoice_detail(username, nbmst, khhdon, shdon, khmshdon, is_sco?)`
  - `gdt_download_invoice(request)`
  - `gdt_download_batch(request)`
  - `gdt_cancel_operations()`
  - `gdt_calculate_chunk_hash(invoices)`
  - `gdt_read_downloaded_xmls(paths)`

### 5.2. Tauri Events

- `xml://import-progress` — Tiến trình quét/parse XML nội bộ (`{ processed, total, phase }`).
- `gdt://sync-progress` — Tiến trình quét danh sách hóa đơn từ Cổng Thuế.
- `gdt://download-progress` — Tiến trình tải từng file XML/ZIP (`completed`, `total`, `xml_status`, `xml_path`, ...).
- `gdt://session-expired` — Phát khi Cổng Thuế trả `401 Unauthorized`; frontend xóa token và đưa về Bước 1.
- `gdt://server-blocked` — Phát khi gặp HTTP `403` liên tiếp `>= 3` lần.

---

## 6. Ghi Chú Bảo Trì Cho Developer / AI Model Khác

- **Tauri v1.6 (`tauri.conf.json`)**: Dự án dùng **Tauri v1** (`withGlobalTauri: true`, `window.__TAURI__.invoke` & `window.__TAURI__.event.listen`), **không phải Tauri v2**. Khi sửa `src-tauri`, giữ nguyên API Tauri v1 (`app.path_resolver()`, `tauri::api::dialog::blocking`, `#[tauri::command]`). `dist/gdt_bridge.js` tương thích cả v1 lẫn v2.
- **Không dùng CDN ngoài trong `dist/index.html`:** Mọi thư viện UI phải trỏ về `./libs/...` để app chạy ổn định khi mất mạng.
- **Giữ nguyên shim `window.localforage` trước `luckysheet.umd.js`:** Nếu gỡ bỏ shim này, Luckysheet có nguy cơ bị trắng bảng do IndexedDB trong WebView2.
- **Đồng bộ `portable_store.rs` ↔ `dist/index.html`:** Trường JSON của `PortableAppLog` dùng `camelCase`. Nếu thêm trường mới vào cấu hình lưu portable, cần cập nhật cả `PortableAppLog` (Rust) và `savePortableLog` / `loadPortableLog` (JS).
