//! MCP protocol versions and per-request era detection.

use serde_json::{Value, json};

use super::jsonrpc::RpcError;

/// Versions negotiated through the legacy `initialize` handshake, newest first.
pub const LEGACY_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// Stateless versions declared per request in `_meta`.
pub const MODERN_VERSIONS: &[&str] = &["2026-07-28"];
/// Answered to `initialize` when the client asks for an unknown version.
pub const LATEST_LEGACY: &str = "2025-11-25";

pub const META_PROTOCOL_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
pub const META_CLIENT_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
pub const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

/// JSON-RPC error code for an unsupported per-request protocol version.
pub const UNSUPPORTED_VERSION: i64 = -32022;

/// Which protocol flow a request belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Era {
    /// Stateful: `initialize` handshake first (2024-11-05 ... 2025-11-25).
    Legacy,
    /// Stateless: version and capabilities in every request's `_meta` (2026-07-28+).
    Modern,
}

/// Every supported version, newest first.
pub fn all_supported_versions() -> Vec<&'static str> {
    MODERN_VERSIONS
        .iter()
        .chain(LEGACY_VERSIONS)
        .copied()
        .collect()
}

/// Picks the version to answer in `initialize`.
pub fn negotiate_legacy(requested: Option<&str>) -> &'static str {
    requested
        .and_then(|wanted| LEGACY_VERSIONS.iter().find(|known| **known == wanted))
        .copied()
        .unwrap_or(LATEST_LEGACY)
}

/// Error returned when a modern request names a version this server does not speak.
pub fn unsupported_version(requested: &str) -> RpcError {
    RpcError::new(
        UNSUPPORTED_VERSION,
        format!("Unsupported protocol version: {requested}"),
    )
    .with_data(json!({
        "supported": all_supported_versions(),
        "requested": requested,
    }))
}

/// Classifies a request by its `params._meta` and validates modern requests.
pub fn detect_era(params: &Value) -> Result<Era, RpcError> {
    let meta = params.get("_meta");
    let Some(raw_version) = meta.and_then(|meta| meta.get(META_PROTOCOL_VERSION)) else {
        return Ok(Era::Legacy);
    };
    let Some(version) = raw_version.as_str() else {
        return Err(RpcError::invalid_params(format!(
            "_meta.\"{META_PROTOCOL_VERSION}\" must be a string"
        )));
    };
    if !MODERN_VERSIONS.contains(&version) {
        return Err(unsupported_version(version));
    }
    let has_capabilities = meta
        .and_then(|meta| meta.get(META_CLIENT_CAPABILITIES))
        .is_some_and(Value::is_object);
    if !has_capabilities {
        return Err(RpcError::invalid_params(format!(
            "_meta.\"{META_CLIENT_CAPABILITIES}\" must be an object"
        )));
    }
    Ok(Era::Modern)
}
