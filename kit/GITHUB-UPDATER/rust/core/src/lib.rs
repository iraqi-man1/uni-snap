//! Pure update logic. No Tauri and no network, so `cargo test` runs on Linux and macOS too.
//!
//! The Tauri glue (`rust/tauri/updates.rs`) does the I/O and calls these functions.
//! Every function that needs the app name takes it as an argument, so the same code serves
//! any app.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installer {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    pub name: String,
    pub notes: String,
    pub published_at: String,
    pub url: String,
    pub installer: Option<Installer>,
    pub sums_url: Option<String>,
}

/// One asset of a GitHub release (the REST API shape).
#[derive(Deserialize, Debug, Clone)]
pub struct GhAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

/// One GitHub release (the REST API shape).
#[derive(Deserialize, Debug, Clone)]
pub struct GhRelease {
    pub tag_name: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub published_at: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<GhAsset>,
}

/// Release text above the `<!-- install -->` marker. Below it is the install table, which users do not need.
pub fn notes_of(body: &str) -> String {
    body.split("<!-- install -->").next().unwrap_or("").trim().to_string()
}

/// Expected installer file name, e.g. `MyApp_1.2.0_x64-setup.exe`.
pub fn installer_name(app: &str, version: &str) -> String {
    format!("{app}_{version}_x64-setup.exe")
}

/// Convert a GitHub release. The installer is the NSIS `_x64-setup.exe` asset, or else the first `.exe`.
pub fn from_gh(r: GhRelease) -> Release {
    let exe = r
        .assets
        .iter()
        .find(|a| a.name.to_lowercase().ends_with("_x64-setup.exe"))
        .or_else(|| r.assets.iter().find(|a| a.name.to_lowercase().ends_with(".exe")));
    let sums = r.assets.iter().find(|a| a.name == "SHA256SUMS.txt");
    Release {
        version: r.tag_name.trim_start_matches('v').to_string(),
        name: r.name.clone().unwrap_or_else(|| r.tag_name.clone()),
        notes: notes_of(r.body.as_deref().unwrap_or("")),
        published_at: r.published_at.unwrap_or_default(),
        url: r.html_url,
        installer: exe.map(|a| Installer { name: a.name.clone(), url: a.browser_download_url.clone(), size: a.size }),
        sums_url: sums.map(|a| a.browser_download_url.clone()),
    }
}

/// Minimal Atom reader for GitHub's `releases.atom`. Installer links are built from the tag, since
/// the feed has no asset list. Sizes are unknown (0) and notes are filled in later from the changelog.
pub fn parse_atom(app: &str, xml: &str, repo: &str) -> Vec<Release> {
    fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
        let i = s.find(a)? + a.len();
        let j = s[i..].find(b)? + i;
        Some(&s[i..j])
    }
    let mut out = vec![];
    for chunk in xml.split("<entry>").skip(1) {
        let entry = chunk.split("</entry>").next().unwrap_or("");
        let link = between(entry, "<link rel=\"alternate\" type=\"text/html\" href=\"", "\"")
            .or_else(|| between(entry, "href=\"", "\""))
            .unwrap_or("");
        let Some(tag) = link.rsplit("/tag/").next().filter(|t| !t.is_empty() && *t != link) else { continue };
        let version = tag.trim_start_matches('v').to_string();
        let title = between(entry, "<title>", "</title>").unwrap_or(tag).to_string();
        let updated = between(entry, "<updated>", "</updated>").unwrap_or("").to_string();
        let base = format!("https://github.com/{repo}/releases/download/{tag}");
        let file = installer_name(app, &version);
        out.push(Release {
            name: title,
            notes: String::new(),
            published_at: updated,
            url: link.to_string(),
            installer: Some(Installer { name: file.clone(), url: format!("{base}/{file}"), size: 0 }),
            sums_url: Some(format!("{base}/SHA256SUMS.txt")),
            version,
        });
    }
    out
}

/// The `## vX.Y.Z` (or `## [X.Y.Z]`) section of CHANGELOG.md, without its heading.
pub fn changelog_section(md: &str, version: &str) -> String {
    let mut take = false;
    let mut lines = vec![];
    for line in md.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            if take {
                break;
            }
            let h = h.trim().trim_start_matches('[').trim_start_matches('v');
            take = h.starts_with(version);
            continue;
        }
        if take {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_string()
}

/// A plain installer name: no folders, no "..", no drive letter, must end with .exe.
pub fn valid_installer_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
        && name.to_lowercase().ends_with(".exe")
}

