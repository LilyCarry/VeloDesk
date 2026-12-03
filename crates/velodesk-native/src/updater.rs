use serde::Deserialize;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use tokio::process::Command;

pub const GITHUB_REPO: &str = "LilyCarry/VeloDesk";
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/LilyCarry/VeloDesk/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/LilyCarry/VeloDesk/releases";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate {
        latest_tag: String,
        html_url: String,
    },
    Available {
        info: ReleaseInfo,
        matched_asset: Option<ReleaseAsset>,
    },
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadState {
    Idle,
    Downloading { file_name: String },
    Downloaded { path: PathBuf },
    Error(String),
}

#[derive(Debug)]
pub enum UpdateEvent {
    CheckFinished(Result<ReleaseInfo, String>),
    DownloadFinished(Result<PathBuf, String>),
}

/// Apply an optional GitHub mirror prefix (e.g. `https://gh-proxy.com/`) to a target URL.
pub fn apply_mirror_prefix(target_url: &str, mirror_prefix: &str) -> String {
    let prefix = mirror_prefix.trim().trim_end_matches('/');
    if prefix.is_empty() {
        return target_url.to_string();
    }
    let normalized = if prefix.starts_with("http://") || prefix.starts_with("https://") {
        prefix.to_string()
    } else {
        format!("https://{prefix}")
    };
    format!("{normalized}/{target_url}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedSemver {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<String>,
}

fn parse_semver(raw: &str) -> Option<ParsedSemver> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p.to_string()).filter(|s| !s.is_empty())),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ParsedSemver {
        major,
        minor,
        patch,
        pre,
    })
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut it_a = a.split('.');
    let mut it_b = b.split('.');
    loop {
        match (it_a.next(), it_b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(pa), Some(pb)) => {
                let ord = match (pa.parse::<u64>(), pb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => pa.cmp(pb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

/// Returns `true` when `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let (Some(cur), Some(lat)) = (parse_semver(current), parse_semver(latest)) else {
        return false;
    };
    match (lat.major, lat.minor, lat.patch).cmp(&(cur.major, cur.minor, cur.patch)) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => match (&cur.pre, &lat.pre) {
            (None, None) => false,
            // Stable release is newer than prerelease of the same version.
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(cp), Some(lp)) => compare_prerelease(lp, cp) == Ordering::Greater,
        },
    }
}

/// Pick the best platform asset for the current OS from a GitHub Release.
pub fn select_platform_asset(assets: &[ReleaseAsset]) -> Option<ReleaseAsset> {
    select_platform_asset_for_os(assets, std::env::consts::OS)
}

pub fn select_platform_asset_for_os(
    assets: &[ReleaseAsset],
    target_os: &str,
) -> Option<ReleaseAsset> {
    if target_os == "windows" {
        let find_match = |pred: fn(&str) -> bool| -> Option<ReleaseAsset> {
            assets
                .iter()
                .find(|a| pred(&a.name.to_ascii_lowercase()))
                .cloned()
        };
        return find_match(|n| n.contains("velodesk-native") && n.contains("windows") && n.ends_with(".exe"))
            .or_else(|| find_match(|n| n.contains("velodesk-native") && n.ends_with(".exe")))
            .or_else(|| find_match(|n| n.contains("velodesk-native-windows")))
            .or_else(|| find_match(|n| n.contains("native") && n.ends_with(".exe")))
            .or_else(|| find_match(|n| n.ends_with(".exe")));
    }

    if target_os == "linux" {
        let find_match = |pred: fn(&str) -> bool| -> Option<ReleaseAsset> {
            assets
                .iter()
                .find(|a| pred(&a.name.to_ascii_lowercase()))
                .cloned()
        };
        return find_match(|n| n.contains("velodesk-native-linux"))
            .or_else(|| find_match(|n| n.contains("velodesk-native") && n.ends_with(".appimage")))
            .or_else(|| find_match(|n| n.ends_with(".appimage")))
            .or_else(|| find_match(|n| n.contains("velodesk-native") && n.contains("linux")))
            .or_else(|| find_match(|n| n.contains("linux") && (n.ends_with(".tar.gz") || n.ends_with(".tgz"))));
    }

    None
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(std::env::temp_dir)
}

