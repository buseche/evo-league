//! Checks that depend on configuration and the request rather than on the database.
use super::checks::{check, Check, Status};
use crate::config::Config;
use crate::server::restart::probe_admin;

const WEAK_PASSWORDS: [&str; 4] = ["yourpassword", "CHANGE_ME", "changeme", "password"];
const MIN_ADMIN_PASSWORD: usize = 12;

pub fn is_weak_admin_password(password: &str) -> bool {
    password.len() < MIN_ADMIN_PASSWORD || WEAK_PASSWORDS.contains(&password)
}

pub async fn sixserver_admin(config: &Config) -> Check {
    const LABEL: &str = "Admin de Sixserver";
    let Some(admin) = config.sixserver_admin.as_ref() else {
        return check(
            "sixserver_admin",
            LABEL,
            Status::Warn,
            "reinicio desde el panel no configurado",
        );
    };
    match probe_admin(admin).await {
        Ok(401 | 403) => check(
            "sixserver_admin",
            LABEL,
            Status::Warn,
            "Sixserver rechazo las credenciales",
        ),
        Ok(s) if s < 500 => check("sixserver_admin", LABEL, Status::Ok, "Sixserver responde"),
        _ => check(
            "sixserver_admin",
            LABEL,
            Status::Warn,
            "Sixserver no responde",
        ),
    }
}

pub fn sixserver_admin_password(config: &Config) -> Check {
    const LABEL: &str = "Clave del admin de Sixserver";
    let Some(admin) = config.sixserver_admin.as_ref() else {
        return check(
            "sixserver_admin_password",
            LABEL,
            Status::Ok,
            "No aplica: reinicio no configurado",
        );
    };
    if is_weak_admin_password(&admin.password) {
        check(
            "sixserver_admin_password",
            LABEL,
            Status::Warn,
            "La clave es de ejemplo o demasiado corta (minimo 12 caracteres)",
        )
    } else {
        check(
            "sixserver_admin_password",
            LABEL,
            Status::Ok,
            "Clave configurada",
        )
    }
}

/// Compares the cookie policy with how the browser reached us (X-Forwarded-Proto).
pub fn cookies(cookie_secure: bool, request_https: bool) -> Check {
    const LABEL: &str = "Cookies de sesion";
    match (cookie_secure, request_https) {
        (true, false) => check(
            "cookies",
            LABEL,
            Status::Warn,
            "COOKIE_SECURE esta activo pero se accede por http: el navegador no conservara la sesion",
        ),
        (false, true) => check(
            "cookies",
            LABEL,
            Status::Warn,
            "Se accede por https pero COOKIE_SECURE esta desactivado: la cookie de sesion no es segura",
        ),
        _ => check("cookies", LABEL, Status::Ok, "Cookies coherentes con el acceso"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_passwords() {
        for w in [
            "yourpassword",
            "CHANGE_ME",
            "changeme",
            "password",
            "short",
            "12345678901",
        ] {
            assert!(is_weak_admin_password(w), "{w}");
        }
        assert!(!is_weak_admin_password("a-long-enough-pass"));
        assert!(!is_weak_admin_password("abcdefghijkl"));
    }

    #[test]
    fn cookie_policy_matrix() {
        assert_eq!(cookies(true, true).status, Status::Ok);
        assert_eq!(cookies(false, false).status, Status::Ok);
        assert_eq!(cookies(true, false).status, Status::Warn);
        assert_eq!(cookies(false, true).status, Status::Warn);
    }
}
