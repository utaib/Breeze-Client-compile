//! Checks on the Breeze add-on download, kept free of Tauri so they are unit
//! tested on any machine. The same rules as the launcher's
//! `bedrock_install_addon` (breeze launcher/src-tauri/src/lib.rs), plus an
//! exact size check against what the API announced.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The largest add-on the app accepts (the launcher's limit too).
pub const MAX_ADDON_BYTES: u64 = 64 * 1024 * 1024;

/// What `GET /bedrock/addon` answers.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AddonInfo {
    #[serde(default)]
    pub available: bool,
    pub version: Option<String>,
    pub file: Option<String>,
    pub sha256: Option<String>,
    pub size: Option<u64>,
}

/// An announced add-on that passed every check, ready to download.
#[derive(Debug, Clone, PartialEq)]
pub struct Expected {
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

/// A file name the API may name for the add-on: Breeze-<x.y.z>.mcaddon.
pub fn file_name_ok(name: &str) -> bool {
    name.strip_prefix("Breeze-")
        .and_then(|r| r.strip_suffix(".mcaddon"))
        .map(|v| {
            let parts: Vec<&str> = v.split('.').collect();
            parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_digit()))
        })
        .unwrap_or(false)
}

/// Turns the API's answer into what to download, or says why not.
pub fn expected(info: &AddonInfo) -> Result<Expected, String> {
    if !info.available {
        return Err("The Breeze add-on is not published yet.".into());
    }
    let (Some(file), Some(sha), Some(size)) = (info.file.clone(), info.sha256.clone(), info.size) else {
        return Err("Breeze did not say which add-on file to download.".into());
    };
    if !file_name_ok(&file) || sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Breeze named an add-on file the app does not accept.".into());
    }
    if size == 0 || size > MAX_ADDON_BYTES {
        return Err("The Breeze add-on is larger than expected.".into());
    }
    Ok(Expected { file, sha256: sha.to_ascii_lowercase(), size })
}

/// Checks the downloaded bytes against the announced size and SHA-256.
/// Returns the hash it computed.
pub fn verify(bytes: &[u8], want: &Expected) -> Result<String, String> {
    if bytes.len() as u64 != want.size {
        return Err("The Breeze add-on download is not the size Breeze announced, so it was not installed.".into());
    }
    let got = format!("{:x}", Sha256::digest(bytes));
    if got != want.sha256 {
        return Err("The Breeze add-on download did not match its checksum, so it was not installed.".into());
    }
    Ok(got)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(bytes: &[u8]) -> AddonInfo {
        AddonInfo {
            available: true,
            version: Some("1.0.1".into()),
            file: Some("Breeze-1.0.1.mcaddon".into()),
            sha256: Some(format!("{:x}", Sha256::digest(bytes))),
            size: Some(bytes.len() as u64),
        }
    }

    #[test]
    fn file_names_from_the_api_are_checked() {
        assert!(file_name_ok("Breeze-1.0.1.mcaddon"));
        assert!(file_name_ok("Breeze-10.20.300.mcaddon"));
        for bad in [
            "Breeze-1.0.mcaddon",
            "Breeze-1.0.1.mcpack",
            "../Breeze-1.0.1.mcaddon",
            "Breeze-1.0.1.mcaddon/..",
            "Breeze-UI-1.0.1.mcaddon",
            "Breeze-1.0.a.mcaddon",
            "Breeze-123456.0.1.mcaddon",
            "breeze-1.0.1.mcaddon",
            "",
        ] {
            assert!(!file_name_ok(bad), "{bad}");
        }
    }

    #[test]
    fn a_good_download_passes() {
        let bytes = b"PK\x03\x04 pretend add-on";
        let want = expected(&info(bytes)).unwrap();
        assert_eq!(verify(bytes, &want).unwrap(), want.sha256);
    }

    #[test]
    fn a_changed_or_cut_download_is_refused() {
        let bytes = b"PK\x03\x04 pretend add-on";
        let want = expected(&info(bytes)).unwrap();
        let mut changed = bytes.to_vec();
        changed[5] ^= 1;
        assert!(verify(&changed, &want).unwrap_err().contains("checksum"));
        assert!(verify(&bytes[..10], &want).unwrap_err().contains("size"));
    }

    #[test]
    fn unpublished_or_odd_answers_are_refused() {
        assert!(expected(&AddonInfo::default()).is_err());
        let mut i = info(b"x");
        i.sha256 = Some("zz".repeat(32));
        assert!(expected(&i).is_err());
        let mut i = info(b"x");
        i.size = Some(MAX_ADDON_BYTES + 1);
        assert!(expected(&i).is_err());
        let mut i = info(b"x");
        i.file = Some("evil.apk".into());
        assert!(expected(&i).is_err());
        let mut i = info(b"x");
        i.size = None;
        assert!(expected(&i).is_err());
    }

    #[test]
    fn uppercase_hashes_from_the_api_still_match() {
        let bytes = b"abc";
        let mut i = info(bytes);
        i.sha256 = i.sha256.map(|s| s.to_ascii_uppercase());
        let want = expected(&i).unwrap();
        assert!(verify(bytes, &want).is_ok());
    }
}

/// Against the real API (CI runs it with `--ignored`): what the phone does,
/// minus the hand-off. BREEZE_LIVE_API overrides the address (a stand-in).
#[cfg(test)]
mod live {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn live_addon_download_and_hash_check() {
        let base = std::env::var("BREEZE_LIVE_API").unwrap_or_else(|_| "https://api.breezeclient.net".into());
        let http = reqwest::Client::new();
        let info: AddonInfo = http.get(format!("{base}/bedrock/addon")).send().await.unwrap().json().await.unwrap();
        println!("announced: {info:?}");
        let want = expected(&info).expect("the API announces a valid add-on");
        let bytes = http.get(format!("{base}/bedrock/addon/{}", want.file)).send().await.unwrap().bytes().await.unwrap();
        let sha = verify(&bytes, &want).expect("size and SHA-256 match");
        println!("verified {} ({} bytes, sha256 {sha})", want.file, bytes.len());
        let mut changed = bytes.to_vec();
        changed[0] ^= 0xff;
        assert!(verify(&changed, &want).is_err(), "a changed download is refused");
    }
}
