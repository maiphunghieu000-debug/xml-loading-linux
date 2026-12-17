import React, { useMemo, useRef, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  Download,
  Eye,
  FilePlus2,
  FolderUp,
  Plus,
  RotateCcw,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import {
  buildBatchFromXmlFiles,
  buildCsvExport,
  defaultExportColumns,
  ExportColumnConfig,
  formatVnd,
  ParsedDuplicateFile,
  ParsedErrorFile,
  ParsedInvoice,
  resolveExportCell,
  XML_FIELD_OPTIONS,
} from '../utils/xmlInvoiceParser';
import { EXTRA_DEMO_BATCH, SAMPLE_XML_FILES } from '../data/rustSources';

type WorkbenchTab = 'summary' | 'items' | 'issues' | 'mapping';

const TAG_SWATCHES = [
  { label: 'Mặc định', hex: '' },
  { label: 'Vàng', hex: '#fef9c3' },
  { label: 'Xanh lá', hex: '#dcfce7' },
  { label: 'Xanh dương', hex: '#dbeafe' },
  { label: 'Hồng đỏ', hex: '#fee2e2' },
];

export function XmlWorkbench() {
  const initialBatch = useMemo(() => buildBatchFromXmlFiles(SAMPLE_XML_FILES, new Set()), []);

  const [activeTab, setActiveTab] = useState<WorkbenchTab>('summary');
  const [invoices, setInvoices] = useState<ParsedInvoice[]>(initialBatch.invoices);
  const [duplicates, setDuplicates] = useState<ParsedDuplicateFile[]>(initialBatch.duplicates);
  const [errors, setErrors] = useState<ParsedErrorFile[]>(initialBatch.errors);
  const [notes, setNotes] = useState<Record<string, string>>({
    '0317264107_1C26TAA_185': 'Đã đối chiếu biên bản giao nhận thiết bị',
  });
  const [rowColors, setRowColors] = useState<Record<string, string>>({});
  const [selectedKeys, setSelectedKeys] = useState<Set<string>>(new Set());
  const [searchQuery, setSearchQuery] = useState('');
  const [itemSearch, setItemSearch] = useState('');
  const [detailInvoice, setDetailInvoice] = useState<ParsedInvoice | null>(null);
  const [columns, setColumns] = useState<ExportColumnConfig[]>(defaultExportColumns);
  const [notice, setNotice] = useState<string>('');
  const [isDragging, setIsDragging] = useState(false);

  const fileInputRef = useRef<HTMLInputElement>(null);

  const ingestFiles = (rawFiles: Array<{ fileName: string; content: string }>) => {
    const existingKeys = new Set(invoices.map((i) => i.uniqueKey));
    const res = buildBatchFromXmlFiles(rawFiles, existingKeys);
    setInvoices((prev) => [...prev, ...res.invoices]);
    setDuplicates((prev) => [...prev, ...res.duplicates]);
    setErrors((prev) => [...prev, ...res.errors]);
    setNotice(
      `Đã xử lý ${rawFiles.length} tệp: +${res.invoices.length} hóa đơn mới, ${res.duplicates.length} trùng lặp, ${res.errors.length} lỗi cấu trúc.`,
    );
  };

  const handleFileList = async (fileList: FileList | null) => {
    if (!fileList || fileList.length === 0) return;
    const loaded: Array<{ fileName: string; content: string }> = [];
    for (const f of Array.from(fileList)) {
      if (!f.name.toLowerCase().endsWith('.xml')) continue;
      const content = await f.text();
      loaded.push({ fileName: f.name, content });
    }
    if (loaded.length === 0) {
      setNotice('Không tìm thấy tệp .xml hợp lệ trong lựa chọn.');
      return;
    }
    ingestFiles(loaded);
  };

  const handleLoadExtraBatch = () => {
    ingestFiles([...EXTRA_DEMO_BATCH]);
  };

  const handleResetDemo = () => {
    const fresh = buildBatchFromXmlFiles(SAMPLE_XML_FILES, new Set());
    setInvoices(fresh.invoices);
    setDuplicates([]);
    setErrors([]);
    setSelectedKeys(new Set());
    setRowColors({});
    setSearchQuery('');
    setItemSearch('');
    setNotice('Đã khôi phục bộ hóa đơn mẫu TT78/NĐ123 ban đầu.');
  };

  const filteredInvoices = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return invoices;
    return invoices.filter((inv) => {
      const note = notes[inv.uniqueKey] ?? '';
      return [
        inv.number,
        inv.series,
        inv.date,
        inv.sellerTax,
        inv.sellerName,
        inv.buyerTax,
        inv.buyerName,
        note,
      ]
        .join(' ')
        .toLowerCase()
        .includes(q);
    });
  }, [invoices, notes, searchQuery]);

  const flatItems = useMemo(() => {
    const q = itemSearch.trim().toLowerCase();
    const list: Array<{ inv: ParsedInvoice; item: ParsedInvoice['items'][number] }> = [];
    for (const inv of invoices) {
      for (const item of inv.items) {
        if (
          q &&
          !`${item.name} ${item.unit} ${inv.number} ${inv.sellerName}`
            .toLowerCase()
            .includes(q)
        ) {
          continue;
        }
        list.push({ inv, item });
      }
    }
    return list;
  }, [invoices, itemSearch]);

  const totals = useMemo(() => {
    return filteredInvoices.reduce(
      (acc, inv) => ({
        beforeTax: acc.beforeTax + inv.totalBeforeTax,
        tax: acc.tax + inv.taxAmount,
        total: acc.total + inv.totalAmount,
      }),
      { beforeTax: 0, tax: 0, total: 0 },
    );
  }, [filteredInvoices]);

  const toggleSelectAll = () => {
    if (
      filteredInvoices.length > 0 &&
      filteredInvoices.every((i) => selectedKeys.has(i.uniqueKey))
    ) {
      setSelectedKeys(new Set());
    } else {
      setSelectedKeys(new Set(filteredInvoices.map((i) => i.uniqueKey)));
    }
  };

  const toggleSelectOne = (key: string) => {
    setSelectedKeys((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const applyColorToSelected = (hex: string) => {
    setRowColors((prev) => {
      const next = { ...prev };
      for (const key of selectedKeys) {
        if (!hex) delete next[key];
        else next[key] = hex;
      }
      return next;
    });
  };

  const deleteSelected = () => {
    setInvoices((prev) => prev.filter((i) => !selectedKeys.has(i.uniqueKey)));
    setSelectedKeys(new Set());
  };

  const handleExportCsv = () => {
    if (invoices.length === 0) return;
    const csv = buildCsvExport(invoices, columns);
    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `BangKeHoaDon_${new Date().toISOString().slice(0, 10)}.csv`;
    a.click();
    URL.revokeObjectURL(url);
    setNotice('Đã xuất bảng kê CSV (UTF-8 BOM) tương thích trực tiếp Excel.');
  };

  const moveColumn = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= columns.length) return;
    setColumns((prev) => {
      const next = [...prev];
      [next[index], next[target]] = [next[target], next[index]];
      return next;
    });
  };

  const updateColumn = (index: number, patch: Partial<ExportColumnConfig>) => {
    setColumns((prev) => prev.map((c, i) => (i === index ? { ...c, ...patch } : c)));
  };

  const addColumn = (type: 'xml' | 'formula') => {
    setColumns((prev) => [
      ...prev,
      {
        id: `col_${Date.now()}`,
        headerName: type === 'formula' ? 'Thành tiền + 15%' : 'Cột XML mới',
        type,
        dataType: type === 'formula' ? 'number' : 'text',
        value: type === 'formula' ? '{ThanhTien} * 1.15' : 'buyer_name',
      },
    ]);
  };

  return (
    <div
      className="space-y-6"
      onDragOver={(e) => {
        e.preventDefault();
        setIsDragging(true);
      }}
      onDragLeave={() => setIsDragging(false)}
      onDrop={(e) => {
        e.preventDefault();
        setIsDragging(false);
        void handleFileList(e.dataTransfer.files);
      }}
    >
      {/* Hidden native file input */}
      <input
        ref={fileInputRef}
        type="file"
        accept=".xml"
        multiple
        className="hidden"
        onChange={(e) => {
          void handleFileList(e.target.files);
          e.target.value = '';
        }}
      />

      {/* Action toolbar & drop banner */}
      <div
        className={`flex flex-wrap items-center justify-between gap-4 rounded-lg border p-4 transition-colors ${
          isDragging
            ? 'border-teal-600 bg-teal-50/70'
            : 'border-slate-200 bg-white'
        }`}
      >
        <div className="space-y-1">
          <h1 className="text-lg font-semibold text-slate-900">
            Trình Bóc Tách Hóa Đơn Điện Tử XML (TT78 / NĐ123)
          </h1>
          <p className="text-sm text-slate-600">
            Kéo thả tệp <span className="font-mono text-slate-800">.xml</span> trực tiếp vào đây hoặc tải lên để kiểm thử logic bóc tách, khử trùng lặp và công thức xuất bảng.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            className="inline-flex items-center gap-2 rounded-md bg-teal-700 px-3.5 py-2 text-sm font-medium text-white transition-colors hover:bg-teal-800 whitespace-nowrap shrink-0"
          >
            <FolderUp className="h-4 w-4" />
            Tải tệp XML
          </button>
          <button
            type="button"
            onClick={handleLoadExtraBatch}
            className="inline-flex items-center gap-2 rounded-md border border-slate-300 bg-white px-3.5 py-2 text-sm font-medium text-slate-700 transition-colors hover:bg-slate-50 whitespace-nowrap shrink-0"
          >
            <FilePlus2 className="h-4 w-4" />
            Nạp gói kiểm thử trùng/lỗi
          </button>
          <button
            type="button"
            onClick={handleResetDemo}
            className="inline-flex items-center gap-1.5 rounded-md border border-slate-200 bg-white px-3 py-2 text-sm font-medium text-slate-600 transition-colors hover:bg-slate-50 whitespace-nowrap shrink-0"
            aria-label="Khôi phục dữ liệu mẫu"
          >
            <RotateCcw className="h-4 w-4" />
            Đặt lại
          </button>
        </div>
      </div>

      {notice && (
        <div className="flex items-center justify-between gap-4 rounded-md border border-teal-200 bg-teal-50/60 px-4 py-2.5 text-sm text-teal-900">
          <span>{notice}</span>
          <button
            type="button"
            onClick={() => setNotice('')}
            className="text-teal-700 hover:text-teal-900"
            aria-label="Đóng thông báo"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      )}

      {/* 4-metric KPI strip with tabular numerals */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <div className="rounded-lg border border-slate-200 bg-white p-4">
          <div className="text-xs font-medium text-slate-500">Hóa đơn hợp lệ</div>
          <div className="mt-1.5 font-mono text-2xl font-semibold tabular-nums text-slate-900">
            {filteredInvoices.length}
          </div>
          <div className="mt-1 text-xs text-slate-500">
            {flatItems.length} dòng hàng hóa · {duplicates.length} trùng · {errors.length} lỗi
          </div>
        </div>
        <div className="rounded-lg border border-slate-200 bg-white p-4">
          <div className="text-xs font-medium text-slate-500">Tổng tiền trước thuế</div>
          <div className="mt-1.5 font-mono text-2xl font-semibold tabular-nums text-slate-900">
            {formatVnd(totals.beforeTax)} đ
          </div>
          <div className="mt-1 text-xs text-slate-500">Cộng dồn TgTCThue theo bộ lọc</div>
        </div>
        <div className="rounded-lg border border-slate-200 bg-white p-4">
          <div className="text-xs font-medium text-slate-500">Tổng tiền thuế GTGT</div>
          <div className="mt-1.5 font-mono text-2xl font-semibold tabular-nums text-slate-900">
            {formatVnd(totals.tax)} đ
          </div>
          <div className="mt-1 text-xs text-slate-500">Hỗ trợ thuế suất 8%, 10%, KCT</div>
        </div>
        <div className="rounded-lg border border-slate-200 bg-white p-4">
          <div className="text-xs font-medium text-slate-500">Tổng cộng thanh toán</div>
          <div className="mt-1.5 font-mono text-2xl font-semibold tabular-nums text-teal-700">
            {formatVnd(totals.total)} đ
          </div>
          <div className="mt-1 text-xs text-slate-500">Chuẩn khóa unique_key chống trùng</div>
        </div>
      </div>

      {/* 4 Tabs Navigation */}
      <div className="rounded-lg border border-slate-200 bg-white">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 px-4 pt-3">
          <div className="flex flex-wrap items-center gap-1" role="tablist" aria-label="Chế độ xem hóa đơn">
            {(
              [
                ['summary', `Bảng kê tổng hợp (${invoices.length})`],
                ['items', `Chi tiết mặt hàng (${flatItems.length})`],
                ['issues', `File lỗi / Trùng lặp (${errors.length + duplicates.length})`],
                ['mapping', 'Cấu hình cột & Xuất bảng'],
              ] as const
            ).map(([key, label]) => {
              const active = activeTab === key;
              return (
                <button
                  key={key}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setActiveTab(key)}
                  className={`border-b-2 px-3.5 pb-3 pt-1 text-sm font-medium transition-colors whitespace-nowrap shrink-0 ${
                    active
                      ? 'border-teal-700 text-teal-800'
                      : 'border-transparent text-slate-600 hover:text-slate-900'
                  }`}
                >
                  {label}
                </button>
              );
            })}
          </div>

          <div className="pb-2.5">
            <button
              type="button"
              onClick={handleExportCsv}
              className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-50 whitespace-nowrap shrink-0"
            >
              <Download className="h-3.5 w-3.5" />
              Xuất CSV (Excel)
            </button>
          </div>
        </div>

        {/* Tab 1: Bảng kê tổng hợp */}
        {activeTab === 'summary' && (
          <div className="p-4 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="relative w-full max-w-md">
                <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
                <input
                  type="text"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder="Tìm số HĐ, ký hiệu, MST, tên đơn vị bán/mua, ghi chú..."
                  aria-label="Tìm kiếm hóa đơn"
                  className="w-full rounded-md border border-slate-300 bg-white py-2 pl-9 pr-3 text-sm text-slate-900 placeholder:text-slate-400 focus:border-teal-600 focus:outline-none focus:ring-1 focus:ring-teal-600"
                />
              </div>

              {selectedKeys.size > 0 && (
                <div className="flex flex-wrap items-center gap-2 text-xs text-slate-600">
                  <span className="font-medium text-slate-800">
                    Đã chọn {selectedKeys.size} dòng:
                  </span>
                  {TAG_SWATCHES.map((sw) => (
                    <button
                      key={sw.label}
                      type="button"
                      onClick={() => applyColorToSelected(sw.hex)}
                      className="rounded border border-slate-300 px-2 py-1 text-xs font-medium text-slate-700 hover:bg-slate-100 whitespace-nowrap shrink-0"
                    >
                      {sw.label}
                    </button>
                  ))}
                  <button
                    type="button"
                    onClick={deleteSelected}
                    className="inline-flex items-center gap-1 rounded border border-red-200 bg-red-50 px-2.5 py-1 text-xs font-medium text-red-700 hover:bg-red-100 whitespace-nowrap shrink-0"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    Xóa đã chọn
                  </button>
                </div>
              )}
            </div>

            {filteredInvoices.length === 0 ? (
              <div className="py-12 text-center text-sm text-slate-500">
                Không có hóa đơn nào khớp điều kiện tìm kiếm.
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full border-collapse text-left text-sm">
                  <thead>
                    <tr className="border-b border-slate-200 bg-slate-50 text-xs font-semibold text-slate-600">
                      <th className="w-9 px-2.5 py-2.5">
                        <input
                          type="checkbox"
                          aria-label="Chọn tất cả hóa đơn"
                          checked={
                            filteredInvoices.length > 0 &&
                            filteredInvoices.every((i) => selectedKeys.has(i.uniqueKey))
                          }
                          onChange={toggleSelectAll}
                          className="h-4 w-4 rounded border-slate-300 accent-teal-700"
                        />
                      </th>
                      <th className="px-2.5 py-2.5 whitespace-nowrap">Ngày lập</th>
                      <th className="px-2.5 py-2.5 whitespace-nowrap">Số HĐ</th>
                      <th className="px-2.5 py-2.5">Bên bán</th>
                      <th className="px-2.5 py-2.5 text-right whitespace-nowrap">Trước thuế</th>
                      <th className="px-2.5 py-2.5 text-right whitespace-nowrap">Thuế GTGT</th>
                      <th className="px-2.5 py-2.5 text-right whitespace-nowrap">Tổng cộng</th>
                      <th className="w-40 px-2.5 py-2.5 whitespace-nowrap">Ghi chú</th>
                      <th className="w-24 px-2.5 py-2.5 text-right whitespace-nowrap">Thao tác</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {filteredInvoices.map((inv) => {
                      const bg = rowColors[inv.uniqueKey];
                      return (
                        <tr
                          key={inv.uniqueKey}
                          style={bg ? { backgroundColor: bg } : undefined}
                          className="hover:bg-slate-50/80 transition-colors"
                        >
                          <td className="px-2.5 py-2.5">
                            <input
                              type="checkbox"
                              aria-label={`Chọn hóa đơn ${inv.number}`}
                              checked={selectedKeys.has(inv.uniqueKey)}
                              onChange={() => toggleSelectOne(inv.uniqueKey)}
                              className="h-4 w-4 rounded border-slate-300 accent-teal-700"
                            />
                          </td>
                          <td className="px-2.5 py-2.5 font-mono text-xs tabular-nums text-slate-700 whitespace-nowrap">
                            {inv.date}
                          </td>
                          <td className="px-2.5 py-2.5 whitespace-nowrap">
                            <div className="font-mono text-xs font-semibold tabular-nums text-slate-900">
                              {inv.number}
                            </div>
                            <div className="font-mono text-xs text-slate-500">{inv.series}</div>
                          </td>
                          <td className="max-w-[230px] px-2.5 py-2.5">
                            <div className="truncate font-medium text-slate-900" title={inv.sellerName}>
                              {inv.sellerName}
                            </div>
                            <div className="font-mono text-xs text-slate-500 whitespace-nowrap">
                              MST {inv.sellerTax} · {inv.items.length} hàng
                            </div>
                          </td>
                          <td className="px-2.5 py-2.5 text-right font-mono text-xs tabular-nums text-slate-700 whitespace-nowrap">
                            {formatVnd(inv.totalBeforeTax)}
                          </td>
                          <td className="px-2.5 py-2.5 text-right font-mono text-xs tabular-nums text-slate-700 whitespace-nowrap">
                            {formatVnd(inv.taxAmount)}
                          </td>
                          <td className="px-2.5 py-2.5 text-right font-mono text-xs font-semibold tabular-nums text-slate-900 whitespace-nowrap">
                            {formatVnd(inv.totalAmount)}
                          </td>
                          <td className="w-40 px-2.5 py-2.5">
                            <input
                              type="text"
                              value={notes[inv.uniqueKey] ?? ''}
                              onChange={(e) =>
                                setNotes((prev) => ({
                                  ...prev,
                                  [inv.uniqueKey]: e.target.value,
                                }))
                              }
                              placeholder="Nhập ghi chú..."
                              aria-label={`Ghi chú cho hóa đơn ${inv.number}`}
                              className="w-full rounded border border-slate-200 bg-white/90 px-2 py-1 text-xs text-slate-800 focus:border-teal-600 focus:outline-none"
                            />
                          </td>
                          <td className="w-24 px-2.5 py-2.5 text-right whitespace-nowrap">
                            <button
                              type="button"
                              onClick={() => setDetailInvoice(inv)}
                              className="inline-flex items-center gap-1 rounded border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 whitespace-nowrap shrink-0"
                            >
                              <Eye className="h-3.5 w-3.5" />
                              Chi tiết
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}

        {/* Tab 2: Chi tiết mặt hàng */}
        {activeTab === 'items' && (
          <div className="p-4 space-y-4">
            <div className="relative max-w-md">
              <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
              <input
                type="text"
                value={itemSearch}
                onChange={(e) => setItemSearch(e.target.value)}
                placeholder="Lọc theo tên hàng hóa, đơn vị tính, số HĐ, bên bán..."
                aria-label="Tìm kiếm mặt hàng"
                className="w-full rounded-md border border-slate-300 bg-white py-2 pl-9 pr-3 text-sm text-slate-900 placeholder:text-slate-400 focus:border-teal-600 focus:outline-none focus:ring-1 focus:ring-teal-600"
              />
            </div>

            <div className="overflow-x-auto">
              <table className="w-full border-collapse text-left text-sm">
                <thead>
                  <tr className="border-b border-slate-200 bg-slate-50 text-xs font-semibold text-slate-600">
                    <th className="px-3 py-2.5">Số HĐ / Ngày</th>
                    <th className="px-3 py-2.5">Tên hàng hóa / dịch vụ</th>
                    <th className="px-3 py-2.5">Tính chất</th>
                    <th className="px-3 py-2.5">ĐVT</th>
                    <th className="px-3 py-2.5 text-right">SL</th>
                    <th className="px-3 py-2.5 text-right">Đơn giá</th>
                    <th className="px-3 py-2.5 text-right">Thành tiền</th>
                    <th className="px-3 py-2.5 text-right">Thuế suất</th>
                    <th className="px-3 py-2.5 text-right">Tiền thuế</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {flatItems.map(({ inv, item }, idx) => (
                    <tr key={`${inv.uniqueKey}_${idx}`} className="hover:bg-slate-50/80">
                      <td className="px-3 py-2.5 whitespace-nowrap">
                        <div className="font-mono text-xs font-medium text-slate-900">
                          {inv.number}
                        </div>
                        <div className="font-mono text-xs text-slate-500">{inv.date}</div>
                      </td>
                      <td className="px-3 py-2.5">
                        <div className="font-medium text-slate-900">{item.name}</div>
                        <div className="text-xs text-slate-500">{inv.sellerName}</div>
                      </td>
                      <td className="px-3 py-2.5 text-xs text-slate-600 whitespace-nowrap">
                        {item.nature}
                      </td>
                      <td className="px-3 py-2.5 text-xs text-slate-700 whitespace-nowrap">
                        {item.unit}
                      </td>
                      <td className="px-3 py-2.5 text-right font-mono text-xs tabular-nums">
                        {item.qty}
                      </td>
                      <td className="px-3 py-2.5 text-right font-mono text-xs tabular-nums">
                        {formatVnd(item.price)}
                      </td>
                      <td className="px-3 py-2.5 text-right font-mono text-xs font-medium tabular-nums text-slate-900">
                        {formatVnd(item.amount)}
                      </td>
                      <td className="px-3 py-2.5 text-right font-mono text-xs text-slate-600">
                        {item.taxRate}
                      </td>
                      <td className="px-3 py-2.5 text-right font-mono text-xs tabular-nums text-slate-700">
                        {formatVnd(item.taxAmount)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* Tab 3: File lỗi / Trùng lặp */}
        {activeTab === 'issues' && (
          <div className="grid grid-cols-1 gap-6 p-4 lg:grid-cols-2">
            <div className="space-y-3">
              <h2 className="text-sm font-semibold text-red-700">
                Tệp XML lỗi cấu trúc ({errors.length})
              </h2>
              {errors.length === 0 ? (
                <p className="rounded-md border border-slate-200 bg-slate-50 p-4 text-sm text-slate-500">
                  Chưa có tệp XML lỗi. Bấm &ldquo;Nạp gói kiểm thử trùng/lỗi&rdquo; để kiểm tra cơ chế bắt lỗi TT78.
                </p>
              ) : (
                <div className="divide-y divide-slate-200 rounded-md border border-red-200 bg-white">
                  {errors.map((err, i) => (
                    <div key={`${err.fileName}_${i}`} className="p-3">
                      <div className="font-mono text-xs font-semibold text-slate-900">
                        {err.fileName}
                      </div>
                      <div className="mt-1 text-xs text-red-700">{err.error}</div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="space-y-3">
              <h2 className="text-sm font-semibold text-amber-700">
                Hóa đơn trùng lặp theo unique_key ({duplicates.length})
              </h2>
              {duplicates.length === 0 ? (
                <p className="rounded-md border border-slate-200 bg-slate-50 p-4 text-sm text-slate-500">
                  Không phát hiện hóa đơn trùng khóa định danh.
                </p>
              ) : (
                <div className="divide-y divide-slate-200 rounded-md border border-amber-200 bg-white">
                  {duplicates.map((dup, i) => (
                    <div key={`${dup.uniqueKey}_${i}`} className="p-3">
                      <div className="font-mono text-xs font-semibold text-slate-900">
                        {dup.fileName}
                      </div>
                      <div className="mt-1 text-xs text-amber-800">{dup.reason}</div>
                      <div className="mt-0.5 font-mono text-xs text-slate-500">
                        Key: {dup.uniqueKey}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        {/* Tab 4: Cấu hình cột & Xuất bảng */}
        {activeTab === 'mapping' && (
          <div className="space-y-5 p-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-sm font-semibold text-slate-900">
                  Ánh xạ cột & Công thức xuất Excel ({columns.length} cột)
                </h2>
                <p className="text-xs text-slate-500">
                  Hỗ trợ biến công thức {'{ThanhTien}'}, {'{TienThue}'}, {'{SoLuong}'}, {'{DonGia}'} giống hệt engine <span className="font-mono">excel_export.rs</span> trên Linux Native.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => addColumn('xml')}
                  className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 whitespace-nowrap shrink-0"
                >
                  <Plus className="h-3.5 w-3.5" />
                  Thêm cột XML
                </button>
                <button
                  type="button"
                  onClick={() => addColumn('formula')}
                  className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 whitespace-nowrap shrink-0"
                >
                  <Plus className="h-3.5 w-3.5" />
                  Thêm cột công thức
                </button>
              </div>
            </div>

            <div className="space-y-2">
              {columns.map((col, idx) => (
                <div
                  key={col.id}
                  className="grid grid-cols-1 gap-2 rounded-md border border-slate-200 bg-slate-50/70 p-2.5 md:grid-cols-12 md:items-center"
                >
                  <div className="flex items-center gap-1 md:col-span-1">
                    <button
                      type="button"
                      onClick={() => moveColumn(idx, -1)}
                      disabled={idx === 0}
                      aria-label={`Di chuyển cột ${col.headerName} lên`}
                      className="rounded border border-slate-200 bg-white p-1 text-slate-600 disabled:opacity-30"
                    >
                      <ArrowUp className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => moveColumn(idx, 1)}
                      disabled={idx === columns.length - 1}
                      aria-label={`Di chuyển cột ${col.headerName} xuống`}
                      className="rounded border border-slate-200 bg-white p-1 text-slate-600 disabled:opacity-30"
                    >
                      <ArrowDown className="h-3.5 w-3.5" />
                    </button>
                  </div>

                  <input
                    type="text"
                    value={col.headerName}
                    onChange={(e) => updateColumn(idx, { headerName: e.target.value })}
                    aria-label="Tên tiêu đề cột"
                    className="rounded border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-900 md:col-span-3"
                  />

                  <select
                    value={col.type}
                    onChange={(e) =>
                      updateColumn(idx, {
                        type: e.target.value as 'xml' | 'formula',
                        value:
                          e.target.value === 'formula' ? '{ThanhTien} + {TienThue}' : 'item_name',
                      })
                    }
                    aria-label="Loại cột"
                    className="rounded border border-slate-300 bg-white px-2 py-1.5 text-xs text-slate-800 md:col-span-2"
                  >
                    <option value="xml">Trường XML</option>
                    <option value="formula">Công thức</option>
                  </select>

                  {col.type === 'xml' ? (
                    <select
                      value={col.value}
                      onChange={(e) => updateColumn(idx, { value: e.target.value })}
                      aria-label="Chọn trường XML"
                      className="rounded border border-slate-300 bg-white px-2 py-1.5 text-xs text-slate-800 md:col-span-5"
                    >
                      {XML_FIELD_OPTIONS.map((opt) => (
                        <option key={opt.value} value={opt.value}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <input
                      type="text"
                      value={col.value}
                      onChange={(e) => updateColumn(idx, { value: e.target.value })}
                      aria-label="Biểu thức công thức"
                      className="rounded border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900 md:col-span-5"
                    />
                  )}

                  <div className="flex justify-end md:col-span-1">
                    <button
                      type="button"
                      onClick={() => setColumns((prev) => prev.filter((_, i) => i !== idx))}
                      aria-label={`Xóa cột ${col.headerName}`}
                      className="rounded border border-red-200 bg-white p-1.5 text-red-600 hover:bg-red-50"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>

            {/* Live Preview Spreadsheet */}
            <div className="space-y-2">
              <div className="text-xs font-semibold text-slate-700">
                Xem trước bảng xuất ({flatItems.length} dòng × {columns.length} cột)
              </div>
              <div className="overflow-x-auto rounded-md border border-slate-200">
                <table className="w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="border-b border-slate-200 bg-slate-900 text-white">
                      {columns.map((col) => (
                        <th key={col.id} className="px-3 py-2 font-medium whitespace-nowrap">
                          {col.headerName}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100 bg-white">
                    {flatItems.map(({ inv, item }, rIdx) => (
                      <tr key={`${inv.uniqueKey}_preview_${rIdx}`} className="hover:bg-slate-50">
                        {columns.map((col) => {
                          const v = resolveExportCell(col, inv, item, rIdx + 1);
                          const isNum = typeof v === 'number';
                          return (
                            <td
                              key={col.id}
                              className={`px-3 py-2 whitespace-nowrap ${
                                isNum ? 'text-right font-mono tabular-nums text-slate-900' : 'text-slate-700'
                              }`}
                            >
                              {isNum ? formatVnd(v) : v}
                            </td>
                          );
                        })}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Invoice Detail Modal */}
      {detailInvoice && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4"
          role="dialog"
          aria-modal="true"
          aria-label={`Chi tiết hóa đơn ${detailInvoice.number}`}
        >
          <div className="max-h-[85vh] w-full max-w-3xl overflow-y-auto rounded-lg border border-slate-200 bg-white shadow-xl">
            <div className="flex items-center justify-between border-b border-slate-200 px-5 py-3.5">
              <div>
                <h2 className="text-base font-semibold text-slate-900">
                  {detailInvoice.invoiceTypeName} · Số {detailInvoice.number}
                </h2>
                <div className="mt-0.5 font-mono text-xs text-slate-500">
                  Ký hiệu {detailInvoice.series} · Ngày {detailInvoice.date} · MCCQT{' '}
                  {detailInvoice.mccqt || 'Không mã'}
                </div>
              </div>
              <button
                type="button"
                onClick={() => setDetailInvoice(null)}
                aria-label="Đóng cửa sổ chi tiết"
                className="rounded-md p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-900"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="space-y-5 p-5">
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3.5 text-xs space-y-1">
                  <div className="font-semibold text-slate-700">Đơn vị bán hàng</div>
                  <div className="text-sm font-medium text-slate-900">{detailInvoice.sellerName}</div>
                  <div className="font-mono text-slate-600">MST: {detailInvoice.sellerTax}</div>
                  <div className="text-slate-600">{detailInvoice.sellerAddress}</div>
                </div>
                <div className="rounded-md border border-slate-200 bg-slate-50 p-3.5 text-xs space-y-1">
                  <div className="font-semibold text-slate-700">Đơn vị mua hàng</div>
                  <div className="text-sm font-medium text-slate-900">{detailInvoice.buyerName}</div>
                  <div className="font-mono text-slate-600">MST: {detailInvoice.buyerTax}</div>
                  <div className="text-slate-600">{detailInvoice.buyerAddress}</div>
                </div>
              </div>

              <div className="overflow-x-auto rounded-md border border-slate-200">
                <table className="w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="border-b border-slate-200 bg-slate-50 font-semibold text-slate-600">
                      <th className="px-3 py-2">STT</th>
                      <th className="px-3 py-2">Tên hàng hóa / dịch vụ</th>
                      <th className="px-3 py-2">ĐVT</th>
                      <th className="px-3 py-2 text-right">SL</th>
                      <th className="px-3 py-2 text-right">Đơn giá</th>
                      <th className="px-3 py-2 text-right">Thành tiền</th>
                      <th className="px-3 py-2 text-right">Thuế</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {detailInvoice.items.map((it, idx) => (
                      <tr key={idx}>
                        <td className="px-3 py-2 font-mono">{it.stt}</td>
                        <td className="px-3 py-2 font-medium text-slate-900">{it.name}</td>
                        <td className="px-3 py-2">{it.unit}</td>
                        <td className="px-3 py-2 text-right font-mono tabular-nums">{it.qty}</td>
                        <td className="px-3 py-2 text-right font-mono tabular-nums">
                          {formatVnd(it.price)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono tabular-nums">
                          {formatVnd(it.amount)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono tabular-nums">{it.taxRate}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-200 pt-3 text-sm">
                <div className="font-mono text-xs text-slate-500">
                  Tệp: {detailInvoice.fileName}
                </div>
                <div className="flex flex-wrap items-center gap-4 font-mono text-xs tabular-nums">
                  <span>Trước thuế: {formatVnd(detailInvoice.totalBeforeTax)} đ</span>
                  <span>Thuế: {formatVnd(detailInvoice.taxAmount)} đ</span>
                  <span className="font-semibold text-teal-700">
                    Tổng cộng: {formatVnd(detailInvoice.totalAmount)} đ
                  </span>
                </div>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
