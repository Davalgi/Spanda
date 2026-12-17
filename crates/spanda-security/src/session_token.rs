//! Short-lived HS256 session JWTs for Control Center operator sign-in (OIDC and refresh).
//!
use crate::rbac::{RbacContext, Role};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

const DEFAULT_ISSUER: &str = "spanda-control-center";
const DEFAULT_TTL_SECS: u64 = 900;
const DEFAULT_REFRESH_WINDOW_SECS: u64 = 86_400;

/// Claims carried in a Control Center session JWT.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SessionClaims {
    pub sub: String,
    pub key_id: String,
    pub role: String,
    pub tenant_id: String,
    pub exp: usize,
    pub iat: usize,
    pub iss: String,
}

/// Issues and verifies short-lived operator session tokens.
#[derive(Debug, Clone)]
pub struct SessionTokenIssuer {
    secret: String,
    issuer: String,
    ttl_secs: u64,
    refresh_window_secs: u64,
}

impl Default for SessionTokenIssuer {
    fn default() -> Self {
        Self::from_env()
    }
}

/// Pick the JWT signing secret: explicit secret, else explicit pepper, else a random
/// per-process key. Never falls back to the public state-directory default.
fn resolve_session_secret(jwt_secret: Option<String>, pepper: Option<String>) -> String {
    jwt_secret
        .filter(|value| !value.trim().is_empty())
        .or_else(|| pepper.filter(|value| !value.trim().is_empty()))
        .unwrap_or_else(crate::server_secrets::ephemeral_session_secret)
}

impl SessionTokenIssuer {
    /// Build issuer settings from environment variables.
    pub fn from_env() -> Self {
        // Never derive the signing key from the public state-dir fallback: use an
        // explicit secret, else the explicit pepper, else a per-process random key.
        let secret = resolve_session_secret(
            std::env::var(crate::server_secrets::SESSION_JWT_SECRET_ENV).ok(),
            std::env::var(crate::server_secrets::API_KEY_PEPPER_ENV).ok(),
        );
        let issuer =
            std::env::var("SPANDA_SESSION_JWT_ISSUER").unwrap_or_else(|_| DEFAULT_ISSUER.into());
        let ttl_secs = std::env::var("SPANDA_SESSION_TTL_SECS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_TTL_SECS);
        let refresh_window_secs = std::env::var("SPANDA_SESSION_REFRESH_WINDOW_SECS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_REFRESH_WINDOW_SECS);
        Self {
            secret,
            issuer,
            ttl_secs,
            refresh_window_secs,
        }
    }

    /// Return configured session TTL in seconds.
    pub fn ttl_secs(&self) -> u64 {
        self.ttl_secs
    }

    /// Issue a signed session JWT for an operator directory user.
    pub fn issue(
        &self,
        user_id: &str,
        role: Role,
        tenant_id: &str,
        now_secs: u64,
    ) -> Result<String, String> {
        // Mint a bearer JWT for browser and SDK session auth.
        //
        // Parameters:
        // - `user_id` — operator directory id (OIDC `sub` or Spanda user id)
        // - `role` — RBAC role mapped from IdP groups or directory record
        // - `tenant_id` — tenant scope for the session
        // - `now_secs` — current unix timestamp
        //
        // Returns:
        // Compact serialized JWT string.
        //
        // Options:
        // TTL from `SPANDA_SESSION_TTL_SECS` (default 900).
        //
        // Example:
        // let token = issuer.issue("alice", Role::Operator, "default", now)?;

        let claims = SessionClaims {
            sub: user_id.to_string(),
            key_id: format!("session-{user_id}"),
            role: format!("{role:?}").to_ascii_lowercase(),
            tenant_id: tenant_id.to_string(),
            iat: now_secs as usize,
            exp: (now_secs + self.ttl_secs) as usize,
            iss: self.issuer.clone(),
        };
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.secret.as_bytes()),
        )
        .map_err(|error| error.to_string())
    }