fn sanitize_asset_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("velodesk-update.bin");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if cleaned.is_empty() {
        "velodesk-update.bin".to_string()
    } else {
        cleaned
    }
}

pub async fn fetch_latest_release(mirror_prefix: &str) -> Result<ReleaseInfo, String> {
    let url = apply_mirror_prefix(RELEASES_API_URL, mirror_prefix);
    let body = fetch_json_text(&url).await?;
    let mut info: ReleaseInfo = serde_json::from_str(&body)
        .map_err(|e| format!("解析 GitHub Release 元数据失败: {e}"))?;
    if info.html_url.trim().is_empty() {
        info.html_url = RELEASES_PAGE_URL.to_string();
    }
    Ok(info)
}

async fn fetch_json_text(url: &str) -> Result<String, String> {
    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = Command::new(curl_bin);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args([
        "-fsSL",
        "--connect-timeout",
        "12",
        "--max-time",
        "25",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: VeloDesk",
        url,
    ]);

    match cmd.output().await {
        Ok(out) if out.status.success() => {
            String::from_utf8(out.stdout).map_err(|e| format!("响应不是有效 UTF-8: {e}"))
        }
        Ok(out) => {
            let err_text = String::from_utf8_lossy(&out.stderr).trim().to_string();
            #[cfg(windows)]
            {
                if let Ok(ps_body) = fetch_json_powershell(url).await {
                    return Ok(ps_body);
                }
            }
            Err(if err_text.is_empty() {
                format!("请求更新接口失败 (exit {})", out.status)
            } else {
                format!("请求更新接口失败: {err_text}")
            })
        }
        Err(curl_err) => {
            #[cfg(windows)]
            {
                if let Ok(ps_body) = fetch_json_powershell(url).await {
                    return Ok(ps_body);
                }
            }
            Err(format!("无法启动 curl 请求更新: {curl_err}"))
        }
    }
}

