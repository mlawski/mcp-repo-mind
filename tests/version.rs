use mcp_repo_mind::mcp::jsonrpc::INVALID_PARAMS;
use mcp_repo_mind::mcp::version::{
    Era, LATEST_LEGACY, UNSUPPORTED_VERSION, all_supported_versions, detect_era, negotiate_legacy,
};
use serde_json::json;

#[test]
fn legacy_negotiation_echoes_known_versions() {
    assert_eq!(negotiate_legacy(Some("2025-06-18")), "2025-06-18");
    assert_eq!(negotiate_legacy(Some("2024-11-05")), "2024-11-05");
    assert_eq!(negotiate_legacy(Some("1999-01-01")), LATEST_LEGACY);
    assert_eq!(negotiate_legacy(None), LATEST_LEGACY);
}

#[test]
fn lists_all_versions_newest_first() {
    let versions = all_supported_versions();
    assert_eq!(versions.first(), Some(&"2026-07-28"));
    assert!(versions.contains(&"2025-11-25"));
    assert_eq!(versions.len(), 5);
}

#[test]
fn detects_eras() {
    assert_eq!(detect_era(&json!({})), Ok(Era::Legacy));
    assert_eq!(
        detect_era(&json!({"_meta": {"progressToken": 1}})),
        Ok(Era::Legacy)
    );
    let modern = json!({"_meta": {
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {}
    }});
    assert_eq!(detect_era(&modern), Ok(Era::Modern));
}

#[test]
fn rejects_unsupported_modern_versions_with_details() {
    let params = json!({"_meta": {
        "io.modelcontextprotocol/protocolVersion": "2030-01-01",
        "io.modelcontextprotocol/clientCapabilities": {}
    }});
    let error = detect_era(&params).unwrap_err();
    assert_eq!(error.code, UNSUPPORTED_VERSION);
    let data = error.data.expect("error data");
    assert_eq!(data["requested"], "2030-01-01");
    assert_eq!(data["supported"][0], "2026-07-28");
}

#[test]
fn rejects_malformed_modern_meta() {
    let not_a_string = json!({"_meta": {
        "io.modelcontextprotocol/protocolVersion": 2026,
        "io.modelcontextprotocol/clientCapabilities": {}
    }});
    assert_eq!(detect_era(&not_a_string).unwrap_err().code, INVALID_PARAMS);
    let no_capabilities = json!({"_meta": {
        "io.modelcontextprotocol/protocolVersion": "2026-07-28"
    }});
    assert_eq!(
        detect_era(&no_capabilities).unwrap_err().code,
        INVALID_PARAMS
    );
}
