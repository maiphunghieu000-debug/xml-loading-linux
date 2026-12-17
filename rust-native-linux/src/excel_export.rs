use crate::xml_parser::{ParsedInvoice, ParsedItem};
use rust_xlsxwriter::{Color, Format, FormatAlign, Workbook};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportColumnConfig {
    pub header_name: String,
    /// `"xml"` or `"formula"`
    #[serde(rename = "type")]
    pub col_type: String,
    /// `"text"`, `"number"`, `"date"`, `"auto"`
    pub data_type: String,
    /// XML field key (e.g. `"item_name"`, `"inv_number"`) or formula template (e.g. `"{ThanhTien} + {TienThue}"`)
    pub value: String,
}

pub const XML_FIELD_OPTIONS: &[(&str, &str, &str)] = &[
    ("item_stt", "STT hàng hóa trong HĐ (XML)", "number"),
    ("item_nature", "Tính chất hàng hóa (TT78)", "text"),
    ("item_name", "Tên hàng hóa / dịch vụ", "text"),
    ("item_unit", "Đơn vị tính", "text"),
    ("item_qty", "Số lượng", "number"),
    ("item_price", "Đơn giá", "number"),
    ("item_amount", "Thành tiền chưa thuế", "number"),
    ("item_taxRate", "Thuế suất", "text"),
    ("item_taxAmount", "Tiền thuế GTGT", "number"),
    ("inv_number", "Số Hóa Đơn (Giữ số 0 đầu)", "text"),
    ("inv_series", "Ký Hiệu", "text"),
    ("inv_date", "Ngày Lập (DD/MM/YYYY)", "date"),
    ("seller_tax", "MST Bên Bán (Giữ số 0 đầu)", "text"),
    ("seller_name", "Tên Đơn Vị Bán", "text"),
    ("buyer_tax", "MST Bên Mua (Giữ số 0 đầu)", "text"),
    ("buyer_name", "Tên Đơn Vị Mua", "text"),
];

pub fn default_export_columns() -> Vec<ExportColumnConfig> {
    vec![
        ExportColumnConfig {
            header_name: "Số Hóa Đơn".into(),
            col_type: "xml".into(),
            data_type: "text".into(),
            value: "inv_number".into(),
        },
        ExportColumnConfig {
            header_name: "Ký Hiệu".into(),
            col_type: "xml".into(),
            data_type: "text".into(),
            value: "inv_series".into(),
        },
        ExportColumnConfig {
            header_name: "Ngày Lập".into(),
            col_type: "xml".into(),
            data_type: "date".into(),
            value: "inv_date".into(),
        },
        ExportColumnConfig {
            header_name: "MST Bên Bán".into(),
            col_type: "xml".into(),
            data_type: "text".into(),
            value: "seller_tax".into(),
        },
        ExportColumnConfig {
            header_name: "Tên Đơn Vị Bán".into(),
            col_type: "xml".into(),
            data_type: "text".into(),
            value: "seller_name".into(),
        },
        ExportColumnConfig {
            header_name: "Tên Hàng Hóa / Dịch Vụ".into(),
            col_type: "xml".into(),
            data_type: "text".into(),
            value: "item_name".into(),
        },
        ExportColumnConfig {
            header_name: "ĐVT".into(),
            col_type: "xml".into(),
            data_type: "text".into(),
            value: "item_unit".into(),
        },
        ExportColumnConfig {
            header_name: "Số Lượng".into(),
            col_type: "xml".into(),
            data_type: "number".into(),
            value: "item_qty".into(),
        },
        ExportColumnConfig {
            header_name: "Đơn Giá".into(),
            col_type: "xml".into(),
            data_type: "number".into(),
            value: "item_price".into(),
        },
        ExportColumnConfig {
            header_name: "Thành Tiền Chưa Thuế".into(),
            col_type: "xml".into(),
            data_type: "number".into(),
            value: "item_amount".into(),
        },
        ExportColumnConfig {
            header_name: "Thuế Suất".into(),
            col_type: "xml".into(),
            data_type: "text".into(),
            value: "item_taxRate".into(),
        },
        ExportColumnConfig {
            header_name: "Tiền Thuế GTGT".into(),
            col_type: "xml".into(),
            data_type: "number".into(),
            value: "item_taxAmount".into(),
        },
        ExportColumnConfig {
            header_name: "Tổng Cộng Thanh Toán".into(),
            col_type: "formula".into(),
            data_type: "number".into(),
            value: "{ThanhTien} + {TienThue}".into(),
        },
    ]
}

