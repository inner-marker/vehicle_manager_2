//! Helpers for writing CSV files a spreadsheet opens (phaseplan-6.md 6f, #093).
//!
//! - **RFC 4180:** a cell with a comma, a double quote, or a line break is quoted, with each
//!   double quote doubled; rows end with CRLF.
//! - **UTF-8 with a byte-order mark,** so Excel reads accents and symbols as they are.
//! - **No formulas run on opening:** a text cell starting with `=`, `+`, `-`, `@`, a tab, or a
//!   carriage return is prefixed with `'`, which spreadsheets show as text. Numbers are written
//!   as they are (a negative number starts with `-`), so only cells made with [`Cell::Number`]
//!   skip the guard, and those come from the app's own number formatting.

/// The byte-order mark that starts the file.
const BOM: char = '\u{feff}';

/// The characters a spreadsheet may read as the start of a formula.
const FORMULA_STARTS: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

/// One cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// Text, guarded against formulas and quoted as needed.
    Text(String),
    /// A number written with a point for decimals ("1234.5", "-5.00"), written as it is.
    Number(String),
    /// Nothing.
    Empty,
}

impl Cell {
    /// A text cell.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// A number cell (from the app's formatting: digits, an optional `-`, and a point).
    #[must_use]
    pub fn number(number: impl Into<String>) -> Self {
        Self::Number(number.into())
    }

    /// A number cell, or empty for `None`.
    #[must_use]
    pub fn number_or_empty(number: Option<String>) -> Self {
        number.map_or(Self::Empty, Self::Number)
    }

    /// The cell as it goes in the file.
    fn encoded(&self) -> String {
        match self {
            Self::Text(text) => quoted(&guarded(text)),
            Self::Number(number) => quoted(number),
            Self::Empty => String::new(),
        }
    }
}

/// `text` with `'` in front if a spreadsheet would read it as a formula.
#[must_use]
pub fn guarded(text: &str) -> String {
    if text.starts_with(FORMULA_STARTS) {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

/// `cell` quoted if it has a comma, a double quote, or a line break (RFC 4180).
#[must_use]
pub fn quoted(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_owned()
    }
}

/// A CSV file being written: the byte-order mark, then a row at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csv {
    text: String,
}

impl Default for Csv {
    fn default() -> Self {
        Self::new()
    }
}

impl Csv {
    /// An empty file (just the byte-order mark).
    #[must_use]
    pub fn new() -> Self {
        Self {
            text: BOM.to_string(),
        }
    }

    /// Adds a row of `cells`.
    pub fn row(&mut self, cells: &[Cell]) {
        let encoded: Vec<String> = cells.iter().map(Cell::encoded).collect();
        self.text.push_str(&encoded.join(","));
        self.text.push_str("\r\n");
    }

    /// Adds a row of headings (text).
    pub fn headings(&mut self, headings: &[String]) {
        let cells: Vec<Cell> = headings.iter().map(Cell::text).collect();
        self.row(&cells);
    }

    /// The file's text, byte-order mark first.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The file's bytes (UTF-8).
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.text.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rows: &[&[Cell]]) -> String {
        let mut csv = Csv::new();
        for row in rows {
            csv.row(row);
        }
        csv.as_str().to_owned()
    }

    #[test]
    fn a_file_starts_with_the_byte_order_mark_and_rows_end_with_crlf() {
        let text = file(&[
            &[Cell::text("a"), Cell::number("1")],
            &[Cell::Empty, Cell::text("b")],
        ]);
        assert_eq!(text, "\u{feff}a,1\r\n,b\r\n");
        assert!(Csv::new().into_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
    }

    #[test]
    fn commas_quotes_and_line_breaks_are_quoted() {
        assert_eq!(quoted("plain"), "plain");
        assert_eq!(quoted("Oil, filter"), "\"Oil, filter\"");
        assert_eq!(quoted("the \"good\" one"), "\"the \"\"good\"\" one\"");
        assert_eq!(quoted("two\nlines"), "\"two\nlines\"");
        assert_eq!(quoted("two\r\nlines"), "\"two\r\nlines\"");
    }

    #[test]
    fn text_that_looks_like_a_formula_is_kept_as_text() {
        for start in ["=SUM(A1)", "+1", "-2", "@cmd", "\tx", "\rx"] {
            assert_eq!(guarded(start), format!("'{start}"));
        }
        assert_eq!(guarded("Oil filter"), "Oil filter");
        assert_eq!(guarded("a=b"), "a=b");
        assert_eq!(
            file(&[&[Cell::text("=HYPERLINK(\"x\",\"y\")")]]),
            "\u{feff}\"'=HYPERLINK(\"\"x\"\",\"\"y\"\")\"\r\n"
        );
    }

    #[test]
    fn numbers_keep_their_sign_and_point() {
        assert_eq!(
            file(&[&[Cell::number("-5.00"), Cell::number("1234.5")]]),
            "\u{feff}-5.00,1234.5\r\n"
        );
        assert_eq!(Cell::number_or_empty(None), Cell::Empty);
    }

    #[test]
    fn accents_and_symbols_stay_as_they_are() {
        assert_eq!(file(&[&[Cell::text("Café €12")]]), "\u{feff}Café €12\r\n");
    }
}
