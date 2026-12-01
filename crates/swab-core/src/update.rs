use std::ffi::OsString;
use std::fmt;
use std::path::Path;

pub const LATEST_URL: &str = "https://github.com/EvanPluchart/swab/releases/latest";
const TAG_PREFIX: &str = "https://github.com/EvanPluchart/swab/releases/tag/";
const DOWNLOAD_PREFIX: &str = "https://github.com/EvanPluchart/swab/releases/download/";

pub const SUMS_MAX_BYTES: u64 = 64 * 1024;
pub const ARTIFACT_MAX_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub year: u32,
    pub month: u32,
    pub number: u32,
}

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let mut parts = text.split('.');
        let mut next = || -> Option<u32> {
            let part = parts.next()?;
            let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            if !digits {
                return None;
            }
            part.parse().ok()
        };

        let version = Version {
            year: next()?,
            month: next()?,
            number: next()?,
        };

        parts.next().is_none().then_some(version)
    }

    pub fn download_url(self, file: &str) -> String {
        format!("{DOWNLOAD_PREFIX}v{self}/{file}")
    }

    pub fn release_page(self) -> String {
        format!("{TAG_PREFIX}v{self}")
    }

    pub fn artifact(self) -> String {
        format!("Swab-{self}-macos-arm64.dmg")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.year, self.month, self.number)
    }
}

pub fn newer(current: &str, latest: Version) -> Option<Version> {
    (Version::parse(current)? < latest).then_some(latest)
}

pub fn latest_from_head(head: &str) -> Option<Version> {
    let head = head.replace("\r\n", "\n");
    let last_response = head
        .split("\n\n")
        .filter(|block| !block.trim().is_empty())
        .last()?;

    let mut lines = last_response.lines();
    let mut status = lines.next()?.split_whitespace();
    let redirected = status.next()?.starts_with("HTTP/") && status.next()? == "302";
    if !redirected {
        return None;
    }

    let location = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("location")
            .then(|| value.trim())
    })?;
    let tag = location.strip_prefix(TAG_PREFIX)?;

    Version::parse(tag.strip_suffix('/').unwrap_or(tag))
}

pub fn checksum_for(sums: &str, file: &str) -> Option<[u8; 32]> {
    sums.lines().find_map(|line| {
        let (hex, name) = line.trim().split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        (name == file).then(|| parse_hex(hex)).flatten()
    })
}

fn parse_hex(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }

    let mut bytes = [0u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }

    Some(bytes)
}

pub fn check_args(current: &str) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--disable",
        "--silent",
        "--head",
        "--max-time",
        "10",
        "--proto",
        "=https",
        "--max-redirs",
        "0",
        "--user-agent",
    ]
    .map(OsString::from)
    .into();
    args.push(format!("Swab/{current}").into());
    args.extend(["--", LATEST_URL].map(OsString::from));

    args
}

