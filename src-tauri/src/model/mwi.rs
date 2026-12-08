//! RFC 3842 message-summary bodies (voicemail NOTIFY).

/// (new, old) voice messages of a message-summary body. `Voice-Message: 2/5 (1/0)` gives (2, 5) (the urgent counts in
/// parentheses are part of these totals). Without a Voice-Message line, `Messages-Waiting: yes` counts as one new message
/// and `no` as none. None for anything else: the previous counts stay.
pub fn parse_message_summary(body: &str) -> Option<(u32, u32)> {
    let field = |name: &str| {
        body.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
        })
    };
    if let Some(counts) = field("Voice-Message") {
        let (new, old) = counts.split_whitespace().next()?.split_once('/')?;
        return Some((new.parse().ok()?, old.parse().ok()?));
    }
    match field("Messages-Waiting")?.to_ascii_lowercase().as_str() {
        "yes" => Some((1, 0)),
        "no" => Some((0, 0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asterisk_body_with_crlf() {
        let body = "Messages-Waiting: yes\r\nMessage-Account: sip:*97@198.51.100.250\r\nVoice-Message: 1/0 (0/0)\r\n";
        assert_eq!(parse_message_summary(body), Some((1, 0)));
    }

    #[test]
    fn lf_body_with_urgent_counts() {
        assert_eq!(parse_message_summary("Messages-Waiting: yes\nVoice-Message: 3/12 (1/2)\n"), Some((3, 12)));
    }

    #[test]
    fn no_new_messages() {
        assert_eq!(parse_message_summary("Messages-Waiting: no\r\nVoice-Message: 0/4\r\n"), Some((0, 4)));
        assert_eq!(parse_message_summary("messages-waiting:NO"), Some((0, 0)));
    }

    #[test]
    fn waiting_flag_without_counts() {
        assert_eq!(parse_message_summary("Messages-Waiting: yes\r\n"), Some((1, 0)));
    }

    #[test]
    fn garbage_is_ignored() {
        for body in ["", "hello", "<dialog-info/>", "Voice-Message: x/1", "Voice-Message: 12", "Messages-Waiting: maybe"] {
            assert_eq!(parse_message_summary(body), None, "{body:?}");
        }
    }
}
