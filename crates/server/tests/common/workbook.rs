//! A small Excel workbook (`.xlsx`) for tests, written as Excel writes one (phaseplan-6.md 8d).
//! Used by the server's unit tests (`fuel_import::tests`) and the integration tests.

#![cfg(test)]

use std::fmt::Write as _;
use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// A cell in a test workbook.
#[derive(Clone, Copy)]
pub(crate) enum Cell<'a> {
    /// Text.
    Text(&'a str),
    /// A number.
    Number(f64),
    /// A number formatted as a date (Excel's day numbers).
    Date(f64),
    /// A checkbox's value.
    Bool(bool),
    /// Nothing.
    Empty,
}

/// One worksheet's XML.
fn sheet_xml(rows: &[&[Cell<'_>]]) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (row_at, row) in rows.iter().enumerate() {
        write!(xml, r#"<row r="{}">"#, row_at + 1).unwrap();
        for (column, cell) in row.iter().enumerate() {
            let at = format!(
                "{}{}",
                char::from(b'A' + u8::try_from(column).unwrap()),
                row_at + 1
            );
            let written = match cell {
                Cell::Text(text) => {
                    format!(r#"<c r="{at}" t="inlineStr"><is><t>{text}</t></is></c>"#)
                }
                Cell::Number(value) => format!(r#"<c r="{at}"><v>{value}</v></c>"#),
                Cell::Date(value) => format!(r#"<c r="{at}" s="1"><v>{value}</v></c>"#),
                Cell::Bool(value) => {
                    format!(r#"<c r="{at}" t="b"><v>{}</v></c>"#, u8::from(*value))
                }
                Cell::Empty => String::new(),
            };
            xml.push_str(&written);
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData></worksheet>");
    xml
}

/// A small `.xlsx` workbook of `sheets` (each a name and its rows), as Excel writes one: a
/// date style, and each sheet's cells.
pub(crate) fn workbook(sheets: &[(&str, &[&[Cell<'_>]])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut file = |name: &str, text: &str| {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    let overrides = (1..=sheets.len()).fold(String::new(), |mut all, n| {
        write!(all, r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#).unwrap();
        all
    });
    file(
        "[Content_Types].xml",
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>{overrides}</Types>"#
        ),
    );
    file(
        "_rels/.rels",
        r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
    );
    let listed = sheets
        .iter()
        .enumerate()
        .fold(String::new(), |mut all, (at, (name, _))| {
            write!(
                all,
                r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#,
                n = at + 1
            )
            .unwrap();
            all
        });
    file(
        "xl/workbook.xml",
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{listed}</sheets></workbook>"#
        ),
    );
    let links = (1..=sheets.len()).fold(String::new(), |mut all, n| {
        write!(all, r#"<Relationship Id="rId{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{n}.xml"/>"#).unwrap();
        all
    });
    file(
        "xl/_rels/workbook.xml.rels",
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{links}<Relationship Id="rIdS" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#
        ),
    );
    // Style 1 is Excel's short date (number format 14).
    file(
        "xl/styles.xml",
        r#"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/></cellXfs></styleSheet>"#,
    );
    for (at, (_, rows)) in sheets.iter().enumerate() {
        file(
            &format!("xl/worksheets/sheet{}.xml", at + 1),
            &sheet_xml(rows),
        );
    }
    zip.finish().unwrap().into_inner()
}
