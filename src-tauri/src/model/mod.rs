pub mod blf;
pub mod contacts;
pub mod mwi;
pub mod state;

/// Splits `"Name" <sip:user@host>` into the display name (may be empty) and the address.
fn split_party(uri: &str) -> (&str, &str) {
    match uri.split_once('<') {
        Some((name, rest)) => (name.trim().trim_matches('"').trim(), rest.split('>').next().unwrap_or(rest)),
        None => ("", uri.trim()),
    }
}

/// Dialable number of a SIP party: the URI's user part, or the input when it is not a URI (a dialed number). Never the host: empty if there is no user part.
pub fn dial_number(uri: &str) -> String {
    let addr = split_party(uri).1;
    match addr.strip_prefix("sip:").or_else(|| addr.strip_prefix("sips:")) {
        Some(rest) => rest.split_once('@').map_or("", |(user, _)| user).into(),
        None => addr.into(),
    }
}

/// Who to show for a SIP party: the display name if present, else the dialable number (empty if neither: the UI substitutes).
pub fn display_remote(uri: &str) -> String {
    match split_party(uri).0 {
        "" => dial_number(uri),
        name => name.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{dial_number, display_remote};

    #[test]
    fn display_remote_prefers_name_then_user() {
        assert_eq!(display_remote(r#""Lionel" <sip:40@94.103.97.120>"#), "Lionel");
        assert_eq!(display_remote("Jean Dupont <sip:41@94.103.97.120;transport=udp>"), "Jean Dupont");
        assert_eq!(display_remote("<sip:40@94.103.97.120>"), "40");
        assert_eq!(display_remote(r#""" <sip:40@94.103.97.120>"#), "40");
        assert_eq!(display_remote("sip:**9902@198.51.100.250"), "**9902");
        assert_eq!(display_remote("0612345678"), "0612345678");
        assert_eq!(display_remote("sip:198.51.100.250"), "");
    }

    #[test]
    fn dial_number_is_the_user_part() {
        assert_eq!(dial_number(r#""Lionel" <sip:40@94.103.97.120>"#), "40");
        assert_eq!(dial_number("sip:**9902@198.51.100.250"), "**9902");
        assert_eq!(dial_number("0612345678"), "0612345678");
        assert_eq!(dial_number("<sip:198.51.100.250>"), "");
    }
}
