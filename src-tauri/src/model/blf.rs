use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum BlfState {
    Unknown,
    Idle,
    Ringing,
    Busy,
    Unavailable,
}

/// Maps an RFC 4235 dialog-info body to a BLF state. Empty body = device unavailable; malformed XML = unknown.
pub fn parse_dialog_info(body: &str) -> BlfState {
    // An XML declaration must come first: leading whitespace would make the document malformed.
    let body = body.trim();
    if body.is_empty() {
        return BlfState::Unavailable;
    }
    let Ok(doc) = roxmltree::Document::parse(body) else {
        return BlfState::Unknown;
    };
    let mut result = BlfState::Idle;
    // Local names only: the namespace prefix varies between PBX versions.
    for dialog in doc.descendants().filter(|n| n.has_tag_name("dialog")) {
        let state = dialog.children().find(|n| n.has_tag_name("state")).and_then(|n| n.text()).map(str::trim).unwrap_or("");
        match state {
            "confirmed" => return BlfState::Busy,
            // Asterisk 13 also sends terminated for an unregistered extension: it shows as idle (tests/integration.rs).
            "terminated" | "" => {}
            // early / trying / proceeding: ringing for the callee side (direction may be missing), busy for an outgoing call
            _ if dialog.attribute("direction") == Some("initiator") => result = BlfState::Busy,
            _ => {
                if result != BlfState::Busy {
                    result = BlfState::Ringing;
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(dialogs: &str) -> String {
        format!(r#"<?xml version="1.0"?><dialog-info xmlns="urn:ietf:params:xml:ns:dialog-info" version="1" state="full" entity="sip:101@pbx">{dialogs}</dialog-info>"#)
    }

    fn dialog(direction: &str, state: &str) -> String {
        format!(r#"<dialog id="a" {direction}><state>{state}</state></dialog>"#)
    }

    #[test]
    fn no_dialog_is_idle() {
        assert_eq!(parse_dialog_info(&body("")), BlfState::Idle);
    }

    #[test]
    fn terminated_only_is_idle() {
        assert_eq!(parse_dialog_info(&body(&dialog(r#"direction="recipient""#, "terminated"))), BlfState::Idle);
    }

    #[test]
    fn early_recipient_is_ringing() {
        assert_eq!(parse_dialog_info(&body(&dialog(r#"direction="recipient""#, "early"))), BlfState::Ringing);
    }

    #[test]
    fn early_without_direction_is_ringing() {
        assert_eq!(parse_dialog_info(&body(&dialog("", "early"))), BlfState::Ringing);
    }

    #[test]
    fn early_initiator_is_busy() {
        assert_eq!(parse_dialog_info(&body(&dialog(r#"direction="initiator""#, "early"))), BlfState::Busy);
    }

    #[test]
    fn confirmed_is_busy() {
        assert_eq!(parse_dialog_info(&body(&dialog(r#"direction="recipient""#, "confirmed"))), BlfState::Busy);
    }

    #[test]
    fn confirmed_wins_over_early() {
        let d = format!("{}{}", dialog(r#"direction="recipient""#, "early"), dialog(r#"direction="initiator""#, "confirmed"));
        assert_eq!(parse_dialog_info(&body(&d)), BlfState::Busy);
    }

    #[test]
    fn malformed_xml_is_unknown() {
        assert_eq!(parse_dialog_info("<dialog-info><dialog>"), BlfState::Unknown);
    }

    #[test]
    fn empty_body_is_unavailable() {
        assert_eq!(parse_dialog_info(""), BlfState::Unavailable);
        assert_eq!(parse_dialog_info("  \r\n"), BlfState::Unavailable);
    }

    #[test]
    fn leading_whitespace_is_ignored() {
        assert_eq!(parse_dialog_info(&format!("\r\n  {}", body(&dialog(r#"direction="recipient""#, "early")))), BlfState::Ringing);
    }

    #[test]
    fn prefixed_namespace_is_parsed() {
        let doc = r#"<?xml version="1.0"?><d:dialog-info xmlns:d="urn:ietf:params:xml:ns:dialog-info" version="1" state="full" entity="sip:101@pbx"><d:dialog id="a" direction="recipient"><d:state>early</d:state></d:dialog></d:dialog-info>"#;
        assert_eq!(parse_dialog_info(doc), BlfState::Ringing);
    }
}
