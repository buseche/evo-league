use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub static_dir: PathBuf,
    pub session_ttl_hours: u32,
    pub auto_approve: bool,
    pub cookie_secure: bool,
    pub linker_interval_secs: u64,
    pub ban_expiry_interval_secs: u64,
    pub sixserver_admin: Option<SixserverAdmin>,
}

/// Credentials for Sixserver's admin API (HTTP Basic). Present only when all three env vars
/// are set, so a half-configured deployment can never send a malformed request.
#[derive(Clone, PartialEq, Eq)]
pub struct SixserverAdmin {
    pub url: String,
    pub user: String,
    pub password: String,
    /// Accept a self-signed certificate. Sixserver's admin site ships one; this is acceptable
    /// only because the traffic stays on the private compose network. Off by default.
    pub tls_insecure: bool,
}

impl std::fmt::Debug for SixserverAdmin {
    // The password must never reach a log line through `{:?}` on Config.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SixserverAdmin")
            .field("url", &self.url)
            .field("user", &self.user)
            .field("password", &"<redacted>")
            .field("tls_insecure", &self.tls_insecure)
            .finish()
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    Missing(&'static str),
    #[error("invalid value for {var}: {value:?} ({reason})")]
    Invalid {
        var: &'static str,
        value: String,
        reason: String,
    },
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Takes a lookup closure so tests never touch the process environment.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let database_url = get("DATABASE_URL")
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::Missing("DATABASE_URL"))?;
        Ok(Self {
            database_url,
            bind_addr: parse(&get, "BIND_ADDR", "0.0.0.0:8090")?,
            static_dir: PathBuf::from(get("STATIC_DIR").unwrap_or_else(|| "./static".into())),
            session_ttl_hours: parse(&get, "SESSION_TTL_HOURS", "168")?,
            auto_approve: parse(&get, "AUTO_APPROVE", "true")?,
            cookie_secure: parse(&get, "COOKIE_SECURE", "true")?,
            linker_interval_secs: parse(&get, "LINKER_INTERVAL_SECS", "60")?,
            ban_expiry_interval_secs: parse(&get, "BAN_EXPIRY_INTERVAL_SECS", "300")?,
            sixserver_admin: sixserver_admin(&get)?,
        })
    }
}

