//! File names.
/// "Uni Snap 2026-01-31 14.05.09.png": sorts by time and is valid on Windows.
pub fn default_file_name(year: u16, month: u16, day: u16, hour: u16, minute: u16, second: u16) -> String {
    format!("Uni Snap {year}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}.png")
}

/// A title as a file name, without the signs Windows forbids.
pub fn safe_name(title: &str) -> String {
    let clean: String = title.trim().chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).take(80).collect();
    let clean = clean.trim_matches(['.', ' ']).to_string();
    if clean.is_empty() { "Uni Snap".into() } else { clean }
}

#[test]
fn makes_safe_names() {
    assert_eq!(safe_name(" شرح: a/b? "), "شرح- a-b-");
    assert_eq!(safe_name(" .. "), "Uni Snap");
}

/// A name that is still free: "a.png", then "a (2).png" and so on.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    let numbered = (2..).map(|n| format!("{stem} ({n}).{ending}"));
    std::iter::once(name.to_string()).chain(numbered).find(|n| !taken(n)).expect("numbers do not end")
}

#[test]
fn finds_a_free_name() {
    assert_eq!(free_name("a b.png", |_| false), "a b.png");
    assert_eq!(free_name("a b.png", |n| n != "a b (3).png"), "a b (3).png");
}

#[test]
fn names_files_by_time() {
    assert_eq!(default_file_name(2026, 1, 31, 14, 5, 9), "Uni Snap 2026-01-31 14.05.09.png");
}
