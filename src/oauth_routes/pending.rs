//! A pending browser may resume only its original, still-live authorization request.
//! Admin approval admits the identity; ordinary consent still decides the grant.

use std::collections::BTreeMap;

use axum::extract::{DefaultBodyLimit, Form};
use axum::response::Html;

use super::{
    HttpState, LoginRecord, Mutex, Response, Router, State, StatusCode, header, login_refused,
    principal_of, server_error, show_consent,
};
use axum::Json;
use axum::response::IntoResponse;
use axum::routing::post;
use serde::Deserialize;
use serde_json::json;

struct Session {
    login: LoginRecord,
    iss: String,
    sub: String,
    display: String,
}

#[derive(Default)]
pub(super) struct Sessions(Mutex<BTreeMap<String, Session>>);

// Allow several tabs per waitlisted identity while bounding memory even when a
// client repeatedly signs in. Losing a ticket never removes the admin request.
const MAX_SESSIONS: usize = 256;

impl Sessions {
    #[cfg(feature = "ui")]
    pub(super) fn cancel_after<T, E>(
        &self,
        iss: &str,
        sub: &str,
        remove: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let mut sessions = self.0.lock();
        let result = remove()?;
        sessions.retain(|_, session| session.iss != iss || session.sub != sub);
        Ok(result)
    }

    pub(super) fn sweep(&self, now: i64) {
        self.0
            .lock()
            .retain(|_, session| session.login.expires_us > now);
    }
}

pub(super) fn after_authentication(
    oauth: &super::OauthState,
    login: LoginRecord,
    claims: mcpmem_oauth::upstream::IdentityClaims,
) -> Result<Response, String> {
    // All operations taking both locks use pending -> principals. An admin
    // dismissal cannot land between writing the waitlist and parking the tab.
    let mut sessions = oauth.pending.0.lock();
    let display = claims.email.as_deref().unwrap_or(&claims.sub);
    let principal = oauth.with_principals(|store| {
        let principal = principal_of(oauth, store, &claims.iss, &claims.sub)?;
        if principal.is_none() {
            if !oauth.config.approval_waitlist {
                return Err(format!(
                    "no principal is registered for {} {}",
                    claims.iss, claims.sub
                ));
            }
            let ttl_us = oauth
                .config
                .approval_waitlist_ttl_seconds
                .saturating_mul(1_000_000);
            store
                .record_waitlist(
                    &claims.iss,
                    &claims.sub,
                    display,
                    i64::try_from(ttl_us).unwrap_or(i64::MAX),
                )
                .map_err(|e| format!("the principals store refused a write: {e}"))?;
        }
        Ok(principal)
    })?;
    if let Some(principal) = principal {
        return show_consent(oauth, login, &principal);
    }
    let now = (oauth.now_us)();
    if login.expires_us <= now {
        return Ok(expired_page());
    }
    sessions.retain(|_, session| session.login.expires_us > now);
    if sessions.len() >= MAX_SESSIONS {
        let oldest = sessions
            .iter()
            .min_by_key(|(_, s)| s.login.expires_us)
            .map(|(key, _)| key.clone());
        if let Some(oldest) = oldest {
            sessions.remove(&oldest);
        }
    }
    let ticket = mcpmem_oauth::new_token();
    let page = waiting_page(display, &ticket);
    sessions.insert(
        mcpmem_oauth::digest(&ticket),
        Session {
            login,
            display: display.to_owned(),
            iss: claims.iss,
            sub: claims.sub,
        },
    );
    Ok(page)
}

pub(super) fn routes() -> Router<HttpState> {
    Router::new()
        .route("/oauth/pending/status", post(status))
        .route("/oauth/continue", post(resume))
        .layer(DefaultBodyLimit::max(1024))
}

#[derive(Deserialize)]
struct Continuation {
    ticket: String,
}

async fn status(
    State(state): State<HttpState>,
    super::Peer(peer): super::Peer,
    Form(form): Form<Continuation>,
) -> Response {
    pending_request(&state, &peer, &form.ticket, Action::Status)
}

async fn resume(
    State(state): State<HttpState>,
    super::Peer(peer): super::Peer,
    Form(form): Form<Continuation>,
) -> Response {
    pending_request(&state, &peer, &form.ticket, Action::Continue)
}

#[derive(Clone, Copy)]
enum Action {
    Status,
    Continue,
}

impl Action {
    fn expired(self) -> Response {
        match self {
            Self::Status => status_response("expired"),
            Self::Continue => expired_page(),
        }
    }
}

enum Decision {
    Approved(crate::principals::PrincipalEntry),
    Waiting,
    Dismissed,
}

fn pending_request(state: &HttpState, peer: &str, ticket: &str, action: Action) -> Response {
    let Some(oauth) = state.oauth.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !oauth.limits.pending.check(peer, (oauth.now_us)()) {
        tracing::warn!(%peer, "pending sign-in rate limit reached");
        return private_response(super::too_many_requests(&oauth.limits.pending));
    }
    let key = mcpmem_oauth::digest(ticket);
    let mut sessions = oauth.pending.0.lock();
    let std::collections::btree_map::Entry::Occupied(entry) = sessions.entry(key) else {
        return action.expired();
    };
    let session = entry.get();
    if session.login.expires_us <= (oauth.now_us)() {
        entry.remove();
        return action.expired();
    }
    // Promotion removes the waiting row and creates the principal in one admin
    // transaction. Observe both under one store lock, so the transition cannot
    // look like a dismissal between two separate reads.
    let decision = oauth.with_principals(|store| {
        if let Some(principal) = principal_of(oauth, store, &session.iss, &session.sub)? {
            return Ok(Decision::Approved(principal));
        }
        let waiting = store
            .waitlist_get(&session.iss, &session.sub)
            .map_err(|e| e.to_string())?;
        Ok::<_, String>(if waiting.is_some() {
            Decision::Waiting
        } else {
            Decision::Dismissed
        })
    });
    let principal = match decision {
        Ok(Decision::Approved(principal)) => principal,
        Ok(Decision::Waiting) => {
            return match action {
                Action::Status => status_response("pending"),
                Action::Continue => waiting_page(&session.display, ticket),
            };
        }
        Ok(Decision::Dismissed) => {
            entry.remove();
            return action.expired();
        }
        Err(e) => {
            tracing::error!(error = %e, "pending sign-in lookup failed");
            return private_response(server_error());
        }
    };
    match action {
        Action::Status => status_response("ready"),
        Action::Continue => {
            // Remove under the same lock as the check. Only one submission can
            // turn this ticket into a consent form, including concurrent POSTs.
            let login = entry.remove().login;
            // Keep the lock through persistence: an admin deletion that follows
            // must observe and invalidate this consent login as well.
            match show_consent(oauth, login, &principal) {
                Ok(page) => private_response(page),
                Err(e) => {
                    tracing::warn!(reason = %e, "an approved login could not continue");
                    private_response(login_refused())
                }
            }
        }
    }
}

fn status_response(status: &str) -> Response {
    private_response(Json(json!({"status": status})))
}

fn waiting_page(name: &str, ticket: &str) -> Response {
    private_response(Html(mcpmem_oauth::consent::pending_page(name, ticket)))
}

fn expired_page() -> Response {
    private_response((
        StatusCode::GONE,
        Html(mcpmem_oauth::consent::expired_pending_page()),
    ))
}

fn private_response(response: impl IntoResponse) -> Response {
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        response,
    )
        .into_response()
}
