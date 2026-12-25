//! File names.
/// "Uni Snap 2026-01-31 14.05.09.png": sorts by time and is valid on Windows.
pub fn default_file_name(year: u16, month: u16, day: u16, hour: u16, minute: u16, second: u16) -> String {
    format!("Uni Snap {year}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}.png")
}

#[test]
fn names_files_by_time() {
    assert_eq!(default_file_name(2026, 1, 31, 14, 5, 9), "Uni Snap 2026-01-31 14.05.09.png");
}
