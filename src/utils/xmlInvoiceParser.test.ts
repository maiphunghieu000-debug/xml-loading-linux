import test from 'node:test';
import assert from 'node:assert/strict';
import {
  buildBatchFromXmlFiles,
  buildCsvExport,
  defaultExportColumns,
  evaluateArithmetic,
  evaluateFormula,
  normalizeUniqueKey,
  parseTt78Xml,
} from './xmlInvoiceParser';

const SAMPLE_XML = `<?xml version="1.0" encoding="UTF-8"?>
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
          <STT>1</STT>
          <THHDVu><![CDATA[Máy tính xách tay Dell]]></THHDVu>
          <DVTinh>Chiếc</DVTinh>
          <SLuong>2</SLuong>
          <DGia>15000000</DGia>
          <ThTien>30000000</ThTien>
          <TSuat>8%</TSuat>
          <TThue>2400000</TThue>
        </HHDVu>
      </DSHHDVu>
      <TToan>
        <TgTCThue>30000000</TgTCThue>
        <TgTThue>2400000</TgTThue>
        <TgTTToan>32400000</TgTTToan>
      </TToan>
    </NDHDon>
    <TTKhac>
      <TTin><TTruong>UrlTraCuu</TTruong><DLieu>tracuu.example.vn/hd</DLieu></TTin>
      <TTin><TTruong>MaTraCuu</TTruong><DLieu>ABC123XYZ</DLieu></TTin>
    </TTKhac>
  </DLHDon>
  <MCCQT>001122334455</MCCQT>
</HDon>`;

test('parses TT78 XML invoice accurately and builds normalized unique_key', () => {
  const inv = parseTt78Xml(SAMPLE_XML, 'hd_0000123.xml');
  assert.equal(inv.number, '0000123');
  assert.equal(inv.series, '1C24TAA');
  assert.equal(inv.date, '15/05/2024');
  assert.equal(inv.sellerTax, '0317264107');
  assert.equal(inv.sellerName, 'Công ty TNHH Bán Hàng & Thương Mại');
  assert.equal(inv.uniqueKey, '0317264107_1C24TAA_123');
  assert.equal(inv.totalAmount, 32400000);
  assert.equal(inv.items.length, 1);
  assert.equal(inv.items[0].name, 'Máy tính xách tay Dell');
  assert.equal(inv.lookupUrl, 'https://tracuu.example.vn/hd');
  assert.equal(inv.lookupCode, 'ABC123XYZ');
});

test('deduplicates repeated invoices and isolates invalid XML files', () => {
  const batch = buildBatchFromXmlFiles(
    [
      { fileName: 'valid_1.xml', content: SAMPLE_XML },
      { fileName: 'dup_1.xml', content: SAMPLE_XML },
      { fileName: 'broken.xml', content: '<Root><Foo>Invalid</Foo></Root>' },
    ],
    new Set(),
  );
  assert.equal(batch.invoices.length, 1);
  assert.equal(batch.duplicates.length, 1);
  assert.equal(batch.errors.length, 1);
  assert.equal(normalizeUniqueKey('0317264107', '1C24TAA', '0000123'), '0317264107_1C24TAA_123');
});

test('evaluates arithmetic formulas and generates UTF-8 BOM CSV', () => {
  assert.equal(evaluateArithmetic('30000000 + 2400000'), 32400000);
  assert.equal(evaluateArithmetic('(100 + 50) * 2'), 300);

  const inv = parseTt78Xml(SAMPLE_XML, 'hd_0000123.xml');
  const val = evaluateFormula('{ThanhTien} + {TienThue}', inv, inv.items[0], 1);
  assert.equal(val, 32400000);

  const csv = buildCsvExport([inv], defaultExportColumns());
  assert.ok(csv.startsWith('\uFEFF'));
  assert.ok(csv.includes('Máy tính xách tay Dell'));
  assert.ok(csv.includes('32400000'));
});