pub fn download_args(current: &str, url: &str, output: &Path, max_bytes: u64) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--disable",
        "--silent",
        "--show-error",
        "--fail",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        "600",
        "--max-filesize",
    ]
    .map(OsString::from)
    .into();
    args.push(max_bytes.to_string().into());
    args.push("--user-agent".into());
    args.push(format!("Swab/{current}").into());
    args.push("--output".into());
    args.push(output.into());
    args.push("--".into());
    args.push(url.into());

    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn calendar_versions_compare_by_number() {
        assert_eq!(version("v2026.12.1"), version("2026.12.1"));
        assert!(version("2026.12.1") > version("2026.11.1"));
        assert!(version("2026.10.1") > version("2026.9.4"));
        assert!(version("2027.1.1") > version("2026.12.9"));
        for bad in [
            "",
            "v",
            "2026.12",
            "2026.12.1.1",
            "2026.12.1-beta",
            "2026.x.1",
            "2026..1",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }

        assert_eq!(
            newer("2026.11.1", version("2026.12.1")),
            Some(version("2026.12.1"))
        );
        assert_eq!(newer("2026.12.1", version("2026.12.1")), None);
        assert_eq!(newer("2026.12.1", version("2026.11.1")), None);
        assert_eq!(newer("not a version", version("2026.12.1")), None);
    }

    #[test]
    fn only_a_redirect_to_one_of_swabs_tags_names_a_release() {
        let answer = |status: &str, location: &str| {
            format!("HTTP/2 {status}\r\nlocation: {location}\r\nserver: github.com\r\n\r\n")
        };
        let tag = "https://github.com/EvanPluchart/swab/releases/tag/v2026.12.1";

        assert_eq!(
            latest_from_head(&answer("302", tag)),
            Some(version("2026.12.1"))
        );
        let through_a_proxy = format!(
            "HTTP/1.1 200 Connection established\r\n\r\n{}",
            answer("302", tag)
        );
        assert_eq!(
            latest_from_head(&through_a_proxy),
            Some(version("2026.12.1"))
        );

        for location in [
            "https://github.com/EvanPluchart/swab/releases",
            "https://evil.example/EvanPluchart/swab/releases/tag/v2027.1.1",
            "http://github.com/EvanPluchart/swab/releases/tag/v2027.1.1",
            "https://github.com/EvanPluchart/kerno/releases/tag/v2027.1.1",
            "https://github.com/EvanPluchart/swab/releases/tag/v2027.1.1-beta",
            "https://github.com/EvanPluchart/swab/releases/tag/v2027.1.1?x=1",
        ] {
            assert_eq!(
                latest_from_head(&answer("302", location)),
                None,
                "{location}"
            );
        }
        assert_eq!(latest_from_head(&answer("404", tag)), None);
        assert_eq!(latest_from_head(""), None);
    }

    #[test]
    fn checksums_and_names_match_the_release_workflow() {
        let hex = "ab".repeat(32);
        let sums = format!(
            "{hex}  Swab-2026.12.1-macos-arm64.dmg\n{}  other.dmg\n",
            "cd".repeat(32)
        );
        assert_eq!(
            checksum_for(&sums, "Swab-2026.12.1-macos-arm64.dmg"),
            Some([0xab; 32])
        );
        assert_eq!(
            checksum_for(&format!("{hex} *a.dmg"), "a.dmg"),
            Some([0xab; 32])
        );
        assert_eq!(checksum_for(&sums, "missing.dmg"), None);
        assert_eq!(checksum_for("abc  a.dmg", "a.dmg"), None);

        let release = version("2026.12.1");
        assert_eq!(release.artifact(), "Swab-2026.12.1-macos-arm64.dmg");
        assert_eq!(
            release.download_url("SHA256SUMS"),
            "https://github.com/EvanPluchart/swab/releases/download/v2026.12.1/SHA256SUMS"
        );
        let workflow = include_str!("../../../.github/workflows/release.yml");
        assert!(workflow.contains(r#"image="Swab-$VERSION-macos-$(uname -m).dmg""#));
    }

    #[test]
    fn requests_are_https_only_and_name_nothing_but_swab() {
        let words = |args: Vec<OsString>| -> Vec<String> {
            args.into_iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };

        let check = words(check_args("2026.12.1"));
        assert_eq!(check[0], "--disable");
        for pair in [
            ["--proto", "=https"],
            ["--max-redirs", "0"],
            ["--user-agent", "Swab/2026.12.1"],
        ] {
            assert!(check.windows(2).any(|window| window == pair), "{pair:?}");
        }
        assert_eq!(check.last().unwrap(), LATEST_URL);

        let download = words(download_args(
            "2026.12.1",
            "https://x",
            Path::new("/t/f"),
            10,
        ));
        for pair in [
            ["--proto-redir", "=https"],
            ["--max-filesize", "10"],
            ["--output", "/t/f"],
        ] {
            assert!(download.windows(2).any(|window| window == pair), "{pair:?}");
        }
        assert!(download.contains(&"--fail".to_string()));
    }
}
