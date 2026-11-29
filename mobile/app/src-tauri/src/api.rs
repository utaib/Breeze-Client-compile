//! Where the app may send requests and the account token.

use url::Url;

/// The Breeze API. A build may name a test API with BREEZE_API_BASE at
/// compile time (CI's local stand-in); a player's build is made without it
/// and can never be pointed anywhere else.
pub fn api_base() -> String {
    option_env!("BREEZE_API_BASE")
        .and_then(|raw| trusted_api_base(raw, true))
        .unwrap_or_else(|| "https://api.breezeclient.net".to_string())
}

/// The API base URL, with no trailing slash, if it is Breeze's own server
/// (or, for a test build, the emulator's host or loopback).
pub fn trusted_api_base(raw: &str, allow_test_hosts: bool) -> Option<String> {
    let parsed = Url::parse(raw.trim()).ok()?;
    if !parsed.username().is_empty() || parsed.password().is_some() || parsed.query().is_some() || parsed.fragment().is_some() {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    let breeze = parsed.scheme() == "https" && host == "api.breezeclient.net";
    let test = allow_test_hosts
        && matches!(parsed.scheme(), "http" | "https")
        && matches!(host.as_str(), "localhost" | "127.0.0.1" | "10.0.2.2");
    if !breeze && !test {
        return None;
    }
    Some(parsed.as_str().trim_end_matches('/').to_string())
}

/// Only Microsoft's own sign-in pages may be opened from the sign-in screen.
pub fn sign_in_page_ok(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else { return false };
    parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && matches!(
            parsed.host_str().map(|h| h.to_ascii_lowercase()).as_deref(),
            Some("microsoft.com" | "www.microsoft.com" | "login.live.com" | "login.microsoftonline.com" | "aka.ms")
        )
}

/// The pack sites the Packs screen links to (opened in the phone's browser).
/// Modrinth is not one: it hosts Minecraft: Java Edition content only (its
/// project types and loaders, checked 2026-11-29). CurseForge's Bedrock
/// section waits on the owner's CurseForge API key.
pub const PACK_SITES: &[&str] = &["https://mcpedl.com/"];

pub fn pack_site_ok(raw: &str) -> bool {
    PACK_SITES.contains(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_breeze_gets_requests() {
        assert_eq!(trusted_api_base("https://api.breezeclient.net/", false).as_deref(), Some("https://api.breezeclient.net"));
        assert!(trusted_api_base("http://api.breezeclient.net", false).is_none());
        assert!(trusted_api_base("https://api.breezeclient.net.evil.com", false).is_none());
        assert!(trusted_api_base("https://user@api.breezeclient.net", false).is_none());
        assert!(trusted_api_base("http://10.0.2.2:3000", false).is_none());
        assert_eq!(trusted_api_base("http://10.0.2.2:3000", true).as_deref(), Some("http://10.0.2.2:3000"));
    }

    #[test]
    fn only_microsoft_sign_in_pages_open() {
        assert!(sign_in_page_ok("https://www.microsoft.com/link"));
        assert!(sign_in_page_ok("https://login.live.com/oauth20_remoteconnect.srf"));
        assert!(!sign_in_page_ok("http://www.microsoft.com/link"));
        assert!(!sign_in_page_ok("https://microsoft.com.evil.net/link"));
        assert!(!sign_in_page_ok("intent://x"));
        assert!(!sign_in_page_ok("javascript:alert(1)"));
    }

    #[test]
    fn only_listed_pack_sites_open() {
        assert!(pack_site_ok("https://mcpedl.com/"));
        assert!(!pack_site_ok("https://mcpedl.com.evil.net/"));
        assert!(!pack_site_ok("intent://x"));
    }

    #[test]
    fn a_normal_build_talks_to_the_live_api() {
        if option_env!("BREEZE_API_BASE").is_none() {
            assert_eq!(api_base(), "https://api.breezeclient.net");
        }
    }
}
