//! Client for Sixserver's admin API (`POST /restart`, HTTP Basic) and the gate that keeps an
//! impatient admin from restarting the game server twice in a row.
use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::redirect::Policy;

use crate::config::SixserverAdmin;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(5);
const GATE_WINDOW: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq, Eq)]
pub enum RestartError {
    /// Connection failure, TLS failure, timeout or a malformed request.
    Unreachable,
    /// Sixserver answered with a non-2xx status.
    Rejected(u16),
}

/// Always POST: Sixserver's GET /restart is only a help page and never restarts anything.
/// Proxies and redirects are off because this is a fixed internal endpoint with credentials.
pub async fn request_restart(admin: &SixserverAdmin) -> Result<(), RestartError> {
    let client = build_client(admin)?;
    let res = client
        .post(format!("{}/restart", admin.url))
        .basic_auth(&admin.user, Some(&admin.password))
        .send()
        .await
        .map_err(|e| {
            // reqwest errors can embed the URL but never the credentials (sent as a header).
            tracing::warn!(error = %e, "sixserver admin request failed");
            RestartError::Unreachable
        })?;
    let status = res.status();
    if status.is_success() {
        Ok(())
    } else {
        Err(RestartError::Rejected(status.as_u16()))
    }
}

/// Lightweight authenticated GET of the admin root, used by the setup wizard to tell whether
/// the restart client can reach Sixserver. Returns the HTTP status; nothing is changed.
pub async fn probe_admin(admin: &SixserverAdmin) -> Result<u16, RestartError> {
    let res = build_client(admin)?
        .get(format!("{}/", admin.url))
        .basic_auth(&admin.user, Some(&admin.password))
        .send()
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "sixserver admin probe failed");
            RestartError::Unreachable
        })?;
    Ok(res.status().as_u16())
}

fn build_client(admin: &SixserverAdmin) -> Result<reqwest::Client, RestartError> {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(TOTAL_TIMEOUT)
        .redirect(Policy::none())
        .no_proxy()
        .danger_accept_invalid_certs(admin.tls_insecure)
        .build()
        .map_err(|e| {
            tracing::warn!(error = %e, "could not build the sixserver admin client");
            RestartError::Unreachable
        })
}

/// Allows one restart per window. The slot is released when the call fails so a transient
/// error does not lock the admin out for 30 seconds.
pub struct RestartGate {
    last: Mutex<Option<Instant>>,
    window: Duration,
}

impl RestartGate {
    pub fn new(window: Duration) -> Self {
        Self {
            last: Mutex::new(None),
            window,
        }
    }

    pub fn standard() -> Self {
        Self::new(GATE_WINDOW)
    }

    pub fn try_acquire(&self) -> bool {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < self.window) {
            return false;
        }
        *last = Some(Instant::now());
        true
    }

    pub fn release(&self) {
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_blocks_inside_window_and_reopens_on_release() {
        let gate = RestartGate::new(Duration::from_secs(60));
        assert!(gate.try_acquire());
        assert!(!gate.try_acquire());
        gate.release();
        assert!(gate.try_acquire());
    }

    #[test]
    fn gate_reopens_after_window() {
        let gate = RestartGate::new(Duration::from_millis(1));
        assert!(gate.try_acquire());
        std::thread::sleep(Duration::from_millis(5));
        assert!(gate.try_acquire());
    }
}
