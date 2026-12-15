//! User-visible texts, from the catalogs shared with the frontend (`src-ui/locales/<locale>.json`, kept in sync by `catalogs_match`): nested keys, `{name}` placeholders.
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

static FR: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../src-ui/locales/fr.json")).expect("src-ui/locales/fr.json is not valid JSON"));
static EN: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../src-ui/locales/en.json")).expect("src-ui/locales/en.json is not valid JSON"));
// Unit tests across the crate assert French texts; no test switches the locale (it is process-wide).
static FRENCH: AtomicBool = AtomicBool::new(cfg!(test));

/// Picks the catalog from the `language` setting ("system", "en" or "fr") and returns the locale used ("en" or "fr").
/// "system" follows the Windows locale: French for any fr-*, else English.
pub fn set_language(language: &str) -> &'static str {
    let french = match language {
        "fr" => true,
        "en" => false,
        _ => sys_locale::get_locale().is_some_and(|l| l.to_ascii_lowercase().starts_with("fr")),
    };
    FRENCH.store(french, Ordering::Relaxed);
    locale()
}

/// The locale in use: "en" or "fr".
pub fn locale() -> &'static str {
    if FRENCH.load(Ordering::Relaxed) {
        "fr"
    } else {
        "en"
    }
}

fn lookup<'a>(catalog: &'a Value, key: &str) -> Option<&'a str> {
    key.split('.').try_fold(catalog, |v, k| v.get(k)).and_then(Value::as_str)
}

/// The text of a dotted key (`call.holdFailed`) in the current locale; a missing key returns the key itself.
pub fn t(key: &str) -> String {
    let catalog = if FRENCH.load(Ordering::Relaxed) { &*FR } else { &*EN };
    match lookup(catalog, key) {
        Some(text) => text.to_string(),
        None => {
            missing(key);
            key.to_string()
        }
    }
}

/// `t` with each `{name}` replaced by its value (one pass: a value containing braces is kept as is). Unknown placeholders stay.
pub fn t_args(key: &str, args: &[(&str, &str)]) -> String {
    let text = t(key);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}').and_then(|close| args.iter().find(|(name, _)| *name == &after[..close]).map(|(_, value)| (close, value))) {
            Some((close, value)) => {
                out.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(debug_assertions)]
fn missing(key: &str) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap();
    if !seen.iter().any(|k| k == key) {
        eprintln!("i18n: missing key {key}");
        seen.push(key.to_string());
    }
}

#[cfg(not(debug_assertions))]
fn missing(_: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_parses_and_keys_resolve() {
        assert_eq!(t("tray.quit"), "Quitter");
        assert_eq!(t("errors.saveConfig"), "Impossible d'enregistrer la configuration");
        assert_eq!(lookup(&EN, "tray.quit"), Some("Quit"));
    }

    /// Both catalogs have exactly the same keys, and the same placeholders in each text.
    #[test]
    fn catalogs_match() {
        fn walk(fr: &Value, en: &Value, path: &str) {
            match (fr, en) {
                (Value::Object(a), Value::Object(b)) => {
                    let mut ka: Vec<_> = a.keys().collect();
                    let mut kb: Vec<_> = b.keys().collect();
                    ka.sort();
                    kb.sort();
                    assert_eq!(ka, kb, "keys differ under {path}");
                    for k in ka {
                        walk(&a[k], &b[k], &format!("{path}.{k}"));
                    }
                }
                (Value::String(a), Value::String(b)) => {
                    let names = |s: &str| {
                        let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(n, _)| n.to_string())).collect();
                        v.sort();
                        v.dedup();
                        v
                    };
                    assert_eq!(names(a), names(b), "placeholders differ at {path}");
                    assert_eq!(a.matches(" | ").count(), b.matches(" | ").count(), "plural forms differ at {path}");
                }
                _ => panic!("type differs at {path}"),
            }
        }
        walk(&FR, &EN, "");
    }

    #[test]
    fn missing_or_partial_key_returns_the_key() {
        // Through a variable: the source scan below only checks literal keys.
        for key in ["no.such.key", "tray", "tray.quit.more"] {
            assert_eq!(t(key), key);
        }
    }

    #[test]
    fn placeholders_are_substituted() {
        assert_eq!(t_args("notifications.callFrom", &[("name", "Alice")]), "Appel de Alice");
        assert_eq!(t_args("registration.error", &[("code", "500")]), "Erreur d'enregistrement (500)");
        // A value with braces is not substituted again, an unknown placeholder stays.
        assert_eq!(t_args("accounts.failed", &[("name", "{reason}"), ("other", "x")]), "Compte {reason} : {reason}");
    }

    /// Every literal key used in the Rust sources and the C shim exists in the catalog (the frontend gets the same check from vue-tsc).
    #[test]
    fn every_literal_key_exists() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec![root.join("pjsip/vox.c")];
        let mut dirs = vec![root.join("src")];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files.push(path);
                }
            }
        }
        let mut found = 0;
        for file in files {
            let src = std::fs::read_to_string(&file).unwrap();
            let c = file.extension().is_some_and(|e| e == "c");
            // Rust: calls to t or t_args with a literal key, not preceded by an identifier character. C: the key literal of a media error.
            let starts: Vec<usize> = if c {
                src.lines().filter(|l| l.contains("VOX_EV_MEDIA_ERROR,")).filter_map(|l| l.find('"').map(|i| src.find(l).unwrap() + i + 1)).collect()
            } else {
                ["t(\"", "t_args(\""]
                    .iter()
                    .flat_map(|p| src.match_indices(p).filter(|(i, _)| !src[..*i].ends_with(|ch: char| ch.is_alphanumeric() || ch == '_')).map(|(i, p)| i + p.len()))
                    .collect()
            };
            for start in starts {
                let key = &src[start..start + src[start..].find('"').unwrap()];
                assert_ne!(t(key), key, "{}: key {key} is missing from fr.json", file.display());
                found += 1;
            }
        }
        assert!(found > 20, "only {found} keys found: the scan is broken");
    }
}
