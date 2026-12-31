use crate::win32::to_wide_null;
use serde::Deserialize;
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
    BCryptHashData, BCryptOpenAlgorithmProvider, BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE,
    BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCRYPT_SHA256_ALGORITHM,
};

pub const GITHUB_REPO: &str = "lukewaller00/DesktopManager";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseAssetKind {
    Installer,
    PortableExe,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub release_url: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_kind: ReleaseAssetKind,
    pub asset_size: u64,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ReadyUpgrade {
    pub file_path: PathBuf,
    pub kind: ReleaseAssetKind,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate {
        checked_version: String,
    },
    Available(UpdateInfo),
    Downloading {
        version: String,
        downloaded: u64,
        total: u64,
    },
    Verifying {
        version: String,
    },
    Error(String),
}

#[derive(Clone)]
pub struct UpdateWorker {
    status: Arc<Mutex<UpdateStatus>>,
    ready: Arc<Mutex<Option<ReadyUpgrade>>>,
    busy: Arc<AtomicBool>,
}

impl Default for UpdateWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateWorker {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(UpdateStatus::Idle)),
            ready: Arc::new(Mutex::new(None)),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.status
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateStatus::Idle)
    }

    pub fn take_ready_upgrade(&self) -> Option<ReadyUpgrade> {
        self.ready.lock().ok().and_then(|mut g| g.take())
    }

    pub fn is_available(&self) -> bool {
        self.status
            .lock()
            .is_ok_and(|g| matches!(*g, UpdateStatus::Available(_)))
    }

    pub fn check_for_updates(&self, ctx: egui::Context, window_hidden: Arc<AtomicBool>) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(mut g) = self.status.lock() {
            *g = UpdateStatus::Checking;
        }
        if !window_hidden.load(Ordering::SeqCst) {
            ctx.request_repaint();
        }

        let status_arc = Arc::clone(&self.status);
        let busy_arc = Arc::clone(&self.busy);
        let installed = is_installed_mode();

        let _ = thread::Builder::new()
            .name("update-check".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let result = fetch_latest_update(installed);
                if let Ok(mut g) = status_arc.lock() {
                    *g = match result {
                        Ok(Some(info)) => UpdateStatus::Available(info),
                        Ok(None) => UpdateStatus::UpToDate {
                            checked_version: CURRENT_VERSION.to_string(),
                        },
                        Err(e) => UpdateStatus::Error(e),
                    };
                }
                busy_arc.store(false, Ordering::SeqCst);
                if !window_hidden.load(Ordering::SeqCst) {
                    ctx.request_repaint();
                }
            });
    }

    pub fn start_download(
        &self,
        info: UpdateInfo,
        ctx: egui::Context,
        window_hidden: Arc<AtomicBool>,
    ) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let version = info.version.clone();
        if let Ok(mut g) = self.status.lock() {
            *g = UpdateStatus::Downloading {
                version: version.clone(),
                downloaded: 0,
                total: info.asset_size,
            };
        }
        if !window_hidden.load(Ordering::SeqCst) {
            ctx.request_repaint();
        }

        let status_arc = Arc::clone(&self.status);
        let ready_arc = Arc::clone(&self.ready);
        let busy_arc = Arc::clone(&self.busy);

        let _ = thread::Builder::new()
            .name("update-download".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let result = download_and_verify(&info, &status_arc, &ctx, &window_hidden);
                match result {
                    Ok(path) => {
                        if let Ok(mut r) = ready_arc.lock() {
                            *r = Some(ReadyUpgrade {
                                file_path: path,
                                kind: info.asset_kind,
                            });
                        }
                    }
                    Err(e) => {
                        if let Ok(mut g) = status_arc.lock() {
                            *g = UpdateStatus::Error(e);
                        }
                    }
                }
                busy_arc.store(false, Ordering::SeqCst);
                if !window_hidden.load(Ordering::SeqCst) {
                    ctx.request_repaint();
                }
            });
    }
}

