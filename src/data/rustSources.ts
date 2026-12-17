import cargoToml from '../../rust-native-linux/Cargo.toml?raw';
import mainRs from '../../rust-native-linux/src/main.rs?raw';
import eventsRs from '../../rust-native-linux/src/events.rs?raw';
import linuxOsRs from '../../rust-native-linux/src/linux_os.rs?raw';
import portableStoreRs from '../../rust-native-linux/src/portable_store.rs?raw';
import excelExportRs from '../../rust-native-linux/src/excel_export.rs?raw';
import gdtModRs from '../../rust-native-linux/src/gdt/mod.rs?raw';
import appUiRs from '../../rust-native-linux/src/ui/app.rs?raw';
import gdtModalRs from '../../rust-native-linux/src/ui/gdt_modal.rs?raw';
import buildAppImageSh from '../../rust-native-linux/packaging/linux/build-appimage.sh?raw';
import desktopEntry from '../../rust-native-linux/packaging/linux/xml-invoice-parser.desktop?raw';
import githubWorkflowYml from '../../.github/workflows/build-linux-appimage.yml?raw';

export interface SourceArtifact {
  id: string;
  path: string;
  title: string;
  category: 'Core Rust' | 'Native GUI' | 'Linux AppImage & CI';
  description: string;
  content: string;
  downloadName: string;
}

export const RUST_NATIVE_ARTIFACTS: SourceArtifact[] = [
  {
    id: 'cargo-toml',
    path: 'rust-native-linux/Cargo.toml',
    title: 'Cargo.toml',
    category: 'Core Rust',
    description: 'Cấu hình 100% Rust Native: eframe/egui 0.31, rustls-tls (không OpenSSL), rfd xdg-portal (không GTK3), rust_xlsxwriter, resvg.',
    content: cargoToml,
    downloadName: 'Cargo.toml',
  },
  {
    id: 'main-rs',
    path: 'rust-native-linux/src/main.rs',
    title: 'src/main.rs',
    category: 'Core Rust',
    description: 'Điểm khởi chạy cửa sổ desktop native Linux (X11 + Wayland) qua eframe::run_native với font tiếng Việt và icon nhúng.',
    content: mainRs,
    downloadName: 'main.rs',
  },
  {
    id: 'events-rs',
    path: 'rust-native-linux/src/events.rs',
    title: 'src/events.rs',
    category: 'Core Rust',
    description: 'Kênh sự kiện EventSink thuần Rust (mpsc) thay thế hoàn toàn Tauri Window::emit và AppHandle::emit_all.',
    content: eventsRs,
    downloadName: 'events.rs',
  },
  {
    id: 'portable-store-rs',
    path: 'rust-native-linux/src/portable_store.rs',
    title: 'src/portable_store.rs',
    category: 'Core Rust',
    description: 'Lưu cấu hình XMLInvoiceParser.log ngay cạnh file .AppImage (qua biến APPIMAGE) hoặc XDG_CONFIG_HOME.',
    content: portableStoreRs,
    downloadName: 'portable_store.rs',
  },
  {
    id: 'linux-os-rs',
    path: 'rust-native-linux/src/linux_os.rs',
    title: 'src/linux_os.rs',
    category: 'Core Rust',
    description: 'Tích hợp Linux chuẩn Freedesktop: xdg-open, tự nạp font tiếng Việt hệ thống/AppDir và giải mã SVG Captcha bằng resvg.',
    content: linuxOsRs,
    downloadName: 'linux_os.rs',
  },
  {
    id: 'excel-export-rs',
    path: 'rust-native-linux/src/excel_export.rs',
    title: 'src/excel_export.rs',
    category: 'Core Rust',
    description: 'Bộ xuất Excel (.xlsx) nhiều sheet thuần Rust bằng rust_xlsxwriter với bộ đánh giá công thức và format tiền tệ VNĐ.',
    content: excelExportRs,
    downloadName: 'excel_export.rs',
  },
  {
    id: 'gdt-mod-rs',
    path: 'rust-native-linux/src/gdt/mod.rs',
    title: 'src/gdt/mod.rs',
    category: 'Core Rust',
    description: 'API kết nối Cổng Thuế GDT (hoadondientu.gdt.gov.vn) thuần async Rust, giữ nguyên 5 nguồn SYNC_SOURCES và WAF headers.',
    content: gdtModRs,
    downloadName: 'mod.rs',
  },
  {
    id: 'ui-app-rs',
    path: 'rust-native-linux/src/ui/app.rs',
    title: 'src/ui/app.rs',
    category: 'Native GUI',
    description: 'Shell giao diện eframe::App 4 tab, kéo thả XML, Tokio runtime nền và hộp thoại tệp native Linux.',
    content: appUiRs,
    downloadName: 'app.rs',
  },
  {
    id: 'ui-gdt-modal-rs',
    path: 'rust-native-linux/src/ui/gdt_modal.rs',
    title: 'src/ui/gdt_modal.rs',
    category: 'Native GUI',
    description: 'Modal 2 bước Đồng bộ Cổng Thuế GDT: Đăng nhập Captcha/JWT, quét 5 nguồn chuẩn, tải ZIP stream và Auto-Ingest.',
    content: gdtModalRs,
    downloadName: 'gdt_modal.rs',
  },
  {
    id: 'build-appimage-sh',
    path: 'rust-native-linux/packaging/linux/build-appimage.sh',
    title: 'build-appimage.sh',
    category: 'Linux AppImage & CI',
    description: 'Script tự động biên dịch release Rust, dựng XMLInvoiceParser.AppDir, nhúng font tiếng Việt và đóng gói .AppImage + SHA256.',
    content: buildAppImageSh,
    downloadName: 'build-appimage.sh',
  },
  {
    id: 'desktop-entry',
    path: 'rust-native-linux/packaging/linux/xml-invoice-parser.desktop',
    title: 'xml-invoice-parser.desktop',
    category: 'Linux AppImage & CI',
    description: 'Desktop Entry chuẩn XDG đăng ký biểu tượng, MIME type XML và danh mục Office/Finance trên Linux.',
    content: desktopEntry,
    downloadName: 'xml-invoice-parser.desktop',
  },
  {
    id: 'github-workflow',
    path: '.github/workflows/build-linux-appimage.yml',
    title: 'build-linux-appimage.yml',
    category: 'Linux AppImage & CI',
    description: 'GitHub Actions tự động chạy cargo test, build bản Linux native trên ubuntu-22.04 và đẩy file .AppImage lên GitHub Releases.',
    content: githubWorkflowYml,
    downloadName: 'build-linux-appimage.yml',
  },
];