#[derive(Clone, Debug)]
pub enum CellValue {
    Text(String),
    Number(f64),
}

pub fn resolve_item_cell(
    col: &ExportColumnConfig,
    inv: &ParsedInvoice,
    item: &ParsedItem,
    global_row_index: usize,
) -> CellValue {
    if col.col_type == "formula" {
        let evaluated = eval_formula_template(&col.value, inv, item, global_row_index);
        if col.data_type == "number" {
            if let Ok(num) = eval_simple_arithmetic(&evaluated) {
                return CellValue::Number(num);
            }
        }
        return CellValue::Text(evaluated);
    }

    match col.value.as_str() {
        "item_stt" => {
            if col.data_type == "number" {
                CellValue::Number(item.stt.trim().parse::<f64>().unwrap_or(0.0))
            } else {
                CellValue::Text(item.stt.clone())
            }
        }
        "item_nature" => CellValue::Text(item.nature.clone()),
        "item_name" => CellValue::Text(item.name.clone()),
        "item_unit" => CellValue::Text(item.unit.clone()),
        "item_qty" => CellValue::Number(item.qty),
        "item_price" => CellValue::Number(item.price),
        "item_amount" => CellValue::Number(item.amount),
        "item_taxRate" => CellValue::Text(item.tax_rate.clone()),
        "item_taxAmount" => CellValue::Number(item.tax_amount),
        "inv_number" => CellValue::Text(inv.number.clone()),
        "inv_series" => CellValue::Text(inv.series.clone()),
        "inv_date" => CellValue::Text(inv.date.clone()),
        "seller_tax" => CellValue::Text(inv.seller_tax.clone()),
        "seller_name" => CellValue::Text(inv.seller_name.clone()),
        "buyer_tax" => CellValue::Text(inv.buyer_tax.clone()),
        "buyer_name" => CellValue::Text(inv.buyer_name.clone()),
        _ => CellValue::Text(String::new()),
    }
}

pub fn eval_formula_template(
    template: &str,
    inv: &ParsedInvoice,
    item: &ParsedItem,
    global_row_index: usize,
) -> String {
    template
        .replace("{TinhChat}", &item.nature)
        .replace("{TenHang}", &item.name)
        .replace("{DVT}", &item.unit)
        .replace("{SoLuong}", &item.qty.to_string())
        .replace("{DonGia}", &item.price.to_string())
        .replace("{ThanhTien}", &item.amount.to_string())
        .replace("{ThueSuat}", &item.tax_rate)
        .replace("{TienThue}", &item.tax_amount.to_string())
        .replace("{SoHD}", &inv.number)
        .replace("{KyHieu}", &inv.series)
        .replace("{NgayLap}", &inv.date)
        .replace("{MSTBan}", &inv.seller_tax)
        .replace("{TenBan}", &inv.seller_name)
        .replace("{MSTMua}", &inv.buyer_tax)
        .replace("{TenMua}", &inv.buyer_name)
        .replace("{STTHang}", &item.stt)
        .replace("{STT}", &global_row_index.to_string())
}

/// Evaluates simple arithmetic expressions like `"100000 + 8000"` or `"50000 * 1.15"`.
pub fn eval_simple_arithmetic(expr: &str) -> Result<f64, String> {
    let tokens = tokenize_expr(expr)?;
    let mut pos = 0;
    let val = parse_add_sub(&tokens, &mut pos)?;
    if pos != tokens.len() {
        return Err("Biểu thức không hợp lệ".into());
    }
    Ok(val)
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
}

