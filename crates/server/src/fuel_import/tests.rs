//! Reading uploaded files: CSV and Excel workbooks, and what's refused.

use std::io::Write;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;

// Shared with the integration tests.
#[path = "../../tests/common/workbook.rs"]
mod workbook;
use workbook::{Cell, workbook};

fn texts(row: &[&str]) -> Vec<String> {
    row.iter().map(|cell| (*cell).to_owned()).collect()
}

#[test]
fn a_csv_is_read_with_its_headings_and_row_numbers() {
    let csv = "\u{feff}Date,Gallons,Total\r\n3/14/2025,10.5,\"$1,041.20\"\r\n\r\n3/21/2025,9\r\n";
    let table = read_table(csv.as_bytes(), 0).unwrap();
    assert!(table.sheets.is_empty());
    assert_eq!(table.headings, texts(&["Date", "Gallons", "Total"]));
    assert_eq!(
        table.rows,
        vec![
            (2, texts(&["3/14/2025", "10.5", "$1,041.20"])),
            // A short row gets empty cells.
            (3, texts(&["3/21/2025", "9", ""])),
        ]
    );
    // A CSV has one sheet.
    assert_eq!(
        read_table(csv.as_bytes(), 1),
        Err(FuelImportProblem::Unreadable)
    );
}

#[test]
fn a_csv_that_isnt_utf8_is_read_as_latin1() {
    let bytes = b"Date,Station\n2025-03-14,Caf\xe9\n";
    let table = read_table(bytes, 0).unwrap();
    assert_eq!(table.rows[0].1, texts(&["2025-03-14", "Café"]));
}

#[test]
fn what_isnt_a_sheet_or_has_no_rows_is_refused() {
    assert_eq!(
        read_table(b"%PDF-1.7\0\0binary", 0),
        Err(FuelImportProblem::Unreadable)
    );
    assert_eq!(read_table(b"", 0), Err(FuelImportProblem::Empty));
    assert_eq!(
        read_table(b"Date,Gallons\n,\n", 0),
        Err(FuelImportProblem::Empty)
    );
    // A .zip that isn't a workbook.
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("notes.txt", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"hello").unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert_eq!(read_table(&bytes, 0), Err(FuelImportProblem::Unreadable));
}

#[test]
fn more_than_the_most_rows_is_refused() {
    let mut csv = String::from("Date,Gallons\n");
    for _ in 0..MAX_ROWS {
        csv.push_str("2025-03-14,10\n");
    }
    assert_eq!(read_table(csv.as_bytes(), 0).unwrap().rows.len(), MAX_ROWS);
    csv.push_str("2025-03-14,10\n");
    assert_eq!(
        read_table(csv.as_bytes(), 0),
        Err(FuelImportProblem::TooManyRows)
    );
}

#[test]
fn a_workbook_that_unpacks_too_large_is_refused_before_it_is_read() {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("xl/worksheets/sheet1.xml", SimpleFileOptions::default())
        .unwrap();
    let block = vec![b' '; 1024 * 1024];
    for _ in 0..=UNPACKED_LIMIT / (1024 * 1024) {
        zip.write_all(&block).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    assert!((bytes.len() as u64) < MAX_FILE_BYTES);
    assert_eq!(read_table(&bytes, 0), Err(FuelImportProblem::TooLarge));
}

#[test]
fn a_workbooks_cells_are_read_as_text_with_dates_written_out() {
    let fuel: &[&[Cell<'_>]] = &[
        &[],
        &[
            Cell::Text("Date"),
            Cell::Text("Gallons"),
            Cell::Text("Odometer"),
            Cell::Text("Full"),
            Cell::Text("Time"),
        ],
        &[
            Cell::Date(45_730.0),
            Cell::Number(10.5),
            Cell::Number(48_210.0),
            Cell::Bool(true),
            Cell::Date(0.5),
        ],
        &[Cell::Empty, Cell::Empty],
        &[
            Cell::Date(45_737.75),
            Cell::Number(9.0),
            Cell::Empty,
            Cell::Bool(false),
        ],
    ];
    let other: &[&[Cell<'_>]] = &[&[Cell::Text("Notes")], &[Cell::Text("kept elsewhere")]];
    let bytes = workbook(&[("Fuel", fuel), ("Other", other)]);
    let table = read_table(&bytes, 0).unwrap();
    assert_eq!(table.sheets, texts(&["Fuel", "Other"]));
    assert_eq!(
        table.headings,
        texts(&["Date", "Gallons", "Odometer", "Full", "Time"])
    );
    // Rows keep their numbers in the sheet, past the blank ones.
    assert_eq!(
        table.rows,
        vec![
            (3, texts(&["2025-03-14", "10.5", "48210", "yes", "12:00"])),
            (5, texts(&["2025-03-21 18:00", "9", "", "no", ""])),
        ]
    );
    // The other sheet, chosen.
    let table = read_table(&bytes, 1).unwrap();
    assert_eq!(table.rows, vec![(2, texts(&["kept elsewhere"]))]);
    // No third sheet.
    assert_eq!(read_table(&bytes, 2), Err(FuelImportProblem::Unreadable));
}
