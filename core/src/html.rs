//! A guide as one HTML file: the images are inside it, so it works offline and from any server.
use crate::guide::{web_address, Guide};
use crate::Lang;

fn escape(text: &str) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut out, c| {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
        out
    })
}

pub fn base64(data: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for part in data.chunks(3) {
        let n = (0..3).fold(0u32, |n, i| n << 8 | *part.get(i).unwrap_or(&0) as u32);
        for i in 0..4 {
            out.push(if i <= part.len() { SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

const STYLE: &str = "body{margin:0;background:#eef0f3;color:#171b22;font:16px/1.7 'IBM Plex Sans Arabic','Segoe UI',Tahoma,sans-serif}\
main{max-width:960px;margin:0 auto;padding:32px 16px}h1{font-size:28px;margin:0 0 24px}\
section{background:#fff;border:1px solid #dfe2e7;border-radius:10px;padding:20px;margin:0 0 20px}\
h2{font-size:19px;margin:0 0 12px}h2 b{color:#2e7d57;margin-inline-end:8px}\
img{display:block;max-width:100%;height:auto;margin:0 auto;border-radius:6px}\
p{margin:12px 0 0;white-space:pre-line}a{color:#2e7d57;overflow-wrap:anywhere}\
@media(prefers-color-scheme:dark){body{background:#11141a;color:#e6e9ef}section{background:#181c23;border-color:#2a303b}h2 b,a{color:#6cc596}}\
@media print{section{break-inside:avoid;border:0}}";

pub fn guide(g: &Guide, lang: Lang) -> String {
    let (code, dir) = if lang == Lang::Ar { ("ar", "rtl") } else { ("en", "ltr") };
    let title = escape(g.title.trim());
    let mut out = format!(
        "<!doctype html>\n<html lang=\"{code}\" dir=\"{dir}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<main>\n",
        if title.is_empty() { "Uni Snap" } else { &title }
    );
    if !title.is_empty() {
        out += &format!("<h1 dir=\"auto\">{title}</h1>\n");
    }
    for (i, s) in g.shots.iter().enumerate() {
        let name = escape(s.title.trim());
        let number = escape(&g.number(i));
        out += "<section>\n";
        if !number.is_empty() || !name.is_empty() {
            let number = if number.is_empty() { number } else { format!("<b>{number}</b>") };
            out += &format!("<h2 dir=\"auto\">{number}{name}</h2>\n");
        }
        out += &format!("<img width=\"{}\" height=\"{}\" alt=\"{}\" src=\"data:image/png;base64,{}\">\n", s.width, s.height, name, base64(&s.image));
        if !s.note.trim().is_empty() {
            out += &format!("<p dir=\"auto\">{}</p>\n", escape(s.note.trim()));
        }
        if let Some(url) = web_address(&s.url) {
            let url = escape(&url);
            out += &format!("<p dir=\"ltr\"><a href=\"{url}\" target=\"_blank\" rel=\"noopener noreferrer\">{url}</a></p>\n");
        }
        out += "</section>\n";
    }
    out + "</main>\n</body>\n</html>\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::tests::guide as sample;

    #[test]
    fn encodes_base64() {
        for (data, want) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(data.as_bytes()), want);
        }
    }

    #[test]
    fn holds_images_and_links_and_nothing_that_runs() {
        let mut g = sample(&[&[], &[]]);
        g.title = "شرح <b>".into();
        g.shots[0].note = "<script>alert(1)</script>\nline".into();
        g.shots[0].url = "example.com/?a=1&b='2".into();
        g.shots[1].url = "javascript:alert(1)".into();
        let page = guide(&g, Lang::Ar);
        assert!(page.contains("<html lang=\"ar\" dir=\"rtl\">") && page.contains("<h1 dir=\"auto\">شرح &lt;b&gt;</h1>"));
        assert!(page.contains("href=\"https://example.com/?a=1&amp;b=&#39;2\""));
        assert!(!page.contains("<script") && !page.contains("javascript:"));
        assert_eq!((page.matches("data:image/png;base64,iVBOR").count(), page.matches("<a ").count()), (2, 1));
        assert!(!page.contains("src=\"http"), "nothing is loaded from elsewhere");
    }
}
