//! Check GitHub Releases for a newer Arvix. Statements are never sent.

use serde_json::Value;
use std::time::Duration;

pub const REPO: &str = "https://github.com/CloverCLC/Arvix";
pub const RELEASES: &str = "https://github.com/CloverCLC/Arvix/releases";
const LATEST: &str = "https://api.github.com/repos/CloverCLC/Arvix/releases/latest";
const RELEASE_LIST: &str = "https://api.github.com/repos/CloverCLC/Arvix/releases?per_page=5";
const TAGS: &str = "https://api.github.com/repos/CloverCLC/Arvix/tags?per_page=5";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub version: String,
    pub url: String,
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Looks up the newest published version. A missing GitHub Release falls
/// back to tags, so a version tag still counts before assets are attached.
pub fn check() -> Result<Remote, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .user_agent(&format!("Arvix/{}", current()))
        .build();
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
                url: format!("{REPO}/releases/tag/{name}"),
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
        .unwrap_or(RELEASES);
    let assets = value.get("assets").and_then(Value::as_array);
    let download = assets
        .into_iter()
        .flatten()
        .find_map(|asset| {
            let name = asset.get("name")?.as_str()?;
            let url = asset.get("browser_download_url")?.as_str()?;
            name.to_ascii_lowercase()
                .ends_with(".zip")
                .then(|| url.to_owned())
        })
        .or_else(|| {
            assets.into_iter().flatten().find_map(|asset| {
                let name = asset.get("name")?.as_str()?;
                let url = asset.get("browser_download_url")?.as_str()?;
                name.eq_ignore_ascii_case("arvix.exe")
                    .then(|| url.to_owned())
            })
        });
    Some(Remote {
        version: strip_v(tag),
        url: download.unwrap_or_else(|| page.to_owned()),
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
    fn release_json_prefers_the_zip() {
        let remote = parse_release(
            r#"{
                "tag_name": "v0.4.0",
                "html_url": "https://github.com/CloverCLC/Arvix/releases/tag/v0.4.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                    {"name": "notes.txt", "browser_download_url": "https://example/notes.txt"},
                    {"name": "Arvix-v0.4.0-windows-x64.zip", "browser_download_url": "https://example/arvix.zip"}
                ]
            }"#,
        )
        .unwrap();
        assert_eq!(remote.version, "0.4.0");
        assert_eq!(remote.url, "https://example/arvix.zip");
    }
}