    /// Validate a bearer JWT and map it to RBAC context.
    pub fn verify(&self, token: &str) -> Result<RbacContext, String> {
        // Decode and validate signature, issuer, and expiry.
        //
        // Parameters:
        // - `token` — compact JWT from `Authorization: Bearer`
        //
        // Returns:
        // RBAC context for the session principal.
        //
        // Options:
        // None.
        //
        // Example:
        // let ctx = issuer.verify(bearer_token)?;

        let mut validation = Validation::default();
        validation.set_issuer(&[self.issuer.as_str()]);
        let data = decode::<SessionClaims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes()),
            &validation,
        )
        .map_err(|error| error.to_string())?;
        let claims = data.claims;
        let role = Role::parse(&claims.role);
        Ok(RbacContext {
            key_id: claims.key_id,
            role,
            tenant_id: claims.tenant_id,
            auth_kind: crate::auth_handler::AuthKind::Session,
            user_id: Some(claims.sub),
        })
    }

    /// Refresh a session when it is expired but still inside the refresh window.
    pub fn refresh(&self, token: &str, now_secs: u64) -> Result<String, String> {
        // Re-issue a JWT when the prior token expired recently.
        //
        // Parameters:
        // - `token` — prior session JWT (may be expired)
        // - `now_secs` — current unix timestamp
        //
        // Returns:
        // New session JWT.
        //
        // Options:
        // Refresh window from `SPANDA_SESSION_REFRESH_WINDOW_SECS`.
        //
        // Example:
        // let next = issuer.refresh(old_token, now)?;

        let mut validation = Validation::default();
        validation.set_issuer(&[self.issuer.as_str()]);
        validation.validate_exp = false;
        let data = decode::<SessionClaims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes()),
            &validation,
        )
        .map_err(|error| error.to_string())?;
        let claims = data.claims;
        if now_secs > claims.exp as u64 + self.refresh_window_secs {
            return Err("refresh window elapsed".into());
        }
        let role = Role::parse(&claims.role);
        self.issue(&claims.sub, role, &claims.tenant_id, now_secs)
    }

    /// Return `true` when the bearer value looks like a JWT (three base64url segments).
    pub fn looks_like_jwt(token: &str) -> bool {
        let parts: Vec<&str> = token.split('.').collect();
        parts.len() == 3 && parts.iter().all(|part| !part.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_and_verify_round_trip() {
        std::env::set_var("SPANDA_SESSION_JWT_SECRET", "test-session-secret");
        let issuer = SessionTokenIssuer::from_env();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let token = issuer
            .issue("alice", Role::Operator, "default", now)
            .expect("issue");
        assert!(SessionTokenIssuer::looks_like_jwt(&token));
        let ctx = issuer.verify(&token).expect("verify");
        assert_eq!(ctx.user_id.as_deref(), Some("alice"));
        assert_eq!(ctx.role, Role::Operator);
        std::env::remove_var("SPANDA_SESSION_JWT_SECRET");
    }

    #[test]
    fn unset_secrets_never_use_public_state_dir_default() {
        let secret = resolve_session_secret(None, None);
        assert_ne!(secret, ".spanda");
        assert_ne!(secret, "/var/lib/spanda");
        assert!(secret.len() >= 32);
        assert_eq!(resolve_session_secret(Some("  ".into()), None), secret);
        assert_eq!(resolve_session_secret(None, Some("pep".into())), "pep");
        assert_eq!(
            resolve_session_secret(Some("jwt".into()), Some("pep".into())),
            "jwt"
        );
    }

    #[test]
    fn token_forged_with_state_dir_key_is_rejected() {
        let issuer = SessionTokenIssuer {
            secret: resolve_session_secret(None, None),
            issuer: DEFAULT_ISSUER.into(),
            ttl_secs: DEFAULT_TTL_SECS,
            refresh_window_secs: DEFAULT_REFRESH_WINDOW_SECS,
        };
        let forger = SessionTokenIssuer {
            secret: "/var/lib/spanda".into(),
            ..issuer.clone()
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let forged = forger
            .issue("mallory", Role::Administrator, "default", now)
            .expect("issue");
        assert!(issuer.verify(&forged).is_err());
    }

    fn fixed_issuer(secret: &str) -> SessionTokenIssuer {
        SessionTokenIssuer {
            secret: secret.into(),
            issuer: DEFAULT_ISSUER.into(),
            ttl_secs: DEFAULT_TTL_SECS,
            refresh_window_secs: DEFAULT_REFRESH_WINDOW_SECS,
        }
    }

    fn now_secs() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0)
    }

    fn claims_for(issuer: &SessionTokenIssuer, now: u64) -> SessionClaims {
        SessionClaims {
            sub: "mallory".into(),
            key_id: "session-mallory".into(),
            role: "administrator".into(),
            tenant_id: "default".into(),
            iat: now as usize,
            exp: (now + 600) as usize,
            iss: issuer.issuer.clone(),
        }
    }

    #[test]
    fn token_signed_with_other_hmac_algorithm_is_rejected() {
        let issuer = fixed_issuer("shared-secret");
        let now = now_secs();
        for alg in [
            jsonwebtoken::Algorithm::HS384,
            jsonwebtoken::Algorithm::HS512,
        ] {
            let token = encode(
                &Header::new(alg),
                &claims_for(&issuer, now),
                &EncodingKey::from_secret(b"shared-secret"),
            )
            .expect("encode");
            assert!(issuer.verify(&token).is_err(), "{alg:?} must be rejected");
            assert!(issuer.refresh(&token, now).is_err(), "{alg:?} refresh");
        }
    }

    #[test]
    fn unsigned_none_algorithm_token_is_rejected() {
        use base64::Engine as _;
        let issuer = fixed_issuer("shared-secret");
        let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let header = engine.encode(br#"{"alg":"none","typ":"JWT"}"#);
        let body =
            engine.encode(serde_json::to_vec(&claims_for(&issuer, now_secs())).expect("json"));
        for token in [format!("{header}.{body}."), format!("{header}.{body}.e30")] {
            assert!(issuer.verify(&token).is_err());
        }
    }

    #[test]
    fn token_signed_with_other_key_is_rejected_by_verify_and_refresh() {
        let issuer = fixed_issuer("real-secret");
        let forger = fixed_issuer("other-secret");
        let now = now_secs();
        let forged = forger
            .issue("mallory", Role::Administrator, "default", now)
            .expect("issue");
        assert!(issuer.verify(&forged).is_err());
        assert!(issuer.refresh(&forged, now).is_err());
    }

    #[test]
    fn expiry_and_issuer_are_enforced() {
        let issuer = fixed_issuer("real-secret");
        let now = now_secs();
        // Issued long ago: expired well past the 60s default leeway.
        let stale = issuer
            .issue("alice", Role::Operator, "default", now - 10_000)
            .expect("issue");
        assert!(issuer.verify(&stale).is_err());
        // Refresh still accepts it inside the refresh window...
        assert!(issuer.refresh(&stale, now).is_ok());
        // ...but not once the window has elapsed.
        assert!(issuer
            .refresh(&stale, now + DEFAULT_REFRESH_WINDOW_SECS)
            .is_err());

        let other_iss = SessionTokenIssuer {
            issuer: "someone-else".into(),
            ..issuer.clone()
        };
        let token = other_iss
            .issue("alice", Role::Operator, "default", now)
            .expect("issue");
        assert!(issuer.verify(&token).is_err());
    }
}