pub fn is_installed_mode() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if let Some(dir) = exe.parent() {
        if dir.join("unins000.exe").exists() {
            return true;
        }
    }
    let path_lc = exe.to_string_lossy().to_ascii_lowercase();
    path_lc.contains(r"\programs\desktopmanager\")
        || path_lc.contains(r"\program files\desktopmanager\")
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

pub fn parse_sha256_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for line in sums_text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        let file_only = name.rsplit(['/', '\\']).next().unwrap_or(name);
        if file_only.to_ascii_lowercase() == target
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn select_release_asset(
    assets: &[(String, String, u64)],
    installed_mode: bool,
) -> Option<(String, String, ReleaseAssetKind, u64)> {
    let find_installer = || {
        assets.iter().find(|(name, _, _)| {
            let lc = name.to_ascii_lowercase();
            lc.starts_with("desktopmanager-setup-") && lc.ends_with(".exe")
        })
    };
    let find_exe = || {
        assets.iter().find(|(name, _, _)| {
            let lc = name.to_ascii_lowercase();
            lc == "desktop-manager.exe"
        })
    };

    if installed_mode {
        if let Some((n, u, s)) = find_installer() {
            return Some((n.clone(), u.clone(), ReleaseAssetKind::Installer, *s));
        }
        if let Some((n, u, s)) = find_exe() {
            return Some((n.clone(), u.clone(), ReleaseAssetKind::PortableExe, *s));
        }
    } else {
        if let Some((n, u, s)) = find_exe() {
            return Some((n.clone(), u.clone(), ReleaseAssetKind::PortableExe, *s));
        }
        if let Some((n, u, s)) = find_installer() {
            return Some((n.clone(), u.clone(), ReleaseAssetKind::Installer, *s));
        }
    }
    None
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

fn fetch_latest_update(installed_mode: bool) -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", GITHUB_REPO);
    let body = winhttp_get_bytes(&url, true)?;
    let release: GhRelease =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid release metadata: {}", e))?;

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(None);
    }

    let asset_tuples: Vec<(String, String, u64)> = release
        .assets
        .iter()
        .map(|a| (a.name.clone(), a.browser_download_url.clone(), a.size))
        .collect();

    let Some((asset_name, asset_url, asset_kind, asset_size)) =
        select_release_asset(&asset_tuples, installed_mode)
    else {
        return Err(format!(
            "Update {} found, but no Windows download asset was attached to the release.",
            release.tag_name
        ));
    };

    let expected_sha256 = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .and_then(|sums_asset| winhttp_get_bytes(&sums_asset.browser_download_url, false).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| parse_sha256_for_asset(&text, &asset_name));

    let notes = release
        .body
        .unwrap_or_default()
        .trim()
        .chars()
        .take(1200)
        .collect();

    Ok(Some(UpdateInfo {
        version: release.tag_name.trim_start_matches(['v', 'V']).to_string(),
        release_url: release.html_url,
        notes,
        asset_name,
        asset_url,
        asset_kind,
        asset_size,
        expected_sha256,
    }))
}

fn download_and_verify(
    info: &UpdateInfo,
    status_arc: &Arc<Mutex<UpdateStatus>>,
    ctx: &egui::Context,
    window_hidden: &Arc<AtomicBool>,
) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("DesktopManager-Update");
    let _ = fs::create_dir_all(&dir);
    let dest = dir.join(&info.asset_name);

    let version = info.version.clone();
    winhttp_download_to_file(&info.asset_url, &dest, info.asset_size, |dl, total| {
        if let Ok(mut g) = status_arc.lock() {
            *g = UpdateStatus::Downloading {
                version: version.clone(),
                downloaded: dl,
                total,
            };
        }
        if !window_hidden.load(Ordering::SeqCst) {
            ctx.request_repaint();
        }
    })?;

    if let Some(expected) = &info.expected_sha256 {
        if let Ok(mut g) = status_arc.lock() {
            *g = UpdateStatus::Verifying {
                version: info.version.clone(),
            };
        }
        if !window_hidden.load(Ordering::SeqCst) {
            ctx.request_repaint();
        }
        let actual = sha256_file_win32(&dest)?;
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&dest);
            return Err(format!(
                "SHA-256 verification failed for {} (expected {}, got {}).",
                info.asset_name,
                &expected[..12.min(expected.len())],
                &actual[..12.min(actual.len())]
            ));
        }
    }

    Ok(dest)
}