fn tokenize_expr(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '+' => {
                out.push(Tok::Plus);
                i += 1;
            }
            '-' => {
                out.push(Tok::Minus);
                i += 1;
            }
            '*' => {
                out.push(Tok::Star);
                i += 1;
            }
            '/' => {
                out.push(Tok::Slash);
                i += 1;
            }
            '(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let slice: String = chars[start..i].iter().collect();
                let n = slice.parse::<f64>().map_err(|_| format!("Số không hợp lệ: {}", slice))?;
                out.push(Tok::Num(n));
            }
            _ => return Err(format!("Ký tự không hỗ trợ trong công thức số: {}", c)),
        }
    }
    Ok(out)
}

fn parse_add_sub(tokens: &[Tok], pos: &mut usize) -> Result<f64, String> {
    let mut lhs = parse_mul_div(tokens, pos)?;
    while *pos < tokens.len() {
        match tokens[*pos] {
            Tok::Plus => {
                *pos += 1;
                lhs += parse_mul_div(tokens, pos)?;
            }
            Tok::Minus => {
                *pos += 1;
                lhs -= parse_mul_div(tokens, pos)?;
            }
            _ => break,
        }
    }
    Ok(lhs)
}

fn parse_mul_div(tokens: &[Tok], pos: &mut usize) -> Result<f64, String> {
    let mut lhs = parse_unary(tokens, pos)?;
    while *pos < tokens.len() {
        match tokens[*pos] {
            Tok::Star => {
                *pos += 1;
                lhs *= parse_unary(tokens, pos)?;
            }
            Tok::Slash => {
                *pos += 1;
                let rhs = parse_unary(tokens, pos)?;
                if rhs.abs() < f64::EPSILON {
                    lhs = 0.0;
                } else {
                    lhs /= rhs;
                }
            }
            _ => break,
        }
    }
    Ok(lhs)
}

fn parse_unary(tokens: &[Tok], pos: &mut usize) -> Result<f64, String> {
    if *pos < tokens.len() {
        match tokens[*pos] {
            Tok::Minus => {
                *pos += 1;
                return Ok(-parse_unary(tokens, pos)?);
            }
            Tok::Plus => {
                *pos += 1;
                return parse_unary(tokens, pos);
            }
            _ => {}
        }
    }
    parse_primary(tokens, pos)
}

fn parse_primary(tokens: &[Tok], pos: &mut usize) -> Result<f64, String> {
    if *pos >= tokens.len() {
        return Err("Thiếu toán hạng".into());
    }
    match tokens[*pos] {
        Tok::Num(n) => {
            *pos += 1;
            Ok(n)
        }
        Tok::LParen => {
            *pos += 1;
            let val = parse_add_sub(tokens, pos)?;
            if *pos >= tokens.len() || tokens[*pos] != Tok::RParen {
                return Err("Thiếu dấu ngoặc đóng".into());
            }
            *pos += 1;
            Ok(val)
        }
        _ => Err("Cú pháp công thức không hợp lệ".into()),
    }
}

