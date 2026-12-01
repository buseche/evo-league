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
        })
    }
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
        ]))
        .unwrap();
        assert_eq!(c.bind_addr.port(), 9000);
        assert_eq!(c.static_dir, PathBuf::from("/srv/s"));
        assert_eq!(c.session_ttl_hours, 1);
        assert!(!c.auto_approve);
        assert!(!c.cookie_secure);
        assert_eq!(c.linker_interval_secs, 5);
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
}