pub fn launch_upgrade_and_prepare_exit(upgrade: &ReadyUpgrade) -> Result<(), String> {
    match upgrade.kind {
        ReleaseAssetKind::Installer => {
            Command::new(&upgrade.file_path)
                .args([
                    "/VERYSILENT",
                    "/SUPPRESSMSGBOXES",
                    "/NORESTART",
                    "/CLOSEAPPLICATIONS",
                    "/RESTARTAPPLICATIONS",
                ])
                .spawn()
                .map_err(|e| format!("Failed launching installer: {}", e))?;
            Ok(())
        }
        ReleaseAssetKind::PortableExe => {
            let current_exe = std::env::current_exe()
                .map_err(|e| format!("Failed resolving current executable path: {}", e))?;
            let pid = std::process::id();
            let dir = std::env::temp_dir().join("DesktopManager-Update");
            let _ = fs::create_dir_all(&dir);
            let script_path = dir.join("apply_update.cmd");

            let cur_s = current_exe.to_string_lossy();
            let new_s = upgrade.file_path.to_string_lossy();
            let old_s = format!("{}.old", cur_s);

            let script = format!(
                "@echo off\r\n\
setlocal\r\n\
set \"PID={pid}\"\r\n\
set \"OLD={cur}\"\r\n\
set \"BAK={old}\"\r\n\
set \"NEW={new}\"\r\n\
:wait\r\n\
tasklist /FI \"PID eq %PID%\" 2>NUL | find /I \"%PID%\" >NUL\r\n\
if not errorlevel 1 (\r\n\
  timeout /t 1 /nobreak >NUL\r\n\
  goto wait\r\n\
)\r\n\
if exist \"%BAK%\" del /F /Q \"%BAK%\" >NUL 2>&1\r\n\
move /Y \"%OLD%\" \"%BAK%\" >NUL 2>&1\r\n\
move /Y \"%NEW%\" \"%OLD%\" >NUL 2>&1\r\n\
if errorlevel 1 (\r\n\
  if exist \"%BAK%\" move /Y \"%BAK%\" \"%OLD%\" >NUL 2>&1\r\n\
  goto done\r\n\
)\r\n\
start \"\" \"%OLD%\"\r\n\
timeout /t 2 /nobreak >NUL\r\n\
del /F /Q \"%BAK%\" >NUL 2>&1\r\n\
:done\r\n\
del /F /Q \"%~f0\" >NUL 2>&1\r\n",
                pid = pid,
                cur = cur_s,
                old = old_s,
                new = new_s,
            );

            fs::write(&script_path, script)
                .map_err(|e| format!("Failed writing portable updater script: {}", e))?;

            Command::new("cmd")
                .args(["/C", script_path.to_str().unwrap_or("")])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Failed launching portable updater: {}", e))?;
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Native WinHTTP HTTPS Client (TLS 1.3 + System Proxy, Zero External Crates)
// ---------------------------------------------------------------------------
struct ParsedUrl {
    host: String,
    port: u16,
    path_and_query: String,
}

fn parse_https_url(url: &str) -> Result<ParsedUrl, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Only https:// URLs are supported".to_string())?;
    let (authority, path_part) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rfind(':') {
        Some(idx) => {
            let p = authority[idx + 1..].parse::<u16>().unwrap_or(443);
            (&authority[..idx], p)
        }
        None => (authority, 443),
    };
    if host.is_empty() {
        return Err("Empty HTTPS host".to_string());
    }
    Ok(ParsedUrl {
        host: host.to_string(),
        port,
        path_and_query: path_part.to_string(),
    })
}

struct WinHttpGuard(*mut c_void);

impl Drop for WinHttpGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn winhttp_open_request(url: &str, github_api: bool) -> Result<(WinHttpGuard, WinHttpGuard, WinHttpGuard, u64), String> {
    let parsed = parse_https_url(url)?;
    let ua = to_wide_null(&format!("DesktopManager/{}", CURRENT_VERSION));
    let host_w = to_wide_null(&parsed.host);
    let verb_w = to_wide_null("GET");
    let path_w = to_wide_null(&parsed.path_and_query);
    let headers_w = if github_api {
        Some(to_wide_null(
            "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n",
        ))
    } else {
        None
    };

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let session_g = WinHttpGuard(session);

        let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        let _ = WinHttpSetOption(
            Some(session),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(std::slice::from_raw_parts(
                &policy as *const u32 as *const u8,
                std::mem::size_of::<u32>(),
            )),
        );

        let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), parsed.port, 0);
        if connect.is_null() {
            return Err(format!("WinHttpConnect failed for {}", parsed.host));
        }
        let connect_g = WinHttpGuard(connect);

        let request = WinHttpOpenRequest(
            connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let request_g = WinHttpGuard(request);

        let hdr_slice = headers_w.as_deref().map(|w| &w[..w.len().saturating_sub(1)]);
        WinHttpSendRequest(request, hdr_slice, None, 0, 0, 0)
            .map_err(|e| format!("Network request failed: {}", e))?;

        WinHttpReceiveResponse(request, std::ptr::null_mut())
            .map_err(|e| format!("Failed receiving response: {}", e))?;

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut c_void),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("Failed reading HTTP status: {}", e))?;

        if !(200..300).contains(&status_code) {
            return Err(match status_code {
                404 => "No published GitHub release found yet.".to_string(),
                403 | 429 => "GitHub API rate limit reached. Try again later.".to_string(),
                code => format!("Server returned HTTP {}", code),
            });
        }

        let mut content_len: u32 = 0;
        let mut cl_size = std::mem::size_of::<u32>() as u32;
        let total = if WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut content_len as *mut u32 as *mut c_void),
            &mut cl_size,
            std::ptr::null_mut(),
        )
        .is_ok()
        {
            content_len as u64
        } else {
            0
        };

        Ok((session_g, connect_g, request_g, total))
    }
}

