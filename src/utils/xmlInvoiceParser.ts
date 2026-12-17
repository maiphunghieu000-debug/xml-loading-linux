export interface ParsedItem {
  stt: string;
  name: string;
  nature: string;
  unit: string;
  qty: number;
  price: number;
  amount: number;
  taxRate: string;
  taxAmount: number;
}

export interface ParsedInvoice {
  fileName: string;
  uniqueKey: string;
  series: string;
  number: string;
  date: string;
  sellerTax: string;
  sellerName: string;
  sellerAddress: string;
  buyerTax: string;
  buyerName: string;
  buyerAddress: string;
  mccqt: string;
  paymentMethod: string;
  invoiceTypeName: string;
  totalBeforeTax: number;
  taxAmount: number;
  totalAmount: number;
  lookupUrl: string;
  lookupCode: string;
  items: ParsedItem[];
}

export interface ParsedErrorFile {
  fileName: string;
  error: string;
}

export interface ParsedDuplicateFile {
  fileName: string;
  uniqueKey: string;
  reason: string;
}

export interface ExportColumnConfig {
  id: string;
  headerName: string;
  type: 'xml' | 'formula';
  dataType: 'text' | 'number' | 'date';
  value: string;
}

export const XML_FIELD_OPTIONS: ReadonlyArray<{
  value: string;
  label: string;
  defaultType: 'text' | 'number' | 'date';
}> = [
  { value: 'inv_number', label: 'Số Hóa Đơn', defaultType: 'text' },
  { value: 'inv_series', label: 'Ký Hiệu', defaultType: 'text' },
  { value: 'inv_date', label: 'Ngày Lập', defaultType: 'date' },
  { value: 'seller_tax', label: 'MST Bên Bán', defaultType: 'text' },
  { value: 'seller_name', label: 'Tên Đơn Vị Bán', defaultType: 'text' },
  { value: 'buyer_tax', label: 'MST Bên Mua', defaultType: 'text' },
  { value: 'buyer_name', label: 'Tên Đơn Vị Mua', defaultType: 'text' },
  { value: 'item_stt', label: 'STT Hàng Hóa', defaultType: 'number' },
  { value: 'item_nature', label: 'Tính Chất (TT78)', defaultType: 'text' },
  { value: 'item_name', label: 'Tên Hàng Hóa / Dịch Vụ', defaultType: 'text' },
  { value: 'item_unit', label: 'Đơn Vị Tính', defaultType: 'text' },
  { value: 'item_qty', label: 'Số Lượng', defaultType: 'number' },
  { value: 'item_price', label: 'Đơn Giá', defaultType: 'number' },
  { value: 'item_amount', label: 'Thành Tiền Chưa Thuế', defaultType: 'number' },
  { value: 'item_taxRate', label: 'Thuế Suất', defaultType: 'text' },
  { value: 'item_taxAmount', label: 'Tiền Thuế GTGT', defaultType: 'number' },
];

export function defaultExportColumns(): ExportColumnConfig[] {
  return [
    { id: 'c1', headerName: 'Số HĐ', type: 'xml', dataType: 'text', value: 'inv_number' },
    { id: 'c2', headerName: 'Ký Hiệu', type: 'xml', dataType: 'text', value: 'inv_series' },
    { id: 'c3', headerName: 'Ngày Lập', type: 'xml', dataType: 'date', value: 'inv_date' },
    { id: 'c4', headerName: 'MST Bán', type: 'xml', dataType: 'text', value: 'seller_tax' },
    { id: 'c5', headerName: 'Tên Hàng Hóa / Dịch Vụ', type: 'xml', dataType: 'text', value: 'item_name' },
    { id: 'c6', headerName: 'ĐVT', type: 'xml', dataType: 'text', value: 'item_unit' },
    { id: 'c7', headerName: 'Số Lượng', type: 'xml', dataType: 'number', value: 'item_qty' },
    { id: 'c8', headerName: 'Đơn Giá', type: 'xml', dataType: 'number', value: 'item_price' },
    { id: 'c9', headerName: 'Thành Tiền', type: 'xml', dataType: 'number', value: 'item_amount' },
    { id: 'c10', headerName: 'Thuế GTGT', type: 'xml', dataType: 'number', value: 'item_taxAmount' },
    {
      id: 'c11',
      headerName: 'Tổng Thanh Toán',
      type: 'formula',
      dataType: 'number',
      value: '{ThanhTien} + {TienThue}',
    },
  ];
}

