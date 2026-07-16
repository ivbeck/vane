//! Self-update check for installed builds (Android APK, desktop).
//!
//! Web builds are served fresh on every load, so the check is a no-op there.
//! Installed builds ask GitHub Releases for the newest tag once per launch
//! and show a banner when it beats the running version. Delivery stays
//! manual — the user taps through to the release page — so there is no
//! silent code download path.

use serde::Deserialize;
use std::fmt;

const RELEASES_API: &str = "https://api.github.com/repos/ivbeck/vane/releases/latest";

/// A `MAJOR.MINOR.PATCH` version. Field order gives derived `Ord` exactly
/// semver precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// Parse `1.2.3` or `v1.2.3`. Anything else (pre-releases, garbage from
    /// the network) is rejected rather than mis-ordered.
    pub fn parse(s: &str) -> Option<Version> {
        let mut parts = s.trim().trim_start_matches('v').split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Version {
            major,
            minor,
            patch,
        })
    }

    /// The version this binary was built as.
    pub fn current() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version is MAJOR.MINOR.PATCH")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A newer released version and where to get it.
#[derive(Debug, Clone, PartialEq)]
pub struct AvailableUpdate {
    pub version: Version,
    pub url: String,
}

#[derive(Deserialize)]
struct LatestRelease {
    tag_name: String,
    html_url: String,
}

/// Check GitHub Releases for a newer version. Returns `None` on web builds,
/// when already up to date, or on any network/parse failure (an update
/// banner is never worth an error state).
pub async fn check_for_update() -> Option<AvailableUpdate> {
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let release: LatestRelease = reqwest::Client::new()
        .get(RELEASES_API)
        .header("User-Agent", "vane-app")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let version = Version::parse(&release.tag_name)?;
    (version > Version::current()).then_some(AvailableUpdate {
        version,
        url: release.html_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_with_and_without_v_prefix() {
        let v = Version {
            major: 1,
            minor: 2,
            patch: 3,
        };
        assert_eq!(Version::parse("1.2.3"), Some(v));
        assert_eq!(Version::parse("v1.2.3"), Some(v));
        assert_eq!(Version::parse(" v1.2.3 "), Some(v));
    }

    #[test]
    fn rejects_malformed_versions() {
        for bad in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-rc1", "abc"] {
            assert_eq!(Version::parse(bad), None, "should reject {bad:?}");
        }
    }

    #[test]
    fn ordering_is_semver_precedence() {
        let parse = |s| Version::parse(s).unwrap();
        assert!(parse("1.0.0") < parse("2.0.0"));
        assert!(parse("1.9.9") < parse("1.10.0"));
        assert!(parse("0.1.9") < parse("0.2.0"));
        assert!(parse("1.0.0") == parse("v1.0.0"));
    }

    #[test]
    fn current_version_parses() {
        // Fails at test time (not in a user's hands) if someone sets a
        // non-semver crate version.
        let _ = Version::current();
    }
}