export const SAMPLE_XML_FILES: ReadonlyArray<{ fileName: string; content: string }> = [
  {
    fileName: '2026-03-14_0317264107_0101234567_1C26TAA_0000185.xml',
    content: `<?xml version="1.0" encoding="UTF-8"?>
<HDon>
  <DLHDon>
    <TTChung>
      <THDon>Hóa đơn giá trị gia tăng</THDon>
      <KHHDon>1C26TAA</KHHDon>
      <SHDon>0000185</SHDon>
      <NLap>2026-03-14</NLap>
      <HTTToan>CK</HTTToan>
    </TTChung>
    <NDHDon>
      <NBan>
        <Ten>Công ty TNHH Thiết Bị Tin Học Minh Khang</Ten>
        <MST>0317264107</MST>
        <DChi>128 Cách Mạng Tháng 8, Quận 3, TP. Hồ Chí Minh</DChi>
      </NBan>
      <NMua>
        <Ten>Công ty Cổ Phần Giải Pháp Phần Mềm Nam Việt</Ten>
        <MST>0101234567</MST>
        <DChi>45 Duy Tân, Cầu Giấy, Hà Nội</DChi>
      </NMua>
      <DSHHDVu>
        <HHDVu>
          <TChat>1</TChat>
          <STT>1</STT>
          <THHDVu>Máy trạm Linux ThinkPad P14s Gen 5</THHDVu>
          <DVTinh>Chiếc</DVTinh>
          <SLuong>3</SLuong>
          <DGia>26500000</DGia>
          <ThTien>79500000</ThTien>
          <TSuat>8%</TSuat>
          <TThue>6360000</TThue>
        </HHDVu>
        <HHDVu>
          <TChat>1</TChat>
          <STT>2</STT>
          <THHDVu>Màn hình Dell UltraSharp U2724D 27 inch</THHDVu>
          <DVTinh>Chiếc</DVTinh>
          <SLuong>3</SLuong>
          <DGia>8900000</DGia>
          <ThTien>26700000</ThTien>
          <TSuat>8%</TSuat>
          <TThue>2136000</TThue>
        </HHDVu>
      </DSHHDVu>
      <TToan>
        <TgTCThue>106200000</TgTCThue>
        <TgTThue>8496000</TgTThue>
        <TgTTToan>114696000</TgTTToan>
      </TToan>
    </NDHDon>
    <TTKhac>
      <TTin><TTruong>UrlTraCuu</TTruong><DLieu>https://hoadondientu.gdt.gov.vn</DLieu></TTin>
      <TTin><TTruong>MaTraCuu</TTruong><DLieu>MK260314889</DLieu></TTin>
    </TTKhac>
  </DLHDon>
  <MCCQT>00C4F82A1198B70122334455</MCCQT>
</HDon>`,
  },
  {
    fileName: '2026-03-19_0108844219_0101234567_1C26TBB_0001042.xml',
    content: `<?xml version="1.0" encoding="UTF-8"?>
<HDon>
  <DLHDon>
    <TTChung>
      <THDon>Hóa đơn giá trị gia tăng</THDon>
      <KHHDon>1C26TBB</KHHDon>
      <SHDon>0001042</SHDon>
      <NLap>2026-03-19</NLap>
      <HTTToan>TM/CK</HTTToan>
    </TTChung>
    <NDHDon>
      <NBan>
        <Ten>Công ty Cổ Phần Hạ Tầng Đám Mây VNCloud</Ten>
        <MST>0108844219</MST>
        <DChi>Tầng 12, Tòa nhà Keangnam, Nam Từ Liêm, Hà Nội</DChi>
      </NBan>
      <NMua>
        <Ten>Công ty Cổ Phần Giải Pháp Phần Mềm Nam Việt</Ten>
        <MST>0101234567</MST>
        <DChi>45 Duy Tân, Cầu Giấy, Hà Nội</DChi>
      </NMua>
      <DSHHDVu>
        <HHDVu>
          <TChat>1</TChat>
          <STT>1</STT>
          <THHDVu>Thuê cụm máy chủ Build CI Linux (Tháng 03/2026)</THHDVu>
          <DVTinh>Gói</DVTinh>
          <SLuong>1</SLuong>
          <DGia>18500000</DGia>
          <ThTien>18500000</ThTien>
          <TSuat>10%</TSuat>
          <TThue>1850000</TThue>
        </HHDVu>
        <HHDVu>
          <TChat>2</TChat>
          <STT>2</STT>
          <THHDVu>Băng thông lưu trữ Snapshot dự phòng 500GB</THHDVu>
          <DVTinh>Gói</DVTinh>
          <SLuong>1</SLuong>
          <DGia>0</DGia>
          <ThTien>0</ThTien>
          <TSuat>KCT</TSuat>
          <TThue>0</TThue>
        </HHDVu>
      </DSHHDVu>
      <TToan>
        <TgTCThue>18500000</TgTCThue>
        <TgTThue>1850000</TgTThue>
        <TgTTToan>20350000</TgTTToan>
      </TToan>
    </NDHDon>
    <TTKhac>
      <TTin><TTruong>UrlTraCuu</TTruong><DLieu>https://hoadondientu.gdt.gov.vn</DLieu></TTin>
      <TTin><TTruong>MaTraCuu</TTruong><DLieu>VNC260319042</DLieu></TTin>
    </TTKhac>
  </DLHDon>
  <MCCQT>00A9912E3456789012345678</MCCQT>
</HDon>`,
  },
  {
    fileName: '2026-03-22_0309921456_0101234567_2C26MTT_0005110.xml',
    content: `<?xml version="1.0" encoding="UTF-8"?>
<HDon>
  <DLHDon>
    <TTChung>
      <THDon>Hóa đơn bán hàng (Khởi tạo từ máy tính tiền)</THDon>
      <KHHDon>2C26MTT</KHHDon>
      <SHDon>0005110</SHDon>
      <NLap>2026-03-22</NLap>
      <HTTToan>CK</HTTToan>
    </TTChung>
    <NDHDon>
      <NBan>
        <Ten>Công ty TNHH Văn Phòng Phẩm Toàn Phát</Ten>
        <MST>0309921456</MST>
        <DChi>88 Nguyễn Văn Cừ, Quận 5, TP. Hồ Chí Minh</DChi>
      </NBan>
      <NMua>
        <Ten>Công ty Cổ Phần Giải Pháp Phần Mềm Nam Việt</Ten>
        <MST>0101234567</MST>
        <DChi>45 Duy Tân, Cầu Giấy, Hà Nội</DChi>
      </NMua>
      <DSHHDVu>
        <HHDVu>
          <TChat>1</TChat>
          <STT>1</STT>
          <THHDVu>Giấy in A4 Double A 80gsm (Thùng 5 ram)</THHDVu>
          <DVTinh>Thùng</DVTinh>
          <SLuong>12</SLuong>
          <DGia>395000</DGia>
          <ThTien>4740000</ThTien>
          <TSuat>8%</TSuat>
          <TThue>379200</TThue>
        </HHDVu>
        <HHDVu>
          <TChat>1</TChat>
          <STT>2</STT>
          <THHDVu>Mực in Laser Brother TN-2385 chính hãng</THHDVu>
          <DVTinh>Hộp</DVTinh>
          <SLuong>4</SLuong>
          <DGia>680000</DGia>
          <ThTien>2720000</ThTien>
          <TSuat>8%</TSuat>
          <TThue>217600</TThue>
        </HHDVu>
      </DSHHDVu>
      <TToan>
        <TgTCThue>7460000</TgTCThue>
        <TgTThue>596800</TgTThue>
        <TgTTToan>8056800</TgTTToan>
      </TToan>
    </NDHDon>
  </DLHDon>
  <MCCQT>M1-26-0005110-SCO8821</MCCQT>
</HDon>`,
  },
];