export function cleanNumber(raw: string): number {
  const cleaned = raw.trim().replace(/\s+/g, '');
  if (!cleaned) return 0;
  const parsed = Number(cleaned.replace(/,/g, ''));
  return Number.isFinite(parsed) ? parsed : 0;
}

export function formatVnd(value: number): string {
  if (!Number.isFinite(value)) return '0';
  return Math.round(value).toLocaleString('vi-VN');
}

export function normalizeUniqueKey(sellerTax: string, series: string, number: string): string {
  const tax = sellerTax.trim().replace(/\s+/g, '').toUpperCase();
  const ser = series.trim().replace(/\s+/g, '').toUpperCase();
  const numNoLeadingZeros = number.trim().replace(/^0+(?=\d)/, '') || number.trim();
  return `${tax}_${ser}_${numNoLeadingZeros}`;
}

function decodeXmlEntities(str: string): string {
  return str
    .replace(/<!\[CDATA\[([\s\S]*?)\]\]>/g, '$1')
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&#(\d+);/g, (_, code) => String.fromCharCode(Number(code)))
    .trim();
}

function extractBlock(xml: string, tagName: string): string {
  const re = new RegExp(`<(?:[a-zA-Z0-9_-]+:)?${tagName}(?:\\s[^>]*)?>([\\s\\S]*?)<\\/(?:[a-zA-Z0-9_-]+:)?${tagName}>`, 'i');
  const m = xml.match(re);
  return m ? m[1] : '';
}

function extractAllBlocks(xml: string, tagName: string): string[] {
  const re = new RegExp(`<(?:[a-zA-Z0-9_-]+:)?${tagName}(?:\\s[^>]*)?>([\\s\\S]*?)<\\/(?:[a-zA-Z0-9_-]+:)?${tagName}>`, 'gi');
  const results: string[] = [];
  let match: RegExpExecArray | null;
  while ((match = re.exec(xml)) !== null) {
    results.push(match[1]);
  }
  return results;
}

function extractTagText(xml: string, tagName: string): string {
  return decodeXmlEntities(extractBlock(xml, tagName));
}

function mapNature(raw: string): string {
  switch (raw.trim()) {
    case '1':
      return 'Hàng hóa, dịch vụ';
    case '2':
      return 'Khuyến mại';
    case '3':
      return 'Chiết khấu thương mại';
    case '4':
      return 'Ghi chú, diễn giải';
    default:
      return raw.trim() || 'Hàng hóa, dịch vụ';
  }
}

function formatDateVN(raw: string): string {
  const m = raw.trim().match(/^(\d{4})-(\d{2})-(\d{2})/);
  if (m) return `${m[3]}/${m[2]}/${m[1]}`;
  return raw.trim();
}

function parseTaxRatePercent(taxRate: string): number {
  const m = taxRate.trim().match(/^(\d+(?:\.\d+)?)%$/);
  return m ? Number(m[1]) / 100 : 0;
}