fn winhttp_get_bytes(url: &str, github_api: bool) -> Result<Vec<u8>, String> {
    let (_s, _c, req, _total) = winhttp_open_request(url, github_api)?;
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let mut avail: u32 = 0;
        unsafe {
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("WinHttpQueryDataAvailable failed: {}", e))?;
        }
        if avail == 0 {
            break;
        }
        let to_read = (avail as usize).min(buf.len()) as u32;
        let mut read: u32 = 0;
        unsafe {
            WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, to_read, &mut read)
                .map_err(|e| format!("WinHttpReadData failed: {}", e))?;
        }
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buf[..read as usize]);
        if out.len() > 8 * 1024 * 1024 {
            return Err("Response exceeded 8 MB limit".to_string());
        }
    }
    Ok(out)
}

fn winhttp_download_to_file(
    url: &str,
    dest: &Path,
    expected_total: u64,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    let (_s, _c, req, header_total) = winhttp_open_request(url, false)?;
    let total = if header_total > 0 {
        header_total
    } else {
        expected_total
    };
    let mut file =
        File::create(dest).map_err(|e| format!("Failed creating {}: {}", dest.display(), e))?;
    let mut buf = [0u8; 32 * 1024];
    let mut downloaded: u64 = 0;

    loop {
        let mut avail: u32 = 0;
        unsafe {
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("Download read error: {}", e))?;
        }
        if avail == 0 {
            break;
        }
        let to_read = (avail as usize).min(buf.len()) as u32;
        let mut read: u32 = 0;
        unsafe {
            WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, to_read, &mut read)
                .map_err(|e| format!("Download read error: {}", e))?;
        }
        if read == 0 {
            break;
        }
        file.write_all(&buf[..read as usize])
            .map_err(|e| format!("Disk write error: {}", e))?;
        downloaded += read as u64;
        on_progress(downloaded, total);
    }

    file.flush()
        .map_err(|e| format!("Disk flush error: {}", e))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Native Win32 BCrypt SHA-256 Hashing
// ---------------------------------------------------------------------------
struct AlgGuard(BCRYPT_ALG_HANDLE);
impl Drop for AlgGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptCloseAlgorithmProvider(self.0, 0);
        }
    }
}

struct HashGuard(BCRYPT_HASH_HANDLE);
impl Drop for HashGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptDestroyHash(self.0);
        }
    }
}

