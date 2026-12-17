import React, { useState } from 'react';
import { Check, Copy, Download, Terminal } from 'lucide-react';
import { RUST_NATIVE_ARTIFACTS } from '../data/rustSources';

const LOCAL_BUILD_CMD = `cd rust-native-linux
cargo test
chmod +x packaging/linux/build-appimage.sh
./packaging/linux/build-appimage.sh

# Chạy file AppImage vừa đóng gói:
chmod +x dist-linux/XMLInvoiceParser-1.0.0-x86_64.AppImage
./dist-linux/XMLInvoiceParser-1.0.0-x86_64.AppImage`;

export function AppImagePipeline() {
  const [copiedCmd, setCopiedCmd] = useState(false);

  const buildScript = RUST_NATIVE_ARTIFACTS.find((a) => a.id === 'build-appimage-sh');
  const workflowFile = RUST_NATIVE_ARTIFACTS.find((a) => a.id === 'github-workflow');

  const downloadText = (filename: string, content: string) => {
    const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(url);
  };

  const copyBuildCommand = async () => {
    try {
      await navigator.clipboard.writeText(LOCAL_BUILD_CMD);
      setCopiedCmd(true);
      setTimeout(() => setCopiedCmd(false), 1800);
    } catch {
      // Ignore if clipboard unavailable
    }
  };

  return (
    <div className="space-y-6">
      <div className="rounded-lg border border-slate-200 bg-white p-5">
        <h1 className="text-lg font-semibold text-slate-900">
          Đóng gói Linux AppImage & Tự động phát hành lên GitHub
        </h1>
        <p className="mt-1.5 max-w-3xl text-sm leading-relaxed text-slate-600">
          Vì môi trường sandbox web này không có trình biên dịch Rust/AppImage và không giữ khóa xác thực GitHub cá nhân của bạn, dự án đã tích hợp sẵn workflow GitHub Actions (<span className="font-mono text-slate-800">.github/workflows/build-linux-appimage.yml</span>). Khi bạn bấm nút đồng bộ GitHub trong AI Studio để đẩy kho này lên tài khoản <span className="font-mono text-slate-800">maiphunghieu000-debug</span>, GitHub Actions sẽ tự động biên dịch bản Rust Native trên Linux và phát hành tệp <span className="font-mono text-slate-800">XMLInvoiceParser-1.0.0-x86_64.AppImage</span> thẳng vào mục GitHub Releases.
        </p>

        <div className="mt-4 flex flex-wrap items-center gap-3">
          {buildScript && (
            <button
              type="button"
              onClick={() => downloadText(buildScript.downloadName, buildScript.content)}
              className="inline-flex items-center gap-2 rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800 whitespace-nowrap shrink-0"
            >
              <Download className="h-4 w-4" />
              Tải build-appimage.sh
            </button>
          )}
          {workflowFile && (
            <button
              type="button"
              onClick={() => downloadText(workflowFile.downloadName, workflowFile.content)}
              className="inline-flex items-center gap-2 rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50 whitespace-nowrap shrink-0"
            >
              <Download className="h-4 w-4" />
              Tải build-linux-appimage.yml
            </button>
          )}
        </div>
      </div>

      {/* 3-step release pipeline */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="rounded-lg border border-slate-200 bg-white p-5 space-y-2">
          <div className="text-xs font-semibold text-teal-700">Bước 01</div>
          <h2 className="text-sm font-semibold text-slate-900">Push kho mã lên GitHub</h2>
          <p className="text-xs leading-relaxed text-slate-600">
            Sử dụng nút kết nối GitHub trong khung chat AI Studio để đẩy toàn bộ thư mục <span className="font-mono">rust-native-linux/</span>, <span className="font-mono">original-xml-loading/</span> và <span className="font-mono">.github/workflows/</span> lên kho GitHub của bạn.
          </p>
        </div>

        <div className="rounded-lg border border-slate-200 bg-white p-5 space-y-2">
          <div className="text-xs font-semibold text-teal-700">Bước 02</div>
          <h2 className="text-sm font-semibold text-slate-900">GitHub Actions tự build trên Ubuntu</h2>
          <p className="text-xs leading-relaxed text-slate-600">
            Runner <span className="font-mono">ubuntu-22.04</span> tự cài toolchain Rust stable, chạy <span className="font-mono">cargo test</span> (kiểm thử parser XML, portable log và bộ công thức), biên dịch release binary và chạy <span className="font-mono">appimagetool</span>.
          </p>
        </div>

        <div className="rounded-lg border border-slate-200 bg-white p-5 space-y-2">
          <div className="text-xs font-semibold text-teal-700">Bước 03</div>
          <h2 className="text-sm font-semibold text-slate-900">Nhận file .AppImage tại Releases</h2>
          <p className="text-xs leading-relaxed text-slate-600">
            Tệp <span className="font-mono">XMLInvoiceParser-1.0.0-x86_64.AppImage</span> kèm mã kiểm tra <span className="font-mono">.sha256</span> được tự động đính kèm vào GitHub Release <span className="font-mono">linux-appimage-v1.0.0</span>.
          </p>
        </div>
      </div>

      {/* Local Linux build commands */}
      <div className="rounded-lg border border-slate-200 bg-white">
        <div className="flex items-center justify-between border-b border-slate-200 px-4 py-3">
          <div className="flex items-center gap-2 text-sm font-semibold text-slate-900">
            <Terminal className="h-4 w-4 text-slate-500" />
            Lệnh đóng gói AppImage trực tiếp trên máy Linux của bạn
          </div>
          <button
            type="button"
            onClick={() => void copyBuildCommand()}
            className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 whitespace-nowrap shrink-0"
          >
            {copiedCmd ? (
              <>
                <Check className="h-3.5 w-3.5 text-emerald-600" />
                Đã sao chép
              </>
            ) : (
              <>
                <Copy className="h-3.5 w-3.5" />
                Sao chép lệnh
              </>
            )}
          </button>
        </div>
        <pre className="overflow-x-auto bg-slate-950 p-4 font-mono text-xs leading-relaxed text-slate-100 rounded-b-lg">
          <code>{LOCAL_BUILD_CMD}</code>
        </pre>
      </div>
    </div>
  );
}