export function parseTt78Xml(xmlContent: string, fileName: string): ParsedInvoice {
  const trimmed = xmlContent.replace(/^\uFEFF/, '').trim();
  if (!trimmed.startsWith('<') || !/<(?:[a-zA-Z0-9_-]+:)?(HDon|DLHDon|TTChung)\b/i.test(trimmed)) {
    throw new Error('Không phải cấu trúc hóa đơn điện tử XML chuẩn TT78/NĐ123 (thiếu thẻ HDon/DLHDon).');
  }

  const ttChung = extractBlock(trimmed, 'TTChung');
  const ndHDon = extractBlock(trimmed, 'NDHDon') || trimmed;
  const nBan = extractBlock(ndHDon, 'NBan');
  const nMua = extractBlock(ndHDon, 'NMua');
  const tToan = extractBlock(ndHDon, 'TToan');

  const series = extractTagText(ttChung, 'KHHDon');
  const number = extractTagText(ttChung, 'SHDon');
  const date = formatDateVN(extractTagText(ttChung, 'NLap'));
  const invoiceTypeName = extractTagText(ttChung, 'THDon') || 'Hóa đơn giá trị gia tăng';
  const paymentMethod = extractTagText(ttChung, 'HTTToan') || 'TM/CK';

  const sellerName = extractTagText(nBan, 'Ten');
  const sellerTax = extractTagText(nBan, 'MST');
  const sellerAddress = extractTagText(nBan, 'DChi');

  const buyerName = extractTagText(nMua, 'Ten');
  const buyerTax = extractTagText(nMua, 'MST');
  const buyerAddress = extractTagText(nMua, 'DChi');

  const mccqt = extractTagText(trimmed, 'MCCQT');

  if (!number && !sellerTax) {
    throw new Error('Thiếu thông tin định danh tối thiểu (SHDon / MST Bên Bán).');
  }

  const itemBlocks = extractAllBlocks(ndHDon, 'HHDVu');
  const items: ParsedItem[] = itemBlocks.map((block, index) => {
    const stt = extractTagText(block, 'STT') || String(index + 1);
    const name = extractTagText(block, 'THHDVu');
    const nature = mapNature(extractTagText(block, 'TChat'));
    const unit = extractTagText(block, 'DVTinh');
    const qty = cleanNumber(extractTagText(block, 'SLuong'));
    const price = cleanNumber(extractTagText(block, 'DGia'));
    const amount = cleanNumber(extractTagText(block, 'ThTien'));
    const taxRate = extractTagText(block, 'TSuat') || 'KCT';
    const rawTaxAmount = extractTagText(block, 'TThue');
    const taxAmount = rawTaxAmount
      ? cleanNumber(rawTaxAmount)
      : Math.round(amount * parseTaxRatePercent(taxRate));

    return { stt, name, nature, unit, qty, price, amount, taxRate, taxAmount };
  });

  const computedBefore = items.reduce((acc, it) => acc + it.amount, 0);
  const computedTax = items.reduce((acc, it) => acc + it.taxAmount, 0);
  const totalBeforeTax = cleanNumber(extractTagText(tToan, 'TgTCThue')) || computedBefore;
  const taxAmount = cleanNumber(extractTagText(tToan, 'TgTThue')) || computedTax;
  const totalAmount =
    cleanNumber(extractTagText(tToan, 'TgTTToan')) || totalBeforeTax + taxAmount;

  let lookupUrl = '';
  let lookupCode = '';
  for (const ttin of extractAllBlocks(trimmed, 'TTin')) {
    const field = extractTagText(ttin, 'TTruong').toLowerCase();
    const val = extractTagText(ttin, 'DLieu');
    if (field.includes('urltracuu') && val) {
      lookupUrl = val.startsWith('http') ? val : `https://${val}`;
    } else if (field.includes('matracuu') && val) {
      lookupCode = val;
    }
  }

  return {
    fileName,
    uniqueKey: normalizeUniqueKey(sellerTax, series, number),
    series,
    number,
    date,
    sellerTax,
    sellerName,
    sellerAddress,
    buyerTax,
    buyerName,
    buyerAddress,
    mccqt,
    paymentMethod,
    invoiceTypeName,
    totalBeforeTax,
    taxAmount,
    totalAmount,
    lookupUrl,
    lookupCode,
    items,
  };
}

export function evaluateFormula(
  template: string,
  inv: ParsedInvoice,
  item: ParsedItem,
  globalIndex: number,
): string | number {
  const replaced = template
    .replaceAll('{TinhChat}', item.nature)
    .replaceAll('{TenHang}', item.name)
    .replaceAll('{DVT}', item.unit)
    .replaceAll('{SoLuong}', String(item.qty))
    .replaceAll('{DonGia}', String(item.price))
    .replaceAll('{ThanhTien}', String(item.amount))
    .replaceAll('{ThueSuat}', item.taxRate)
    .replaceAll('{TienThue}', String(item.taxAmount))
    .replaceAll('{SoHD}', inv.number)
    .replaceAll('{KyHieu}', inv.series)
    .replaceAll('{NgayLap}', inv.date)
    .replaceAll('{MSTBan}', inv.sellerTax)
    .replaceAll('{TenBan}', inv.sellerName)
    .replaceAll('{MSTMua}', inv.buyerTax)
    .replaceAll('{TenMua}', inv.buyerName)
    .replaceAll('{STTHang}', item.stt)
    .replaceAll('{STT}', String(globalIndex));

  if (/^[\d.\s+\-*/()]+$/.test(replaced)) {
    try {
      return evaluateArithmetic(replaced);
    } catch {
      return replaced;
    }
  }
  return replaced;
}

