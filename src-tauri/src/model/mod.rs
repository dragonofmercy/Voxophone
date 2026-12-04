pub mod blf;
pub mod state;

/// Who to show for a SIP party: the display name if present, else the URI's user part, else the input as is.
pub fn display_remote(uri: &str) -> String {
    let (name, addr) = match uri.split_once('<') {
        Some((name, rest)) => (name.trim().trim_matches('"').trim(), rest.split('>').next().unwrap_or(rest)),
        None => ("", uri.trim()),
    };
    if !name.is_empty() {
        return name.into();
    }
    let user = addr.strip_prefix("sip:").or_else(|| addr.strip_prefix("sips:")).and_then(|a| a.split_once('@')).map(|(user, _)| user);
    match user {
        Some(user) if !user.is_empty() => user.into(),
        _ => uri.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::display_remote;

    #[test]
    fn display_remote_prefers_name_then_user() {
        assert_eq!(display_remote(r#""Lionel" <sip:40@94.103.97.120>"#), "Lionel");
        assert_eq!(display_remote("Jean Dupont <sip:41@94.103.97.120;transport=udp>"), "Jean Dupont");
        assert_eq!(display_remote("<sip:40@94.103.97.120>"), "40");
        assert_eq!(display_remote(r#""" <sip:40@94.103.97.120>"#), "40");
        assert_eq!(display_remote("sip:**9902@198.51.100.250"), "**9902");
        assert_eq!(display_remote("0612345678"), "0612345678");
        assert_eq!(display_remote("sip:198.51.100.250"), "sip:198.51.100.250");
    }
}