export const EXTRA_DEMO_BATCH: ReadonlyArray<{ fileName: string; content: string }> = [
  {
    fileName: '2026-03-25_0317264107_0101234567_1C26TAA_0000185_copy.xml',
    content: SAMPLE_XML_FILES[0].content,
  },
  {
    fileName: '2026-03-26_0315522881_0101234567_1C26TAA_0000319.xml',
    content: `<?xml version="1.0" encoding="UTF-8"?>
<HDon>
  <DLHDon>
    <TTChung>
      <THDon>Hóa đơn giá trị gia tăng</THDon>
      <KHHDon>1C26TAA</KHHDon>
      <SHDon>0000319</SHDon>
      <NLap>2026-03-26</NLap>
      <HTTToan>CK</HTTToan>
    </TTChung>
    <NDHDon>
      <NBan>
        <Ten>Công ty TNHH Dịch Vụ Kế Toán &amp; Kiểm Toán An Tâm</Ten>
        <MST>0315522881</MST>
        <DChi>210 Điện Biên Phủ, Bình Thạnh, TP. Hồ Chí Minh</DChi>
      </NBan>
      <NMua>
        <Ten>Công ty Cổ Phần Giải Pháp Phần Mềm Nam Việt</Ten>
        <MST>0101234567</MST>
        <DChi>45 Duy Tân, Cầu Giấy, Hà Nội</DChi>
      </NMua>
      <DSHHDVu>
        <HHDVu>
          <TChat>1</TChat>
          <STT>1</STT>
          <THHDVu>Dịch vụ soát xét báo cáo thuế GTGT Quý I/2026</THHDVu>
          <DVTinh>Kỳ</DVTinh>
          <SLuong>1</SLuong>
          <DGia>12000000</DGia>
          <ThTien>12000000</ThTien>
          <TSuat>8%</TSuat>
          <TThue>960000</TThue>
        </HHDVu>
      </DSHHDVu>
      <TToan>
        <TgTCThue>12000000</TgTCThue>
        <TgTThue>960000</TgTThue>
        <TgTTToan>12960000</TgTTToan>
      </TToan>
    </NDHDon>
  </DLHDon>
  <MCCQT>00D77219A00031999112</MCCQT>
</HDon>`,
  },
  {
    fileName: 'corrupt_invoice_sample.xml',
    content: `<Document><Note>Không phải XML hóa đơn TT78</Note></Document>`,
  },
];