export function evaluateArithmetic(expr: string): number {
  const tokens = expr.match(/\d+(?:\.\d+)?|[+\-*/()]/g) ?? [];
  let pos = 0;

  const parseAddSub = (): number => {
    let val = parseMulDiv();
    while (pos < tokens.length && (tokens[pos] === '+' || tokens[pos] === '-')) {
      const op = tokens[pos++];
      const rhs = parseMulDiv();
      val = op === '+' ? val + rhs : val - rhs;
    }
    return val;
  };

  const parseMulDiv = (): number => {
    let val = parseUnary();
    while (pos < tokens.length && (tokens[pos] === '*' || tokens[pos] === '/')) {
      const op = tokens[pos++];
      const rhs = parseUnary();
      val = op === '*' ? val * rhs : rhs === 0 ? 0 : val / rhs;
    }
    return val;
  };

  const parseUnary = (): number => {
    if (tokens[pos] === '-') {
      pos++;
      return -parseUnary();
    }
    if (tokens[pos] === '+') {
      pos++;
      return parseUnary();
    }
    return parsePrimary();
  };

  const parsePrimary = (): number => {
    if (tokens[pos] === '(') {
      pos++;
      const v = parseAddSub();
      if (tokens[pos] === ')') pos++;
      return v;
    }
    const num = Number(tokens[pos++]);
    if (!Number.isFinite(num)) throw new Error('Invalid number');
    return num;
  };

  return parseAddSub();
}

export function resolveExportCell(
  col: ExportColumnConfig,
  inv: ParsedInvoice,
  item: ParsedItem,
  globalIndex: number,
): string | number {
  if (col.type === 'formula') {
    return evaluateFormula(col.value, inv, item, globalIndex);
  }
  switch (col.value) {
    case 'inv_number':
      return inv.number;
    case 'inv_series':
      return inv.series;
    case 'inv_date':
      return inv.date;
    case 'seller_tax':
      return inv.sellerTax;
    case 'seller_name':
      return inv.sellerName;
    case 'buyer_tax':
      return inv.buyerTax;
    case 'buyer_name':
      return inv.buyerName;
    case 'item_stt':
      return Number(item.stt) || item.stt;
    case 'item_nature':
      return item.nature;
    case 'item_name':
      return item.name;
    case 'item_unit':
      return item.unit;
    case 'item_qty':
      return item.qty;
    case 'item_price':
      return item.price;
    case 'item_amount':
      return item.amount;
    case 'item_taxRate':
      return item.taxRate;
    case 'item_taxAmount':
      return item.taxAmount;
    default:
      return '';
  }
}

export function buildBatchFromXmlFiles(
  files: ReadonlyArray<{ fileName: string; content: string }>,
  existingKeys: ReadonlySet<string>,
): {
  invoices: ParsedInvoice[];
  duplicates: ParsedDuplicateFile[];
  errors: ParsedErrorFile[];
} {
  const seen = new Set<string>(existingKeys);
  const invoices: ParsedInvoice[] = [];
  const duplicates: ParsedDuplicateFile[] = [];
  const errors: ParsedErrorFile[] = [];

  for (const file of files) {
    try {
      const parsed = parseTt78Xml(file.content, file.fileName);
      if (seen.has(parsed.uniqueKey)) {
        duplicates.push({
          fileName: file.fileName,
          uniqueKey: parsed.uniqueKey,
          reason: `Trùng hóa đơn số ${parsed.number} - Ký hiệu ${parsed.series} (MST ${parsed.sellerTax})`,
        });
      } else {
        seen.add(parsed.uniqueKey);
        invoices.push(parsed);
      }
    } catch (err) {
      errors.push({
        fileName: file.fileName,
        error: err instanceof Error ? err.message : 'Lỗi đọc cấu trúc XML',
      });
    }
  }

  return { invoices, duplicates, errors };
}

export function buildCsvExport(
  invoices: ReadonlyArray<ParsedInvoice>,
  columns: ReadonlyArray<ExportColumnConfig>,
): string {
  const esc = (val: string | number) => {
    const s = String(val);
    if (s.includes(',') || s.includes('"') || s.includes('\n')) {
      return `"${s.replaceAll('"', '""')}"`;
    }
    return s;
  };
  const header = columns.map((c) => esc(c.headerName)).join(',');
  const rows: string[] = [header];
  let idx = 0;
  for (const inv of invoices) {
    for (const item of inv.items) {
      idx++;
      rows.push(columns.map((col) => esc(resolveExportCell(col, inv, item, idx))).join(','));
    }
  }
  return `\uFEFF${rows.join('\n')}`;
}
