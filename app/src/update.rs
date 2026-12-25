//! The updater: asks GitHub for new releases, checks the installer's SHA-256 and starts it. The only
//! network use of the app. It runs when the user presses the button, or by itself if they allow it.
use sha2::{Digest, Sha256};
use snap_core::release::{cmp_version, expected_sum, from_gh, valid_installer_name, GhRelease, Installer, Release};
use std::cmp::Ordering;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL, WM_APP};

/// The updater reads this repository's releases. It must be public.
const REPO: &str = "iraqi-man1/uni-snap";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Progress only, keep shortcuts, start again when done.
const INSTALLER_ARGS: windows::core::PCWSTR = w!("/P /UPDATE /R");
pub const SIX_HOURS: u64 = 6 * 60 * 60;
pub const WM_UPDATE: u32 = WM_APP + 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    Latest,
    Available(Box<Release>),
    Downloading,
    /// The installer was started: the app must quit so its file can be replaced.
    Installing,
    Failed,
    Damaged,
}

fn agent(seconds: u64) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .user_agent(concat!("updater/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn newest() -> Result<Option<Release>, ureq::Error> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=30");
    let list: Vec<GhRelease> = agent(25).get(&url).header("Accept", "application/vnd.github+json").call()?.body_mut().read_json()?;
    let releases = list.into_iter().filter(|r| !r.draft).map(from_gh);
    Ok(releases.max_by(|a, b| cmp_version(&a.version, &b.version)).filter(|r| cmp_version(&r.version, VERSION) == Ordering::Greater))
}

fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("iq.unitoolapp.snap").join("updates")
}

/// Downloads the installer and its checksum. A file that does not match is never kept.
fn download(i: &Installer, sums_url: &str) -> Result<PathBuf, State> {
    let from_github = |u: &str| u.starts_with("https://github.com/");
    if !valid_installer_name(&i.name) || !from_github(&i.url) || !from_github(sums_url) {
        return Err(State::Damaged);
    }
    let get = |url: &str, most: u64| -> Result<Vec<u8>, State> {
        let mut data = Vec::new();
        let mut response = agent(600).get(url).call().map_err(|_| State::Failed)?;
        response.body_mut().as_reader().take(most).read_to_end(&mut data).map_err(|_| State::Failed)?;
        Ok(data)
    };
    let sums = String::from_utf8_lossy(&get(sums_url, 1 << 20)?).into_owned();
    let data = get(&i.url, 200 << 20)?;
    let actual: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if expected_sum(&sums, &i.name).as_deref() != Some(actual.as_str()) {
        return Err(State::Damaged);
    }
    let path = folder().join(&i.name);
    std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&path, data)).map_err(|_| State::Failed)?;
    Ok(path)
}

fn install(r: &Release) -> State {
    let (Some(i), Some(sums)) = (&r.installer, &r.sums_url) else { return State::Failed };
    let path = match download(i, sums) {
        Ok(p) => p,
        Err(e) => return e,
    };
    // Virus scanners can hold a new file for a moment.
    for _ in 0..6 {
        let code = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(path.as_os_str()), INSTALLER_ARGS, None, SW_SHOWNORMAL) };
        if code.0 as isize > 32 {
            return State::Installing;
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    State::Failed
}

fn report(main: isize, state: State) {
    let state = Box::into_raw(Box::new(state));
    if unsafe { PostMessageW(Some(HWND(main as _)), WM_UPDATE, WPARAM(0), LPARAM(state as isize)) }.is_err() {
        drop(unsafe { Box::from_raw(state) });
    }
}

/// Takes the result out of a WM_UPDATE message.
pub fn received(l: LPARAM) -> State {
    *unsafe { Box::from_raw(l.0 as *mut State) }
}

pub fn check(main: HWND) {
    let main = main.0 as isize;
    std::thread::spawn(move || {
        report(main, match newest() {
            Ok(Some(r)) => State::Available(Box::new(r)),
            Ok(None) => State::Latest,
            Err(_) => State::Failed,
        })
    });
}

pub fn start_install(main: HWND, r: Release) {
    let main = main.0 as isize;
    std::thread::spawn(move || report(main, install(&r)));
}
