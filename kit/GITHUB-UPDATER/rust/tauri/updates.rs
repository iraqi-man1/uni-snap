//! Tauri glue for the in-app updater. Copy this file to `src-tauri/src/updates.rs` of an app.
//! All pure logic lives in the `updater-core` crate (`GITHUB-UPDATER/rust/core`).
//!
//! Set `APP_NAME` to the product name in tauri.conf.json: it must match the installer name
//! `<APP_NAME>_<version>_x64-setup.exe` that the release workflow publishes.

use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;
use updater_core::{changelog_section, expected_sum, from_gh, parse_atom, valid_installer_name, GhRelease, Release};

/// Product name. Must equal productName in tauri.conf.json.
pub const APP_NAME: &str = "APP_NAME_PLACEHOLDER";
/// Arguments for the NSIS installer: passive (progress only), keep shortcuts, relaunch when done.
pub const INSTALLER_ARGS: &str = "/P /UPDATE /R";
const CACHE_TTL: Duration = Duration::from_secs(600);

static CACHE: Mutex<Option<(Instant, String, Vec<Release>)>> = Mutex::new(None);

fn client(connect: u64, total: Option<u64>) -> Result<reqwest::Client, String> {
    let mut b = reqwest::Client::builder()
        .user_agent(concat!("updater/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(connect));
    if let Some(t) = total {
        b = b.timeout(Duration::from_secs(t));
    }
    b.build().map_err(describe)
}

/// Turn a reqwest error into words the UI can classify (offline, DNS, timeout, certificate, rate limit).
fn describe(e: reqwest::Error) -> String {
    let mut msg = e.to_string();
    let mut src: Option<&dyn std::error::Error> = std::error::Error::source(&e);
    while let Some(s) = src {
        msg.push_str(" | ");
        msg.push_str(&s.to_string());
        src = s.source();
    }
    if e.is_timeout() {
        format!("timed out: {msg}")
    } else if let Some(st) = e.status() {
        match st.as_u16() {
            403 | 429 => format!("403 rate limit: {msg}"),
            404 => format!("404 not found: {msg}"),
            _ => msg,
        }
    } else {
        msg
    }
}

async fn get_json<T: for<'de> serde::Deserialize<'de>>(c: &reqwest::Client, url: &str) -> Result<T, String> {
    c.get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(describe)?
        .error_for_status()
        .map_err(describe)?
        .json::<T>()
        .await
        .map_err(describe)
}

async fn from_api(c: &reqwest::Client, repo: &str) -> Result<Vec<Release>, String> {
    let list: Vec<GhRelease> = get_json(c, &format!("https://api.github.com/repos/{repo}/releases?per_page=30")).await?;
    let mut out: Vec<Release> = list.into_iter().filter(|r| !r.draft).map(from_gh).collect();
    // The list can lag behind a new release, so /latest is added when it is missing.
    if let Ok(latest) = get_json::<GhRelease>(c, &format!("https://api.github.com/repos/{repo}/releases/latest")).await {
        let l = from_gh(latest);
        if !out.iter().any(|r| r.version == l.version) {
            out.insert(0, l);
        }
    }
    Ok(out)
}

async fn from_atom(c: &reqwest::Client, repo: &str) -> Result<Vec<Release>, String> {
    let xml = c
        .get(format!("https://github.com/{repo}/releases.atom"))
        .send()
        .await
        .map_err(describe)?
        .error_for_status()
        .map_err(describe)?
        .text()
        .await
        .map_err(describe)?;
    let mut list = parse_atom(APP_NAME, &xml, repo);
    for r in list.iter_mut().take(5) {
        let url = format!("https://raw.githubusercontent.com/{repo}/v{}/CHANGELOG.md", r.version);
        if let Ok(resp) = c.get(url).send().await {
            if let Ok(md) = resp.text().await {
                r.notes = changelog_section(&md, &r.version);
            }
        }
    }
    Ok(list)
}

#[tauri::command]
pub async fn check_updates(repo: String) -> Result<Vec<Release>, String> {
    if let Some((at, r, list)) = CACHE.lock().unwrap().as_ref() {
        if *r == repo && at.elapsed() < CACHE_TTL {
            return Ok(list.clone());
        }
    }
    let c = client(12, Some(25))?;
    let list = match from_api(&c, &repo).await {
        Ok(l) => l,
        Err(api_err) => from_atom(&c, &repo).await.map_err(|atom_err| format!("{api_err} || atom: {atom_err}"))?,
    };
    *CACHE.lock().unwrap() = Some((Instant::now(), repo, list.clone()));
    Ok(list)
}

fn updates_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[derive(Serialize, Clone)]
struct Progress {
    received: u64,
    total: u64,
    phase: &'static str,
}

/// Download the installer into the updates folder, then check its SHA-256 against SHA256SUMS.txt.
/// A mismatch deletes the file. Progress is sent as "update-progress" events.
#[tauri::command]
pub async fn download_update(app: AppHandle, url: String, sums_url: Option<String>, file_name: String) -> Result<String, String> {
    if !valid_installer_name(&file_name) {
        return Err("invalid installer name".into());
    }
    if !url.starts_with("https://github.com/") && !url.starts_with("https://objects.githubusercontent.com/") {
        return Err("blocked: download must come from github.com".into());
    }
    let c = client(15, None)?;
    let path = updates_dir(&app)?.join(&file_name);
    let resp = c.get(&url).send().await.map_err(describe)?.error_for_status().map_err(describe)?;
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut last = Instant::now();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(describe)?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        if last.elapsed() > Duration::from_millis(120) {
            let _ = app.emit("update-progress", Progress { received, total, phase: "downloading" });
            last = Instant::now();
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    let _ = app.emit("update-progress", Progress { received, total: total.max(received), phase: "verifying" });

    let actual = hex::encode(hasher.finalize());
    let sums_url = sums_url.ok_or("damaged download: no SHA256SUMS.txt in the release")?;
    let sums = c.get(sums_url).send().await.map_err(describe)?.error_for_status().map_err(describe)?.text().await.map_err(describe)?;
    match expected_sum(&sums, &file_name) {
        Some(exp) if exp == actual => Ok(file_name),
        _ => {
            let _ = std::fs::remove_file(&path);
            Err(format!("damaged download: SHA-256 mismatch (got {actual})"))
        }
    }
}

/// Start the verified installer and quit so it can replace the files.
/// Uses ShellExecute "open", not CreateProcess: an installer that needs elevation gets the normal
/// Windows prompt instead of error 740. Antivirus can briefly lock a new file, so six attempts are made.
#[tauri::command]
pub async fn install_update(app: AppHandle, file_name: String) -> Result<(), String> {
    if !valid_installer_name(&file_name) {
        return Err("invalid installer name".into());
    }
    let path = updates_dir(&app)?.join(&file_name);
    if !path.is_file() {
        return Err("installer not found".into());
    }
    let mut last = String::new();
    for attempt in 0..6 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        match launch_installer(&path) {
            Ok(()) => {
                tokio::time::sleep(Duration::from_millis(400)).await;
                app.exit(0);
                return Ok(());
            }
            Err(e) if e.cancelled => return Err("install cancelled".into()),
            Err(e) => last = e.message,
        }
    }
    Err(format!("could not start the installer: {last}"))
}

#[tauri::command]
pub fn updates_folder(app: AppHandle) -> Result<String, String> {
    Ok(updates_dir(&app)?.to_string_lossy().into_owned())
}

struct LaunchError {
    message: String,
    cancelled: bool,
}

#[cfg(windows)]
fn launch_installer(path: &std::path::Path) -> Result<(), LaunchError> {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let file = HSTRING::from(path.as_os_str());
    let args = HSTRING::from(INSTALLER_ARGS);
    let dir = HSTRING::from(path.parent().map(|p| p.as_os_str()).unwrap_or_default());
    let code = unsafe { ShellExecuteW(None, &HSTRING::from("open"), &file, &args, &dir, SW_SHOWNORMAL) }.0 as isize;
    if code > 32 {
        return Ok(());
    }
    let os = std::io::Error::last_os_error();
    // 1223 = ERROR_CANCELLED: the user declined the elevation prompt.
    let cancelled = os.raw_os_error() == Some(1223);
    Err(LaunchError { message: format!("code {code}: {os}"), cancelled })
}

#[cfg(not(windows))]
fn launch_installer(path: &std::path::Path) -> Result<(), LaunchError> {
    std::process::Command::new(path)
        .args(INSTALLER_ARGS.split(' '))
        .spawn()
        .map(|_| ())
        .map_err(|e| LaunchError { message: e.to_string(), cancelled: false })
}