/// Exports a multi-sheet native `.xlsx` workbook:
/// - Sheet 1: `BangKeTongHop` (Summary invoices + accounting notes)
/// - Sheet 2: `ChiTietMatHang` (Mapped columns + formula values + SUM footer row)
pub fn export_invoices_to_xlsx(
    path: &Path,
    invoices: &[ParsedInvoice],
    columns: &[ExportColumnConfig],
    notes: &BTreeMap<String, String>,
) -> Result<String, String> {
    let mut workbook = Workbook::new();

    let header_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0x0F172A))
        .set_font_color(Color::White)
        .set_align(FormatAlign::Center);

    let num_fmt = Format::new().set_num_format("#,##0");
    let qty_fmt = Format::new().set_num_format("#,##0.###");
    let text_fmt = Format::new().set_num_format("@");
    let total_fmt = Format::new()
        .set_bold()
        .set_num_format("#,##0")
        .set_background_color(Color::RGB(0xF1F5F9));

    // Sheet 1: Bảng kê tổng hợp
    let summary_sheet = workbook.add_worksheet();
    summary_sheet
        .set_name("BangKeTongHop")
        .map_err(|e| format!("Lỗi tạo sheet tổng hợp: {}", e))?;

    let summary_headers = [
        "STT",
        "Ngày Lập",
        "Ký Hiệu",
        "Số Hóa Đơn",
        "MST Bên Bán",
        "Tên Đơn Vị Bán",
        "MST Bên Mua",
        "Tên Đơn Vị Mua",
        "Tiền Trước Thuế",
        "Tiền Thuế GTGT",
        "Tổng Thanh Toán",
        "Mã CQT",
        "Ghi Chú Kế Toán",
    ];

    for (c, h) in summary_headers.iter().enumerate() {
        summary_sheet
            .write_string_with_format(0, c as u16, *h, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    for (idx, inv) in invoices.iter().enumerate() {
        let r = (idx + 1) as u32;
        let note = notes
            .get(&inv.unique_key)
            .map(|s| s.as_str())
            .unwrap_or("");
        summary_sheet.write_number(r, 0, (idx + 1) as f64).map_err(|e| e.to_string())?;
        summary_sheet.write_string(r, 1, &inv.date).map_err(|e| e.to_string())?;
        summary_sheet.write_string_with_format(r, 2, &inv.series, &text_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_string_with_format(r, 3, &inv.number, &text_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_string_with_format(r, 4, &inv.seller_tax, &text_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_string(r, 5, &inv.seller_name).map_err(|e| e.to_string())?;
        summary_sheet.write_string_with_format(r, 6, &inv.buyer_tax, &text_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_string(r, 7, &inv.buyer_name).map_err(|e| e.to_string())?;
        summary_sheet.write_number_with_format(r, 8, inv.total_before_tax, &num_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_number_with_format(r, 9, inv.tax_amount, &num_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_number_with_format(r, 10, inv.total_amount, &num_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_string_with_format(r, 11, &inv.mccqt, &text_fmt).map_err(|e| e.to_string())?;
        summary_sheet.write_string(r, 12, note).map_err(|e| e.to_string())?;
    }

    if !invoices.is_empty() {
        let sum_row = (invoices.len() + 1) as u32;
        summary_sheet
            .write_string_with_format(sum_row, 7, "TỔNG CỘNG", &total_fmt)
            .map_err(|e| e.to_string())?;
        for (col_idx, col_letter) in [(8u16, "I"), (9u16, "J"), (10u16, "K")] {
            let formula = format!("=SUM({0}2:{0}{1})", col_letter, sum_row);
            summary_sheet
                .write_formula_with_format(sum_row, col_idx, formula.as_str(), &total_fmt)
                .map_err(|e| e.to_string())?;
        }
    }
    summary_sheet.autofit();

    // Sheet 2: Chi tiết mặt hàng theo cấu hình cột ánh xạ
    let detail_sheet = workbook.add_worksheet();
    detail_sheet
        .set_name("ChiTietMatHang")
        .map_err(|e| format!("Lỗi tạo sheet chi tiết: {}", e))?;

    for (c, col) in columns.iter().enumerate() {
        detail_sheet
            .write_string_with_format(0, c as u16, &col.header_name, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut row_num: u32 = 1;
    let mut global_idx: usize = 0;
    for inv in invoices {
        for item in &inv.items {
            global_idx += 1;
            for (c, col) in columns.iter().enumerate() {
                match resolve_item_cell(col, inv, item, global_idx) {
                    CellValue::Number(v) => {
                        let fmt = if col.value == "item_qty" { &qty_fmt } else { &num_fmt };
                        detail_sheet
                            .write_number_with_format(row_num, c as u16, v, fmt)
                            .map_err(|e| e.to_string())?;
                    }
                    CellValue::Text(s) => {
                        if col.data_type == "text" {
                            detail_sheet
                                .write_string_with_format(row_num, c as u16, &s, &text_fmt)
                                .map_err(|e| e.to_string())?;
                        } else {
                            detail_sheet
                                .write_string(row_num, c as u16, &s)
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
            }
            row_num += 1;
        }
    }
    detail_sheet.autofit();

    workbook
        .save(path)
        .map_err(|e| format!("Không thể lưu file Excel: {}", e))?;

    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_formula_arithmetic() {
        assert!((eval_simple_arithmetic("100000 + 8000").unwrap() - 108000.0).abs() < 0.001);
        assert!((eval_simple_arithmetic("200000 * 1.15").unwrap() - 230000.0).abs() < 0.001);
        assert!((eval_simple_arithmetic("(500 + 500) / 2").unwrap() - 500.0).abs() < 0.001);
    }
}
