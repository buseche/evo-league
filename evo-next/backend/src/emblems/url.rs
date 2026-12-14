//! The only way to name a remote resource: a URL that already passed the SSRF allowlist.
use reqwest::Url;

pub const PAGE_HOST: &str = "football-logos.cc";
pub const ASSET_HOST: &str = "assets.football-logos.cc";
const MAX_URL_CHARS: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowedUrl(Url);

#[derive(Debug, PartialEq, Eq)]
pub struct UrlRejected;

impl AllowedUrl {
    /// https only, exact host match (no subdomain or suffix tricks), no credentials, default
    /// port, and the fragment dropped so equal pages compare equal.
    pub fn parse(raw: &str) -> Result<Self, UrlRejected> {
        if raw.chars().count() > MAX_URL_CHARS {
            return Err(UrlRejected);
        }
        let mut url = Url::parse(raw.trim()).map_err(|_| UrlRejected)?;
        let host_ok = matches!(url.host_str(), Some(PAGE_HOST) | Some(ASSET_HOST));
        let plain = url.username().is_empty() && url.password().is_none();
        if url.scheme() != "https" || !host_ok || !plain || url.port().is_some() {
            return Err(UrlRejected);
        }
        url.set_fragment(None);
        Ok(Self(url))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub fn is_asset(&self) -> bool {
        self.0.host_str() == Some(ASSET_HOST)
    }

    /// Resolves a redirect `Location` against this URL and re-applies the allowlist.
    pub fn join(&self, location: &str) -> Result<Self, UrlRejected> {
        let next = self.0.join(location).map_err(|_| UrlRejected)?;
        Self::parse(next.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_two_hosts_over_https() {
        assert!(AllowedUrl::parse("https://football-logos.cc/spain/real-madrid/").is_ok());
        let a = AllowedUrl::parse("https://assets.football-logos.cc/logos/a/b.png#x").unwrap();
        assert!(a.is_asset());
        assert!(!a.as_str().contains('#'));
        assert!(AllowedUrl::parse("https://FOOTBALL-LOGOS.CC/x").is_ok());
    }

    #[test]
    fn rejects_everything_else() {
        for bad in [
            "http://football-logos.cc/x",
            "https://evil.com/x",
            "https://football-logos.cc.evil.com/x",
            "https://evilfootball-logos.cc/x",
            "https://www.football-logos.cc/x",
            "https://football-logos.cc@evil.com/x",
            "https://user:pw@football-logos.cc/x",
            "https://football-logos.cc:8443/x",
            "https://127.0.0.1/x",
            "https://[::1]/x",
            "ftp://football-logos.cc/x",
            "file:///etc/passwd",
            "//football-logos.cc/x",
            "football-logos.cc/x",
            "",
        ] {
            assert_eq!(AllowedUrl::parse(bad), Err(UrlRejected), "{bad}");
        }
        let long = format!("https://football-logos.cc/{}", "a".repeat(400));
        assert!(AllowedUrl::parse(&long).is_err());
    }

    #[test]
    fn join_resolves_relative_and_rechecks_the_allowlist() {
        let base = AllowedUrl::parse("https://football-logos.cc/a/b/").unwrap();
        let ok = base.join("/c/d/").unwrap();
        assert_eq!(ok.as_str(), "https://football-logos.cc/c/d/");
        assert!(base.join("https://evil.com/x").is_err());
        assert!(base.join("http://football-logos.cc/x").is_err());
    }
}
