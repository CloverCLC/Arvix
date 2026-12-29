//! Check GitHub Releases for a newer Arvix. Statements are never sent.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub const REPO: &str = "https://github.com/CloverCLC/Arvix";
pub const RELEASES: &str = "https://github.com/CloverCLC/Arvix/releases";
const LATEST: &str = "https://api.github.com/repos/CloverCLC/Arvix/releases/latest";
const RELEASE_LIST: &str = "https://api.github.com/repos/CloverCLC/Arvix/releases?per_page=5";
const TAGS: &str = "https://api.github.com/repos/CloverCLC/Arvix/tags?per_page=5";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub version: String,
    pub page: String,
    pub portable: String,
    pub setup: Option<String>,
    pub sums: Option<String>,
}

impl Remote {
    /// Portable copies open the portable file. Installed copies prefer Setup.
    pub fn download_url(&self, installed: bool) -> &str {
        if installed {
            self.setup.as_deref().unwrap_or(&self.page)
        } else {
            &self.portable
        }
    }
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Looks up the newest published version. A missing GitHub Release falls
/// back to tags, so a version tag still counts before assets are attached.
pub fn check() -> Result<Remote, String> {
    let agent = agent(15);
    if let Some(remote) = fetch_release(&agent, LATEST)? {
        return Ok(remote);
    }
    if let Some(remote) = fetch_release_list(&agent)? {
        return Ok(remote);
    }
    fetch_tag(&agent)?.ok_or_else(|| "没有找到发布信息".into())
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    nums(remote) > nums(current)
}

/// Downloads the Setup package, checks SHA-256, and returns the saved file.
pub fn download_setup(remote: &Remote) -> Result<PathBuf, String> {
    let url = remote
        .setup
        .as_deref()
        .ok_or_else(|| "这个版本没有安装包".to_owned())?;
    let name = file_name(url).unwrap_or_else(|| format!("Arvix_{}_x64-setup.exe", remote.version));
    let dir = update_dir()?;
    fs::create_dir_all(&dir).map_err(|_| "无法创建更新缓存目录".to_owned())?;
    let dest = dir.join(&name);
    let part = dir.join(format!("{name}.part"));
    download(url, &part)?;
    if let Some(sums_url) = remote.sums.as_deref() {
        let sums = fetch_text(sums_url)?;
        let expect =
            sum_for(&sums, &name).ok_or_else(|| "发布校验文件里没有这个安装包".to_owned())?;
        let actual = sha256_file(&part)?;
        if !actual.eq_ignore_ascii_case(&expect) {
            let _ = fs::remove_file(&part);
            return Err("安装包校验失败".into());
        }
    }
    let _ = fs::remove_file(&dest);
    fs::rename(&part, &dest).map_err(|_| "无法保存安装包".to_owned())?;
    Ok(dest)
}

/// Starts Setup in update mode. The installer asks for administrator permission.
pub fn launch_setup(path: &Path) -> Result<(), String> {
    shell_open(path, Some("/UPDATE")).map_err(|_| "无法启动安装程序".into())
}

/// Starts the uninstaller beside this installed copy.
pub fn launch_uninstaller() -> Result<(), String> {
    let path = crate::store::uninstaller().ok_or_else(|| "找不到卸载程序".to_owned())?;
    shell_open(&path, None).map_err(|_| "无法启动卸载程序".into())
}

fn shell_open(path: &Path, args: Option<&str>) -> Result<(), ()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let params: Vec<u16> = args.unwrap_or("").encode_utf16().chain(Some(0)).collect();
        let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                if args.is_some() {
                    params.as_ptr()
                } else {
                    std::ptr::null()
                },
                std::ptr::null(),
                1,
            )
        };
        if (result as isize) <= 32 {
            Err(())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        let mut command = std::process::Command::new(path);
        if let Some(args) = args {
            command.arg(args);
        }
        command.spawn().map(|_| ()).map_err(|_| ())
    }
}

#[cfg(windows)]
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut core::ffi::c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> isize;
}

fn update_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or_else(|| "找不到本机缓存目录".to_owned())?;
    Ok(PathBuf::from(base).join("Arvix").join("updates"))
}

fn agent(read_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(read_secs))
        .user_agent(&format!("Arvix/{}", current()))
        .build()
}

