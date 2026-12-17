import React, { useState } from 'react';
import { Check, Copy, Download } from 'lucide-react';
import { RUST_NATIVE_ARTIFACTS, SourceArtifact } from '../data/rustSources';

const MIGRATION_MATRIX = [
  {
    layer: 'Giao diện Desktop',
    windowsOriginal: 'Tauri v1.6 + WebView2 + HTML/JS + Luckysheet (11.757 dòng)',
    linuxNative: '100% Rust Native eframe / egui + egui_extras (OpenGL/Glow, X11 & Wayland)',
  },
  {
    layer: 'Xuất bảng tính Excel',
    windowsOriginal: 'SheetJS (xlsx.full.min.js) chạy trong WebView',
    linuxNative: 'rust_xlsxwriter thuần Rust — xuất 2 sheet (.xlsx), công thức SUM & format VNĐ',
  },
  {
    layer: 'Hộp thoại File / Thư mục',
    windowsOriginal: 'tauri::api::dialog::blocking (Win32)',
    linuxNative: 'rfd (xdg-portal) thuần Rust qua D-Bus — không phụ thuộc thư viện C GTK3',
  },
  {
    layer: 'Mạng & Cổng Thuế GDT',
    windowsOriginal: 'reqwest (native-tls) + Tauri AppHandle::emit_all',
    linuxNative: 'reqwest (rustls-tls, không lỗi OpenSSL) + EventSink mpsc thuần Rust',
  },
  {
    layer: 'Giải mã ảnh Captcha SVG',
    windowsOriginal: 'Trình duyệt WebView <img src="data:image/svg+xml">',
    linuxNative: 'resvg + image thuần Rust rasterize trực tiếp sang egui::TextureHandle',
  },
  {
    layer: 'Lưu trữ Portable & OS',
    windowsOriginal: 'XMLInvoiceParser.log cạnh .exe + explorer.exe /select',
    linuxNative: 'XMLInvoiceParser.log cạnh .AppImage (APPIMAGE env) + xdg-open chuẩn Linux',
  },
  {
    layer: 'Đóng gói phát hành',
    windowsOriginal: 'NSIS Setup .exe (Windows x64)',
    linuxNative: 'XMLInvoiceParser-1.0.0-x86_64.AppImage + GitHub Actions auto-release',
  },
];

export function RustCodeExplorer() {
  const [selectedId, setSelectedId] = useState<string>(RUST_NATIVE_ARTIFACTS[0].id);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const selected: SourceArtifact =
    RUST_NATIVE_ARTIFACTS.find((a) => a.id === selectedId) ?? RUST_NATIVE_ARTIFACTS[0];

  const handleCopy = async (artifact: SourceArtifact) => {
    try {
      await navigator.clipboard.writeText(artifact.content);
      setCopiedId(artifact.id);
      setTimeout(() => setCopiedId(null), 1800);
    } catch {
      // Fallback ignored if clipboard blocked in iframe
    }
  };

  const handleDownload = (artifact: SourceArtifact) => {
    const blob = new Blob([artifact.content], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = artifact.downloadName;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="space-y-6">
      <div className="rounded-lg border border-slate-200 bg-white p-5">
        <h1 className="text-lg font-semibold text-slate-900">
          Kiến trúc chuyển đổi sang 100% Rust Native Linux
        </h1>
        <p className="mt-1 text-sm text-slate-600">
          Toàn bộ kho gốc <span className="font-mono text-slate-800">maiphunghieu000-debug/Xml-loading</span> đã được clone vào thư mục <span className="font-mono text-slate-800">original-xml-loading/</span> và viết lại thành ứng dụng thuần Rust không WebView tại <span className="font-mono text-slate-800">rust-native-linux/</span>.
        </p>

        <div className="mt-4 overflow-x-auto">
          <table className="w-full border-collapse text-left text-sm">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50 text-xs font-semibold text-slate-600">
                <th className="px-3 py-2.5 whitespace-nowrap">Phân hệ</th>
                <th className="px-3 py-2.5">Bản gốc Windows (Tauri)</th>
                <th className="px-3 py-2.5">Bản Linux Native (100% Rust)</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {MIGRATION_MATRIX.map((row) => (
                <tr key={row.layer}>
                  <td className="px-3 py-2.5 font-medium text-slate-900 whitespace-nowrap">
                    {row.layer}
                  </td>
                  <td className="px-3 py-2.5 text-xs text-slate-600">{row.windowsOriginal}</td>
                  <td className="px-3 py-2.5 text-xs font-medium text-teal-800">
                    {row.linuxNative}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      {/* Live Source Explorer */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        <div className="rounded-lg border border-slate-200 bg-white p-3 lg:col-span-4">
          <div className="px-2 pb-2 text-xs font-semibold text-slate-500">
            Tệp mã nguồn Rust Native & Đóng gói ({RUST_NATIVE_ARTIFACTS.length})
          </div>
          <nav className="space-y-1" aria-label="Danh sách tệp mã nguồn Rust">
            {RUST_NATIVE_ARTIFACTS.map((item) => {
              const active = item.id === selected.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSelectedId(item.id)}
                  className={`w-full rounded-md px-3 py-2 text-left transition-colors ${
                    active
                      ? 'bg-teal-50 text-teal-900 font-medium'
                      : 'text-slate-700 hover:bg-slate-50'
                  }`}
                >
                  <div className="font-mono text-xs">{item.title}</div>
                  <div className="mt-0.5 text-xs text-slate-500">{item.category}</div>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex flex-col rounded-lg border border-slate-200 bg-white lg:col-span-8">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 px-4 py-3">
            <div>
              <div className="font-mono text-sm font-semibold text-slate-900">{selected.path}</div>
              <div className="mt-0.5 text-xs text-slate-500">{selected.description}</div>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void handleCopy(selected)}
                className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 whitespace-nowrap shrink-0"
              >
                {copiedId === selected.id ? (
                  <>
                    <Check className="h-3.5 w-3.5 text-emerald-600" />
                    Đã chép
                  </>
                ) : (
                  <>
                    <Copy className="h-3.5 w-3.5" />
                    Sao chép
                  </>
                )}
              </button>
              <button
                type="button"
                onClick={() => handleDownload(selected)}
                className="inline-flex items-center gap-1.5 rounded-md bg-slate-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-slate-800 whitespace-nowrap shrink-0"
              >
                <Download className="h-3.5 w-3.5" />
                Tải tệp
              </button>
            </div>
          </div>

          <pre className="max-h-[560px] overflow-auto bg-slate-950 p-4 font-mono text-xs leading-relaxed text-slate-100 rounded-b-lg">
            <code>{selected.content}</code>
          </pre>
        </div>
      </div>
    </div>
  );
}