#[cfg(test)]
pub fn sha256_bytes_win32(data: &[u8]) -> Result<String, String> {
    let mut alg = BCRYPT_ALG_HANDLE::default();
    unsafe {
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            PCWSTR::null(),
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
        .ok()
        .map_err(|e| format!("BCryptOpenAlgorithmProvider failed: {}", e))?;
    }
    let alg_g = AlgGuard(alg);

    let mut hash = BCRYPT_HASH_HANDLE::default();
    unsafe {
        BCryptCreateHash(alg_g.0, &mut hash, None, None, 0)
            .ok()
            .map_err(|e| format!("BCryptCreateHash failed: {}", e))?;
    }
    let hash_g = HashGuard(hash);

    unsafe {
        BCryptHashData(hash_g.0, data, 0)
            .ok()
            .map_err(|e| format!("BCryptHashData failed: {}", e))?;
    }

    let mut digest = [0u8; 32];
    unsafe {
        BCryptFinishHash(hash_g.0, &mut digest, 0)
            .ok()
            .map_err(|e| format!("BCryptFinishHash failed: {}", e))?;
    }
    Ok(bytes_to_hex(&digest))
}

pub fn sha256_file_win32(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Failed opening {}: {}", path.display(), e))?;

    let mut alg = BCRYPT_ALG_HANDLE::default();
    unsafe {
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            PCWSTR::null(),
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
        .ok()
        .map_err(|e| format!("BCryptOpenAlgorithmProvider failed: {}", e))?;
    }
    let alg_g = AlgGuard(alg);

    let mut hash = BCRYPT_HASH_HANDLE::default();
    unsafe {
        BCryptCreateHash(alg_g.0, &mut hash, None, None, 0)
            .ok()
            .map_err(|e| format!("BCryptCreateHash failed: {}", e))?;
    }
    let hash_g = HashGuard(hash);

    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed reading {}: {}", path.display(), e))?;
        if n == 0 {
            break;
        }
        unsafe {
            BCryptHashData(hash_g.0, &buf[..n], 0)
                .ok()
                .map_err(|e| format!("BCryptHashData failed: {}", e))?;
        }
    }

    let mut digest = [0u8; 32];
    unsafe {
        BCryptFinishHash(hash_g.0, &mut digest, 0)
            .ok()
            .map_err(|e| format!("BCryptFinishHash failed: {}", e))?;
    }
    Ok(bytes_to_hex(&digest))
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{:02x}", b);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_semver("V2.0.1-beta"), Some((2, 0, 1)));
        assert!(is_newer_version("1.1.0", "v1.2.0"));
        assert!(is_newer_version("1.2.0", "1.2.1"));
        assert!(!is_newer_version("1.2.0", "v1.2.0"));
        assert!(!is_newer_version("1.2.0", "1.1.9"));
    }

    #[test]
    fn parse_sha256sums_formats() {
        let sample = "\
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  DesktopManager-Setup-1.2.0.exe
fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210 *dist/desktop-manager.exe
";
        assert_eq!(
            parse_sha256_for_asset(sample, "DesktopManager-Setup-1.2.0.exe"),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string())
        );
        assert_eq!(
            parse_sha256_for_asset(sample, "desktop-manager.exe"),
            Some("fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210".to_string())
        );
        assert_eq!(parse_sha256_for_asset(sample, "missing.exe"), None);
    }

    #[test]
    fn bcrypt_sha256_nist_vector() {
        assert_eq!(
            sha256_bytes_win32(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn select_release_asset_modes() {
        let assets = vec![
            (
                "DesktopManager-Setup-1.2.0.exe".to_string(),
                "https://example.com/setup.exe".to_string(),
                1_500_000,
            ),
            (
                "desktop-manager.exe".to_string(),
                "https://example.com/app.exe".to_string(),
                2_000_000,
            ),
        ];

        let inst = select_release_asset(&assets, true).unwrap();
        assert_eq!(inst.2, ReleaseAssetKind::Installer);
        assert_eq!(inst.0, "DesktopManager-Setup-1.2.0.exe");

        let port = select_release_asset(&assets, false).unwrap();
        assert_eq!(port.2, ReleaseAssetKind::PortableExe);
        assert_eq!(port.0, "desktop-manager.exe");
    }
}