/// Hash for `file` from a `sha256sum`-style list (`<hash>  <name>` or `<hash> *<name>`).
pub fn expected_sum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut parts = l.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == file).then(|| hash.to_lowercase())
    })
}

/// Compare dotted versions (a leading "v" and "-suffixes" are ignored). Matches `cmpVersion` in version.ts.
pub fn cmp_version(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim_start_matches('v').split(['.', '-']).map(|x| x.parse().unwrap_or(0)).collect()
    };
    let (pa, pb) = (parse(a), parse(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn notes_stop_at_install_marker() {
        assert_eq!(notes_of("new\n<!-- install -->\n| table |"), "new");
        assert_eq!(notes_of("no marker"), "no marker");
    }

    #[test]
    fn installer_name_uses_app_name() {
        assert_eq!(installer_name("MyApp", "1.2.0"), "MyApp_1.2.0_x64-setup.exe");
    }

    #[test]
    fn finds_sum_for_file() {
        let s = "abc123  App_1.2.0_x64-setup.exe\nfff *App_1.2.0_x64_en-US.msi\n";
        assert_eq!(expected_sum(s, "App_1.2.0_x64-setup.exe").as_deref(), Some("abc123"));
        assert_eq!(expected_sum(s, "App_1.2.0_x64_en-US.msi").as_deref(), Some("fff"));
        assert_eq!(expected_sum(s, "other.exe"), None);
    }

    #[test]
    fn installer_name_rules() {
        assert!(valid_installer_name("App_1.0.0_x64-setup.exe"));
        assert!(!valid_installer_name("../evil.exe"));
        assert!(!valid_installer_name("C:\\x.exe"));
        assert!(!valid_installer_name("x.msi"));
        assert!(!valid_installer_name(""));
    }

    #[test]
    fn parses_atom_feed() {
        let xml = r#"<feed><entry><id>1</id><updated>2026-01-02T00:00:00Z</updated>
<link rel="alternate" type="text/html" href="https://github.com/o/r/releases/tag/v1.2.0"/>
<title>App v1.2.0</title></entry></feed>"#;
        let r = parse_atom("App", xml, "o/r");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].version, "1.2.0");
        assert_eq!(r[0].installer.as_ref().unwrap().url, "https://github.com/o/r/releases/download/v1.2.0/App_1.2.0_x64-setup.exe");
        assert_eq!(r[0].sums_url.as_deref(), Some("https://github.com/o/r/releases/download/v1.2.0/SHA256SUMS.txt"));
    }

    #[test]
    fn changelog_section_by_version() {
        let md = "# Changelog\n\n## v1.1.0\n- b\n\n## [1.0.0]\n- a\n";
        assert_eq!(changelog_section(md, "1.1.0"), "- b");
        assert_eq!(changelog_section(md, "1.0.0"), "- a");
        assert_eq!(changelog_section(md, "9.9.9"), "");
    }

    #[test]
    fn from_gh_picks_nsis_installer_and_sums() {
        let json = r#"{
            "tag_name": "v2.0.0", "name": "App v2.0.0", "body": "hi\n<!-- install -->\ntable",
            "published_at": "2026-02-01T00:00:00Z", "html_url": "https://github.com/o/r/releases/tag/v2.0.0",
            "assets": [
                {"name": "App_2.0.0_x64_en-US.msi", "browser_download_url": "https://x/msi", "size": 5},
                {"name": "App_2.0.0_x64-setup.exe", "browser_download_url": "https://x/exe", "size": 9},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://x/sums", "size": 1}
            ]}"#;
        let gh: GhRelease = serde_json::from_str(json).unwrap();
        let r = from_gh(gh);
        assert_eq!(r.version, "2.0.0");
        assert_eq!(r.notes, "hi");
        assert_eq!(r.installer.as_ref().unwrap().name, "App_2.0.0_x64-setup.exe");
        assert_eq!(r.installer.as_ref().unwrap().size, 9);
        assert_eq!(r.sums_url.as_deref(), Some("https://x/sums"));
    }

    #[test]
    fn from_gh_without_installer() {
        let gh: GhRelease = serde_json::from_str(r#"{"tag_name":"1.0.0","html_url":"u"}"#).unwrap();
        let r = from_gh(gh);
        assert!(r.installer.is_none());
        assert_eq!(r.name, "1.0.0");
    }

    #[test]
    fn version_compare() {
        assert_eq!(cmp_version("1.10.0", "1.9.9"), Ordering::Greater);
        assert_eq!(cmp_version("v1.2", "1.2.0"), Ordering::Equal);
        assert_eq!(cmp_version("1.2.0", "1.2.1"), Ordering::Less);
    }
}
