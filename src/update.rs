//! Checks for new versions via the GitHub releases API.
//!
//! The web version does not query GitHub: it is updated by its service
//! worker (see `web/sw.js`). Version and links are shared by both.

/// Currently installed version (from `Cargo.toml`).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Repository URL (from `Cargo.toml`, field `repository`).
pub const REPOSITORY_URL: &str = env!("CARGO_PKG_REPOSITORY");

/// Link to the documentation (README in the repository).
pub fn readme_url() -> String {
    format!("{REPOSITORY_URL}#readme")
}

/// Page listing all published versions.
pub fn releases_url() -> String {
    format!("{REPOSITORY_URL}/releases")
}

/// Result of a successful update check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// The installed version is current.
    UpToDate { latest: String },
    /// A newer version exists.
    Available { latest: String, url: String },
    /// No version has been published for the project yet.
    NoReleases,
}

/// Reasons an update check can fail. Localized messages: [`crate::i18n::update_error`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// `repository` in `Cargo.toml` is not a GitHub URL.
    NoRepository(String),
    Connection(String),
    Status(u16),
    InvalidResponse(String),
    VersionFormat(String),
    /// The background thread ended without a result.
    Aborted,
}

pub type UpdateResult = Result<UpdateStatus, UpdateError>;

/// Semantic version `MAJOR.MINOR.PATCH` (pre-release suffixes are ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// Parses e.g. `1.2.3`, `v1.2.3` or `1.2.3-beta.1`. Missing parts count as 0.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let s = s.strip_prefix(['v', 'V']).unwrap_or(s);
        let core = s.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let mut next = || -> Option<u64> {
            match parts.next() {
                None => Some(0),
                Some(p) => p.parse().ok(),
            }
        };
        let v = Version(next()?, next()?, next()?);
        if parts.next().is_some() {
            return None;
        }
        Some(v)
    }
}

/// `true` if `latest` is newer than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (Version::parse(latest), Version::parse(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Splits `https://github.com/OWNER/REPO` into `(OWNER, REPO)`.
pub fn github_owner_repo(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = rest.split('/');
    let owner = parts.next().filter(|s| !s.is_empty())?;
    let repo = parts.next().filter(|s| !s.is_empty())?;
    if parts.next().is_some() {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

/// Evaluates the JSON response of `GET /repos/{owner}/{repo}/releases/latest`.
pub fn evaluate_release_json(json: &str, current: &str) -> UpdateResult {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| UpdateError::InvalidResponse(e.to_string()))?;
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| UpdateError::InvalidResponse("tag_name missing".into()))?;
    let url = value
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(releases_url);
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    if Version::parse(&latest).is_none() {
        return Err(UpdateError::VersionFormat(tag.to_string()));
    }
    if is_newer(&latest, current) {
        Ok(UpdateStatus::Available { latest, url })
    } else {
        Ok(UpdateStatus::UpToDate { latest })
    }
}

/// Queries the latest version online (blocking – call from a background thread).
#[cfg(not(target_arch = "wasm32"))]
pub fn check_for_updates() -> UpdateResult {
    use std::time::Duration;

    let (owner, repo) = github_owner_repo(REPOSITORY_URL)
        .ok_or_else(|| UpdateError::NoRepository(REPOSITORY_URL.to_string()))?;

    // rustls needs a crypto provider; installing it more than once is harmless.
    #[allow(deprecated)] // ring has no post-quantum algorithms (yet) – irrelevant here.
    let _ = rustls::crypto::ring::default_provider().install_default();

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();

    let api = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let mut response = agent
        .get(&api)
        .header("User-Agent", concat!("HexaBit/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| UpdateError::Connection(e.to_string()))?;

    match response.status().as_u16() {
        200 => {
            let body = response
                .body_mut()
                .read_to_string()
                .map_err(|e| UpdateError::InvalidResponse(e.to_string()))?;
            evaluate_release_json(&body, CURRENT_VERSION)
        }
        404 => Ok(UpdateStatus::NoReleases),
        code => Err(UpdateError::Status(code)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parsing() {
        assert_eq!(Version::parse("1.2.3"), Some(Version(1, 2, 3)));
        assert_eq!(Version::parse("v1.2.3"), Some(Version(1, 2, 3)));
        assert_eq!(Version::parse(" V2.0 "), Some(Version(2, 0, 0)));
        assert_eq!(Version::parse("1.2.3-beta.1"), Some(Version(1, 2, 3)));
        assert_eq!(Version::parse("1.2.3+build5"), Some(Version(1, 2, 3)));
        assert_eq!(Version::parse("1.2.3.4"), None);
        assert_eq!(Version::parse("abc"), None);
        assert_eq!(Version::parse(""), None);
    }

    #[test]
    fn version_comparison_is_numeric_not_lexical() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("v0.1.1", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("broken", "0.1.0"));
    }

    #[test]
    fn current_version_is_valid() {
        assert!(Version::parse(CURRENT_VERSION).is_some());
    }

    #[test]
    fn github_url_parsing() {
        assert_eq!(
            github_owner_repo("https://github.com/alice/hexabit"),
            Some(("alice".into(), "hexabit".into()))
        );
        assert_eq!(
            github_owner_repo("https://github.com/alice/hexabit.git/"),
            Some(("alice".into(), "hexabit".into()))
        );
        assert_eq!(github_owner_repo("https://github.com/alice"), None);
        assert_eq!(github_owner_repo("https://gitlab.com/alice/x"), None);
        assert_eq!(github_owner_repo("https://github.com/a/b/c"), None);
    }

    #[test]
    fn release_json_newer() {
        let json = r#"{"tag_name":"v9.0.0","html_url":"https://example.org/r/9"}"#;
        assert_eq!(
            evaluate_release_json(json, "1.0.0"),
            Ok(UpdateStatus::Available {
                latest: "9.0.0".into(),
                url: "https://example.org/r/9".into()
            })
        );
    }

    #[test]
    fn release_json_same_or_older() {
        let json = r#"{"tag_name":"v1.0.0"}"#;
        let up_to_date = Ok(UpdateStatus::UpToDate {
            latest: "1.0.0".into(),
        });
        assert_eq!(evaluate_release_json(json, "1.0.0"), up_to_date);
        assert_eq!(evaluate_release_json(json, "1.2.0"), up_to_date);
    }

    #[test]
    fn release_json_invalid() {
        assert!(matches!(
            evaluate_release_json("not json", "1.0.0"),
            Err(UpdateError::InvalidResponse(_))
        ));
        assert!(matches!(
            evaluate_release_json("{}", "1.0.0"),
            Err(UpdateError::InvalidResponse(_))
        ));
        assert_eq!(
            evaluate_release_json(r#"{"tag_name":"nightly"}"#, "1.0.0"),
            Err(UpdateError::VersionFormat("nightly".into()))
        );
    }
}
