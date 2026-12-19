//! POST /admin -- admin session management (conditional registration).
//!
//! POST /admin_command -- admin command dispatch (requires --allowcommands).
//! GET/POST /gce_state -- Game Client Events state for battle.net product.
//! POST /createshortcut -- desktop shortcut creation (Windows-specific).
//!
//! - `/admin_command` is registered only when the `allowcommands` flag is set.
//! - `/admin` is registered for wire compatibility and returns an empty object.
//! - `/gce_state` is registered for wire compatibility and returns an empty
//!   object. No telemetry is dispatched.
//! - `/createshortcut` is registered for wire compatibility. No shortcut is
//!   created on any platform.
//!
//! All four handlers are compatibility stubs. They return HTTP 200 with an
//! empty JSON object; callers do not parse the response body for these
//! endpoints, and no side effects are performed.

use axum::Json;
use axum::http::StatusCode;
use axum::response::IntoResponse;

/// POST /admin -- admin session management.
///
/// Conditionally registered when an admin session flag is set.
/// Returns 200 for wire compatibility.
pub async fn post_admin() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({})))
}

/// POST /admin_command -- admin command dispatch.
///
/// Registered only when the `--allowcommands` flag is set. Compatibility
/// stub that returns 200 and performs no command execution.
pub async fn post_admin_command() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({})))
}

/// GET /gce_state -- Game Client Events state.
/// POST /gce_state -- set GCE state.
///
/// Compatibility stub; no telemetry is dispatched. Returns 200.
pub async fn get_gce_state() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({})))
}

/// POST /gce_state -- set GCE state for the battle.net product.
pub async fn post_gce_state() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({})))
}

/// POST /createshortcut -- desktop shortcut creation.
///
/// Compatibility stub; no shortcut is created on any platform. Returns 200.
pub async fn post_createshortcut() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({})))
}