#[cfg(windows)]
async fn fetch_json_powershell(url: &str) -> Result<String, String> {
    let escaped = url.replace('\'', "''");
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         $resp = Invoke-WebRequest -UseBasicParsing -TimeoutSec 20 -Headers @{{'Accept'='application/vnd.github+json';'User-Agent'='VeloDesk'}} -Uri '{escaped}'; \
         $resp.Content"
    );
    let mut cmd = Command::new("powershell");
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    let out = cmd.output().await.map_err(|e| e.to_string())?;
    if out.status.success() {
        String::from_utf8(out.stdout).map_err(|e| e.to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub async fn download_release_asset(
    asset: &ReleaseAsset,
    mirror_prefix: &str,
) -> Result<PathBuf, String> {
    let dl_dir = default_download_dir();
    tokio::fs::create_dir_all(&dl_dir)
        .await
        .map_err(|e| format!("无法创建下载目录 {}: {e}", dl_dir.display()))?;

    let file_name = sanitize_asset_filename(&asset.name);
    let final_path = dl_dir.join(&file_name);
    let part_path = dl_dir.join(format!("{file_name}.part"));
    let _ = tokio::fs::remove_file(&part_path).await;

    let download_url = apply_mirror_prefix(&asset.browser_download_url, mirror_prefix);
    let part_str = part_path.to_string_lossy().to_string();

    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = Command::new(curl_bin);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args([
        "-fSL",
        "--connect-timeout",
        "15",
        "--max-time",
        "600",
        "-H",
        "User-Agent: VeloDesk",
        "-o",
        &part_str,
        &download_url,
    ]);

    let ok = match cmd.output().await {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            let err_text = String::from_utf8_lossy(&out.stderr).trim().to_string();
            #[cfg(windows)]
            {
                if download_powershell(&download_url, &part_path).await.is_ok() {
                    Ok(())
                } else {
                    Err(if err_text.is_empty() {
                        format!("下载失败 (exit {})", out.status)
                    } else {
                        format!("下载失败: {err_text}")
                    })
                }
            }
            #[cfg(not(windows))]
            {
                Err(if err_text.is_empty() {
                    format!("下载失败 (exit {})", out.status)
                } else {
                    format!("下载失败: {err_text}")
                })
            }
        }
        Err(curl_err) => {
            #[cfg(windows)]
            {
                download_powershell(&download_url, &part_path)
                    .await
                    .map_err(|ps_err| format!("下载失败 (curl: {curl_err}; ps: {ps_err})"))
            }
            #[cfg(not(windows))]
            {
                Err(format!("无法启动 curl 下载: {curl_err}"))
            }
        }
    };

    if let Err(e) = ok {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(e);
    }

    if final_path.exists() {
        let _ = tokio::fs::remove_file(&final_path).await;
    }
    tokio::fs::rename(&part_path, &final_path)
        .await
        .map_err(|e| format!("保存下载文件失败: {e}"))?;

    Ok(final_path)
}

#[cfg(windows)]
async fn download_powershell(url: &str, dest: &Path) -> Result<(), String> {
    let url_esc = url.replace('\'', "''");
    let dest_esc = dest.to_string_lossy().replace('\'', "''");
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -UseBasicParsing -TimeoutSec 300 -Headers @{{'User-Agent'='VeloDesk'}} -Uri '{url_esc}' -OutFile '{dest_esc}'"
    );
    let mut cmd = Command::new("powershell");
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    let out = cmd.output().await.map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn open_release_page(url: &str) -> Result<(), String> {
    let target = if url.trim().is_empty() {
        RELEASES_PAGE_URL
    } else {
        url.trim()
    };
    webbrowser::open(target).map_err(|e| format!("无法打开浏览器: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.9", "v0.1.10"));
        assert!(is_newer_version("0.9.9", "v1.0.0"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(is_newer_version("0.2.0-beta.1", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0-beta.1"));
        assert!(is_newer_version("0.2.0-beta.1", "v0.2.0-beta.2"));
        assert!(!is_newer_version("0.1.0", "invalid-tag"));
    }

    #[test]
    fn mirror_prefix_applied_cleanly() {
        assert_eq!(
            apply_mirror_prefix(RELEASES_API_URL, ""),
            RELEASES_API_URL
        );
        assert_eq!(
            apply_mirror_prefix(RELEASES_API_URL, "https://gh-proxy.com/"),
            format!("https://gh-proxy.com/{RELEASES_API_URL}")
        );
        assert_eq!(
            apply_mirror_prefix(RELEASES_API_URL, "gh-proxy.com"),
            format!("https://gh-proxy.com/{RELEASES_API_URL}")
        );
    }

    #[test]
    fn platform_asset_selection_matches_windows_and_linux() {
        let assets = vec![
            ReleaseAsset {
                name: "VeloDesk-android.apk".into(),
                browser_download_url: "https://example.com/app.apk".into(),
                size: 4_000_000,
            },
            ReleaseAsset {
                name: "velodesk-host-windows-x64.exe".into(),
                browser_download_url: "https://example.com/host.exe".into(),
                size: 5_000_000,
            },
            ReleaseAsset {
                name: "velodesk-native-windows-x64.exe".into(),
                browser_download_url: "https://example.com/native.exe".into(),
                size: 8_000_000,
            },
            ReleaseAsset {
                name: "velodesk-native-linux-x64.AppImage".into(),
                browser_download_url: "https://example.com/native.AppImage".into(),
                size: 9_000_000,
            },
        ];

        let win = select_platform_asset_for_os(&assets, "windows").unwrap();
        assert_eq!(win.name, "velodesk-native-windows-x64.exe");

        let lin = select_platform_asset_for_os(&assets, "linux").unwrap();
        assert_eq!(lin.name, "velodesk-native-linux-x64.AppImage");
    }

    #[test]
    fn sanitize_filename_strips_traversal() {
        assert_eq!(
            sanitize_asset_filename("../../evil:name.exe"),
            "evil_name.exe"
        );
    }
}
