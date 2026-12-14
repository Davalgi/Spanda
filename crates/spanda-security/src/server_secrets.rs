//! Startup validation for Control Center signing and hashing secrets.
//!
//! A Control Center reachable from other hosts must not fall back to the
//! well-known development pepper (the state directory path) or derive session
//! JWT signing keys from it, because anyone could then mint administrator
//! session tokens. `check_exposed_bind_config` refuses such configurations.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use std::sync::OnceLock;

/// Environment variable holding the API key hashing pepper.
pub const API_KEY_PEPPER_ENV: &str = "SPANDA_API_KEY_PEPPER";
/// Environment variable holding the session JWT signing secret.
pub const SESSION_JWT_SECRET_ENV: &str = "SPANDA_SESSION_JWT_SECRET";
/// Escape hatch that downgrades missing secrets on non-loopback binds to a warning.
pub const ALLOW_INSECURE_SECRETS_ENV: &str = "SPANDA_ALLOW_INSECURE_DEFAULT_SECRETS";
/// Minimum accepted length, in bytes, for production secrets.
pub const MIN_SECRET_LEN: usize = 32;

/// Return `true` when a bind address only accepts connections from this host.
pub fn is_loopback_bind(bind: &str) -> bool {
    let bind = bind.trim();
    let host = if let Some(rest) = bind.strip_prefix('[') {
        // IPv6 literal: `[::1]:8080`.
        rest.split(']').next().unwrap_or("")
    } else if bind.matches(':').count() > 1 {
        // Bare IPv6 without port.
        bind
    } else {
        bind.rsplit_once(':').map(|(host, _)| host).unwrap_or(bind)
    };
    let host = host.trim();
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(addr) => addr.is_loopback(),
        Err(_) => false,
    }
}

/// Outcome of secret validation when the server may start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BindConfigCheck {
    /// Non-fatal problems to print at startup. Built only from constant text and bind
    /// addresses — never from secret values.
    pub warnings: Vec<String>,
}

/// Whether a configured secret is usable. Carries no part of the secret itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretStatus {
    Ok,
    Missing,
    TooShort,
}

impl SecretStatus {
    /// Classify a secret by presence and length only.
    pub fn of(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            None | Some("") => Self::Missing,
            Some(secret) if secret.len() < MIN_SECRET_LEN => Self::TooShort,
            Some(_) => Self::Ok,
        }
    }

    fn describe(self, var: &'static str) -> Option<String> {
        match self {
            Self::Ok => None,
            Self::Missing => Some(format!("{var} is not set")),
            Self::TooShort => Some(format!("{var} is shorter than {MIN_SECRET_LEN} bytes")),
        }
    }
}

/// Validate secrets for the given binds from their statuses (pure; used by tests).
pub fn evaluate_bind_config(
    binds: &[&str],
    pepper: SecretStatus,
    jwt_secret: SecretStatus,
    allow_insecure: bool,
) -> Result<BindConfigCheck, String> {
    let problems: Vec<String> = [
        pepper.describe(API_KEY_PEPPER_ENV),
        jwt_secret.describe(SESSION_JWT_SECRET_ENV),
    ]
    .into_iter()
    .flatten()
    .collect();
    if problems.is_empty() {
        return Ok(BindConfigCheck::default());
    }
    let exposed: Vec<&str> = binds
        .iter()
        .copied()
        .filter(|bind| !is_loopback_bind(bind))
        .collect();
    if exposed.is_empty() {
        let warnings = problems
            .into_iter()
            .map(|problem| format!("{problem} (acceptable for loopback-only development)"))
            .collect();
        return Ok(BindConfigCheck { warnings });
    }
    let detail = format!(
        "{} on non-loopback bind {}",
        problems.join("; "),
        exposed.join(", ")
    );
    if allow_insecure {
        return Ok(BindConfigCheck {
            warnings: vec![format!(
                "INSECURE: {detail}; continuing because {ALLOW_INSECURE_SECRETS_ENV}=1"
            )],
        });
    }
    Err(format!(
        "refusing to start: {detail}. Set {API_KEY_PEPPER_ENV} and {SESSION_JWT_SECRET_ENV} \
         to random values of at least {MIN_SECRET_LEN} bytes (e.g. `openssl rand -hex 32`)"
    ))
}