fn non_empty(get: &impl Fn(&str) -> Option<String>, var: &str) -> Option<String> {
    get(var)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// All-or-nothing: a partial set is treated as "not configured" (restart disabled) rather
/// than a startup failure, because the VPS compose file passes empty defaults.
fn sixserver_admin(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<Option<SixserverAdmin>, ConfigError> {
    let url = non_empty(get, "SIXSERVER_ADMIN_URL");
    let user = non_empty(get, "SIXSERVER_ADMIN_USER");
    // The password is not trimmed: whitespace may be part of it.
    let password = get("SIXSERVER_ADMIN_PASSWORD").filter(|v| !v.is_empty());
    let (Some(url), Some(user), Some(password)) = (url, user, password) else {
        return Ok(None);
    };
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(ConfigError::Invalid {
            var: "SIXSERVER_ADMIN_URL",
            value: url,
            reason: "must start with http:// or https://".into(),
        });
    }
    Ok(Some(SixserverAdmin {
        url: url.trim_end_matches('/').to_string(),
        user,
        password,
        tls_insecure: parse(get, "SIXSERVER_ADMIN_TLS_INSECURE", "false")?,
    }))
}

fn parse<T>(
    get: &impl Fn(&str) -> Option<String>,
    var: &'static str,
    default: &str,
) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    let raw = get(var).unwrap_or_else(|| default.to_string());
    raw.trim()
        .parse()
        .map_err(|e: T::Err| ConfigError::Invalid {
            var,
            value: raw.clone(),
            reason: e.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn applies_defaults() {
        let c = Config::from_lookup(lookup(&[("DATABASE_URL", "mysql://x")])).unwrap();
        assert_eq!(c.bind_addr, "0.0.0.0:8090".parse().unwrap());
        assert_eq!(c.static_dir, PathBuf::from("./static"));
        assert_eq!(c.session_ttl_hours, 168);
        assert!(c.auto_approve);
        assert!(c.cookie_secure);
        assert_eq!(c.linker_interval_secs, 60);
        assert_eq!(c.ban_expiry_interval_secs, 300);
        assert_eq!(c.sixserver_admin, None);
    }

    fn admin_env<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let mut v = vec![("DATABASE_URL", "mysql://x")];
        v.extend_from_slice(extra);
        v
    }

    #[test]
    fn sixserver_admin_requires_all_three() {
        let all = [
            ("SIXSERVER_ADMIN_URL", "http://sixserver:8191/"),
            ("SIXSERVER_ADMIN_USER", "admin"),
            ("SIXSERVER_ADMIN_PASSWORD", "pw"),
        ];
        let c = Config::from_lookup(lookup(&admin_env(&all))).unwrap();
        let a = c.sixserver_admin.unwrap();
        assert_eq!(
            (a.url.as_str(), a.user.as_str()),
            ("http://sixserver:8191", "admin")
        );
        for skip in 0..3 {
            let partial: Vec<_> = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, p)| *p)
                .collect();
            let c = Config::from_lookup(lookup(&admin_env(&partial))).unwrap();
            assert_eq!(c.sixserver_admin, None, "missing index {skip}");
        }
    }

    #[test]
    fn sixserver_admin_empty_values_mean_not_configured() {
        let empty = [
            ("SIXSERVER_ADMIN_URL", ""),
            ("SIXSERVER_ADMIN_USER", ""),
            ("SIXSERVER_ADMIN_PASSWORD", ""),
        ];
        let c = Config::from_lookup(lookup(&admin_env(&empty))).unwrap();
        assert_eq!(c.sixserver_admin, None);
    }

    #[test]
    fn sixserver_admin_rejects_non_http_url_and_hides_password() {
        let env = [
            ("SIXSERVER_ADMIN_URL", "ftp://x"),
            ("SIXSERVER_ADMIN_USER", "u"),
            ("SIXSERVER_ADMIN_PASSWORD", "topsecret"),
        ];
        let err = Config::from_lookup(lookup(&admin_env(&env))).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                var: "SIXSERVER_ADMIN_URL",
                ..
            }
        ));
        let ok = [
            ("SIXSERVER_ADMIN_URL", "http://x:1"),
            ("SIXSERVER_ADMIN_USER", "u"),
            ("SIXSERVER_ADMIN_PASSWORD", "topsecret"),
        ];
        let c = Config::from_lookup(lookup(&admin_env(&ok))).unwrap();
        assert!(!format!("{c:?}").contains("topsecret"));
    }

    #[test]
    fn missing_database_url_names_the_var() {
        let err = Config::from_lookup(lookup(&[])).unwrap_err();
        assert_eq!(err, ConfigError::Missing("DATABASE_URL"));
        assert!(err.to_string().contains("DATABASE_URL"));
    }

    #[test]
    fn empty_database_url_is_missing() {
        let err = Config::from_lookup(lookup(&[("DATABASE_URL", "")])).unwrap_err();
        assert_eq!(err, ConfigError::Missing("DATABASE_URL"));
    }

    #[test]
    fn overrides_are_parsed() {
        let c = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "mysql://x"),
            ("BIND_ADDR", "127.0.0.1:9000"),
            ("STATIC_DIR", "/srv/s"),
            ("SESSION_TTL_HOURS", "1"),
            ("AUTO_APPROVE", "false"),
            ("COOKIE_SECURE", "false"),
            ("LINKER_INTERVAL_SECS", "5"),
            ("BAN_EXPIRY_INTERVAL_SECS", "0"),
        ]))
        .unwrap();
        assert_eq!(c.bind_addr.port(), 9000);
        assert_eq!(c.static_dir, PathBuf::from("/srv/s"));
        assert_eq!(c.session_ttl_hours, 1);
        assert!(!c.auto_approve);
        assert!(!c.cookie_secure);
        assert_eq!(c.linker_interval_secs, 5);
        assert_eq!(c.ban_expiry_interval_secs, 0);
    }

    #[test]
    fn invalid_number_is_rejected() {
        let err = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "mysql://x"),
            ("SESSION_TTL_HOURS", "abc"),
        ]))
        .unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                var: "SESSION_TTL_HOURS",
                ..
            }
        ));
    }

    #[test]
    fn invalid_ban_expiry_interval_is_rejected() {
        let err = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "mysql://x"),
            ("BAN_EXPIRY_INTERVAL_SECS", "-1"),
        ]))
        .unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                var: "BAN_EXPIRY_INTERVAL_SECS",
                ..
            }
        ));
    }

    #[test]
    fn tls_insecure_defaults_to_false_and_parses() {
        let base = [
            ("SIXSERVER_ADMIN_URL", "https://sixserver:8191"),
            ("SIXSERVER_ADMIN_USER", "u"),
            ("SIXSERVER_ADMIN_PASSWORD", "p"),
        ];
        let get = |extra: &[(&'static str, &'static str)]| {
            let mut v = admin_env(&base);
            v.extend_from_slice(extra);
            Config::from_lookup(lookup(&v))
        };
        assert!(!get(&[]).unwrap().sixserver_admin.unwrap().tls_insecure);
        let on = get(&[("SIXSERVER_ADMIN_TLS_INSECURE", "true")]).unwrap();
        assert!(on.sixserver_admin.unwrap().tls_insecure);
        let off = get(&[("SIXSERVER_ADMIN_TLS_INSECURE", "false")]).unwrap();
        assert!(!off.sixserver_admin.unwrap().tls_insecure);
        let err = get(&[("SIXSERVER_ADMIN_TLS_INSECURE", "maybe")]).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                var: "SIXSERVER_ADMIN_TLS_INSECURE",
                ..
            }
        ));
    }

    #[test]
    fn tls_insecure_without_credentials_is_ignored() {
        let c = Config::from_lookup(lookup(&admin_env(&[(
            "SIXSERVER_ADMIN_TLS_INSECURE",
            "true",
        )])))
        .unwrap();
        assert_eq!(c.sixserver_admin, None);
    }
}