fn nums(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn fetch_release(agent: &ureq::Agent, url: &str) -> Result<Option<Remote>, String> {
    match get(agent, url)? {
        Fetch::Missing => Ok(None),
        Fetch::Body(body) => parse_release(&body).map(Some),
    }
}

fn fetch_release_list(agent: &ureq::Agent) -> Result<Option<Remote>, String> {
    match get(agent, RELEASE_LIST)? {
        Fetch::Missing => Ok(None),
        Fetch::Body(body) => {
            let list: Vec<Value> = serde_json::from_str(&body)
                .map_err(|_| "GitHub 返回的发布信息无法读取".to_owned())?;
            Ok(list.iter().find_map(release_from))
        }
    }
}

fn fetch_tag(agent: &ureq::Agent) -> Result<Option<Remote>, String> {
    match get(agent, TAGS)? {
        Fetch::Missing => Ok(None),
        Fetch::Body(body) => {
            let list: Vec<Value> = serde_json::from_str(&body)
                .map_err(|_| "GitHub 返回的发布信息无法读取".to_owned())?;
            let Some(name) = list
                .first()
                .and_then(|tag| tag.get("name"))
                .and_then(Value::as_str)
            else {
                return Ok(None);
            };
            Ok(Some(Remote {
                version: strip_v(name),
                page: format!("{REPO}/releases/tag/{name}"),
                portable: format!("{REPO}/releases/tag/{name}"),
                setup: None,
                sums: None,
            }))
        }
    }
}

enum Fetch {
    Missing,
    Body(String),
}

fn get(agent: &ureq::Agent, url: &str) -> Result<Fetch, String> {
    match agent
        .get(url)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(resp) => resp
            .into_string()
            .map(Fetch::Body)
            .map_err(|_| "GitHub 返回的发布信息无法读取".into()),
        Err(ureq::Error::Status(404, _)) => Ok(Fetch::Missing),
        Err(ureq::Error::Status(code, _)) => Err(format!("GitHub 返回错误 {code}")),
        Err(_) => Err("无法连接 GitHub".into()),
    }
}

fn fetch_text(url: &str) -> Result<String, String> {
    match get(&agent(30), url)? {
        Fetch::Body(body) => Ok(body),
        Fetch::Missing => Err("没有找到发布校验文件".into()),
    }
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    let resp = agent(120)
        .get(url)
        .call()
        .map_err(|_| "无法下载安装包".to_owned())?;
    let mut reader = resp.into_reader();
    let mut file = File::create(dest).map_err(|_| "无法写入安装包".to_owned())?;
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|_| "下载安装包时中断".to_owned())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|_| "无法写入安装包".to_owned())?;
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|_| "无法读取安装包".to_owned())?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|_| "无法读取安装包".to_owned())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn parse_release(body: &str) -> Result<Remote, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|_| "GitHub 返回的发布信息无法读取".to_owned())?;
    release_from(&value).ok_or_else(|| "没有找到发布信息".into())
}

fn release_from(value: &Value) -> Option<Remote> {
    if value.get("draft").and_then(Value::as_bool) == Some(true)
        || value.get("prerelease").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let tag = value.get("tag_name")?.as_str()?;
    let page = value
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or(RELEASES)
        .to_owned();
    let assets = value.get("assets").and_then(Value::as_array);
    let find = |pred: &dyn Fn(&str) -> bool| {
        assets.into_iter().flatten().find_map(|asset| {
            let name = asset.get("name")?.as_str()?;
            let url = asset.get("browser_download_url")?.as_str()?;
            pred(&name.to_ascii_lowercase()).then(|| url.to_owned())
        })
    };
    let setup = find(&|name| name.ends_with("-setup.exe"));
    let portable = find(&|name| name.ends_with("_x64.exe") && !name.ends_with("-setup.exe"))
        .or_else(|| find(&|name| name == "arvix.exe"))
        .or_else(|| find(&|name| name.ends_with(".zip")))
        .unwrap_or_else(|| page.clone());
    let sums = find(&|name| name == "sha256sums.txt");
    Some(Remote {
        version: strip_v(tag),
        page,
        portable,
        setup,
        sums,
    })
}

fn file_name(url: &str) -> Option<String> {
    url.rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

fn sum_for(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let (hash, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        file.eq_ignore_ascii_case(name)
            .then(|| hash.trim().to_owned())
    })
}

fn strip_v(version: &str) -> String {
    version.trim().trim_start_matches(['v', 'V']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_versions_compare_by_number() {
        assert!(is_newer("v0.3.1", "0.3.0"));
        assert!(is_newer("0.4.0", "0.3.9"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));
    }

    #[test]
    fn release_json_separates_setup_and_portable() {
        let remote = parse_release(
            r#"{
                "tag_name": "v0.4.0",
                "html_url": "https://github.com/CloverCLC/Arvix/releases/tag/v0.4.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                    {"name": "notes.txt", "browser_download_url": "https://example/notes.txt"},
                    {"name": "Arvix_0.4.0_x64.exe", "browser_download_url": "https://example/arvix.exe"},
                    {"name": "Arvix_0.4.0_x64-setup.exe", "browser_download_url": "https://example/setup.exe"},
                    {"name": "SHA256SUMS.txt", "browser_download_url": "https://example/SHA256SUMS.txt"}
                ]
            }"#,
        )
        .unwrap();
        assert_eq!(remote.version, "0.4.0");
        assert_eq!(remote.portable, "https://example/arvix.exe");
        assert_eq!(remote.setup.as_deref(), Some("https://example/setup.exe"));
        assert_eq!(
            remote.sums.as_deref(),
            Some("https://example/SHA256SUMS.txt")
        );
        assert_eq!(remote.download_url(false), "https://example/arvix.exe");
        assert_eq!(remote.download_url(true), "https://example/setup.exe");
    }

    #[test]
    fn checksum_line_matches_the_setup_name() {
        let sums = "abc  Arvix_0.4.0_x64.exe\ndef  Arvix_0.4.0_x64-setup.exe\n";
        assert_eq!(
            sum_for(sums, "Arvix_0.4.0_x64-setup.exe").as_deref(),
            Some("def")
        );
    }
}