/// Validate secrets from the process environment for the given binds.
pub fn check_exposed_bind_config(binds: &[&str]) -> Result<BindConfigCheck, String> {
    // Reduce each secret to a status immediately so no secret value reaches messages.
    let pepper = SecretStatus::of(std::env::var(API_KEY_PEPPER_ENV).ok().as_deref());
    let jwt = SecretStatus::of(std::env::var(SESSION_JWT_SECRET_ENV).ok().as_deref());
    let allow = std::env::var(ALLOW_INSECURE_SECRETS_ENV)
        .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    evaluate_bind_config(binds, pepper, jwt, allow)
}

/// Generate a URL-safe random token from `bytes` bytes of OS entropy.
pub fn random_url_token(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::rngs::OsRng.fill_bytes(&mut buffer);
    URL_SAFE_NO_PAD.encode(buffer)
}

/// Process-wide random JWT secret used when no secret is configured.
///
/// Sessions do not survive restarts in that mode, but tokens can never be
/// forged from public configuration.
pub fn ephemeral_session_secret() -> String {
    static SECRET: OnceLock<String> = OnceLock::new();
    SECRET.get_or_init(|| random_url_token(48)).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRONG: &str = "0123456789abcdef0123456789abcdef";

    fn validate_secret_values(
        binds: &[&str],
        pepper: Option<&str>,
        jwt_secret: Option<&str>,
        allow_insecure: bool,
    ) -> Result<BindConfigCheck, String> {
        evaluate_bind_config(
            binds,
            SecretStatus::of(pepper),
            SecretStatus::of(jwt_secret),
            allow_insecure,
        )
    }

    #[test]
    fn messages_never_contain_secret_values() {
        let short = "tiny-secret-value";
        let err =
            validate_secret_values(&["0.0.0.0:8080"], Some(short), Some(short), false).unwrap_err();
        assert!(!err.contains(short));
        let check =
            validate_secret_values(&["127.0.0.1:8080"], Some(short), Some(short), false).unwrap();
        assert!(check
            .warnings
            .iter()
            .all(|warning| !warning.contains(short)));
    }

    #[test]
    fn loopback_detection() {
        assert!(is_loopback_bind("127.0.0.1:8080"));
        assert!(is_loopback_bind("localhost:8080"));
        assert!(is_loopback_bind("[::1]:8080"));
        assert!(!is_loopback_bind("0.0.0.0:8080"));
        assert!(!is_loopback_bind("[::]:8080"));
        assert!(!is_loopback_bind("10.0.0.5:8080"));
        assert!(!is_loopback_bind(":8080"));
    }

    #[test]
    fn non_loopback_without_secrets_is_refused() {
        let err = validate_secret_values(&["0.0.0.0:8080"], None, None, false).unwrap_err();
        assert!(err.contains(API_KEY_PEPPER_ENV));
        assert!(err.contains(SESSION_JWT_SECRET_ENV));
    }

    #[test]
    fn short_secrets_are_refused_when_exposed() {
        assert!(
            validate_secret_values(&["0.0.0.0:8080"], Some("short"), Some(STRONG), false).is_err()
        );
    }

    #[test]
    fn grpc_bind_is_considered() {
        assert!(
            validate_secret_values(&["127.0.0.1:8080", "0.0.0.0:50051"], None, None, false)
                .is_err()
        );
    }

    #[test]
    fn loopback_without_secrets_only_warns() {
        let check = validate_secret_values(&["127.0.0.1:8080"], None, None, false).unwrap();
        assert_eq!(check.warnings.len(), 2);
    }

    #[test]
    fn strong_secrets_pass() {
        let check =
            validate_secret_values(&["0.0.0.0:8080"], Some(STRONG), Some(STRONG), false).unwrap();
        assert!(check.warnings.is_empty());
    }

    #[test]
    fn escape_hatch_downgrades_to_warning() {
        let check = validate_secret_values(&["0.0.0.0:8080"], None, None, true).unwrap();
        assert!(check.warnings[0].starts_with("INSECURE"));
    }

    #[test]
    fn random_tokens_differ() {
        assert_ne!(random_url_token(32), random_url_token(32));
        assert_eq!(ephemeral_session_secret(), ephemeral_session_secret());
    }
}
