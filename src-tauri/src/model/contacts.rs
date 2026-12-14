//! Phonebook: contact numbers, who an account sees, name lookup and CSV import. Pure, no I/O.

use serde::{Deserialize, Serialize};
use std::collections::{hash_map::Entry, HashMap};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Contact {
    pub id: String,
    /// Account it was created on.
    pub key: String,
    pub name: String,
    pub company: String,
    pub internal: String,
    pub landline: String,
    pub mobile: String,
}

impl Contact {
    fn numbers(&self) -> [&str; 3] {
        [&self.internal, &self.landline, &self.mobile]
    }
}

/// Which contacts an account sees.
pub struct Scope<'a> {
    pub key: &'a str,
    /// Keys of the existing accounts.
    pub accounts: &'a [String],
    pub per_account: bool,
}

impl Scope<'_> {
    /// Everything when shared; else its own contacts and those of a deleted account.
    pub fn sees(&self, c: &Contact) -> bool {
        !self.per_account || c.key == self.key || !self.accounts.contains(&c.key)
    }
}

/// Dialable form of a typed number: digits, `*`, `#` and a leading `+`. Empty when nothing dialable.
pub fn clean_number(raw: &str) -> String {
    let t = raw.trim();
    let text = if t.starts_with('+') || t.starts_with("00") { t.replace("(0)", "") } else { t.to_string() };
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '0'..='9' | '*' | '#' => out.push(c),
            '+' if out.is_empty() => out.push(c),
            c if c.is_alphabetic() && out.chars().any(|k| k != '+') => break,
            _ => {}
        }
    }
    if out.chars().any(|c| c != '+') {
        out
    } else {
        String::new()
    }
}

/// Comparison key: the same number written in any form (national, +41, 0041) gives the same key.
pub fn match_key(number: &str) -> String {
    let kept: String = number.chars().filter(|c| c.is_ascii_digit() || matches!(c, '*' | '#')).collect();
    // shortcut: last 9 digits only, two foreign numbers could share them; add a country setting if it ever misnames someone
    if kept.chars().filter(char::is_ascii_digit).count() >= 9 {
        kept[kept.len() - 9..].to_string()
    } else {
        kept
    }
}

/// The contacts the scope sees, its own account first: the order in which names are looked up.
fn visible<'a>(contacts: &'a [Contact], scope: &'a Scope) -> impl Iterator<Item = &'a Contact> {
    let own = contacts.iter().filter(|c| c.key == scope.key);
    own.chain(contacts.iter().filter(|c| c.key != scope.key && scope.sees(c)))
}

/// Name of the contact owning `number`, the first one `visible` gives. For many numbers, use `name_index`.
pub fn contact_name(contacts: &[Contact], scope: &Scope, number: &str) -> Option<String> {
    let key = match_key(number);
    if key.is_empty() {
        return None;
    }
    visible(contacts, scope).find(|c| c.numbers().iter().any(|n| match_key(n) == key)).map(|c| c.name.clone())
}

/// `contact_name` for every known number, by `match_key`.
pub fn name_index(contacts: &[Contact], scope: &Scope) -> HashMap<String, String> {
    let mut index = HashMap::new();
    for c in visible(contacts, scope) {
        for key in c.numbers().map(match_key).into_iter().filter(|k| !k.is_empty()) {
            index.entry(key).or_insert_with(|| c.name.clone());
        }
    }
    index
}

#[derive(Clone, Copy, PartialEq)]
enum Col {
    Ignore,
    Company,
    First,
    Name,
    Mobile,
    Internal,
    Landline,
}

fn fold(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '\u{e0}' | '\u{e2}' | '\u{e4}' => 'a',
            '\u{e7}' => 'c',
            '\u{e8}' | '\u{e9}' | '\u{ea}' | '\u{eb}' => 'e',
            '\u{ee}' | '\u{ef}' => 'i',
            '\u{f4}' | '\u{f6}' => 'o',
            '\u{f9}' | '\u{fb}' | '\u{fc}' => 'u',
            c => c,
        })
        .collect()
}

fn column(header: &str) -> Col {
    let h = fold(header);
    let has = |words: &[&str]| words.iter().any(|w| h.contains(w));
    let is = |words: &[&str]| words.contains(&h.as_str());
    if h.contains("fax") {
        Col::Ignore
    } else if has(&["societe", "entreprise", "company", "organi"]) {
        Col::Company
    } else if is(&["prenom", "first name", "given name"]) {
        Col::First
    } else if is(&["nom", "name", "nom de famille", "last name", "family name", "surname", "nom complet", "full name", "display name", "nom affiche"]) {
        Col::Name
    } else if has(&["mobile", "portable", "natel"]) {
        Col::Mobile
    } else if has(&["interne", "internal", "extension"]) || is(&["poste"]) {
        Col::Internal
    } else if has(&["tel", "phone", "fixe"]) || is(&["numero", "number"]) {
        Col::Landline
    } else {
        Col::Ignore
    }
}

/// UTF-8 (BOM stripped), else Windows-1252 as Excel saves it.
fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    bytes
        .iter()
        .map(|&b| match b {
            0x8A => '\u{160}',
            0x8C => '\u{152}',
            0x8E => '\u{17d}',
            0x92 => '\'',
            0x9A => '\u{161}',
            0x9C => '\u{153}',
            0x9E => '\u{17e}',
            0x9F => '\u{178}',
            b => b as char,
        })
        .collect()
}

/// RFC 4180 records: quoted fields may hold the separator, doubled quotes and line breaks.
fn read_records(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let (mut row, mut field, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            }
            '"' if field.is_empty() => quoted = true,
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c if c == sep && !quoted => row.push(std::mem::take(&mut field)),
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// First dialable number among the cells (a cell may list several: `:::`, `;` or `,`).
fn first_number<'a>(cells: impl Iterator<Item = &'a str>) -> String {
    cells.flat_map(|c| c.replace(":::", ";").replace(',', ";").split(';').map(clean_number).collect::<Vec<_>>()).find(|n| !n.is_empty()).unwrap_or_default()
}

/// Contacts (blank id and key) of a CSV file and the number of rows skipped (no name or no number; blank lines do not count).
/// None when the header has no name column or no number column.
pub fn parse_csv(bytes: &[u8]) -> Option<(Vec<Contact>, usize)> {
    let text = decode(bytes);
    let first_line = text.lines().next().unwrap_or("");
    let count = |s: char| first_line.matches(s).count();
    let sep = [';', ',', '\t'].into_iter().max_by_key(|&s| (count(s), s == ';')).unwrap();
    let mut rows = read_records(&text, sep).into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty()));
    let cols: Vec<Col> = rows.next()?.iter().map(|h| column(h)).collect();
    let has = |wanted: &[Col]| cols.iter().any(|c| wanted.contains(c));
    if !has(&[Col::Name, Col::First, Col::Company]) || !has(&[Col::Mobile, Col::Internal, Col::Landline]) {
        return None;
    }
    let (mut contacts, mut skipped) = (Vec::new(), 0);
    for row in rows {
        let cells = |kind: Col| cols.iter().zip(&row).filter(move |(c, _)| **c == kind).map(|(_, v)| v.trim());
        let text = |kind: Col| cells(kind).find(|v| !v.is_empty()).unwrap_or("").to_string();
        let company = text(Col::Company);
        let name = [text(Col::First), text(Col::Name)].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        let c = Contact {
            name: if name.is_empty() { company.clone() } else { name },
            company,
            internal: first_number(cells(Col::Internal)),
            landline: first_number(cells(Col::Landline)),
            mobile: first_number(cells(Col::Mobile)),
            ..Default::default()
        };
        if c.name.is_empty() || c.numbers().iter().all(|n| n.is_empty()) {
            skipped += 1;
        } else {
            contacts.push(c);
        }
    }
    Some((contacts, skipped))
}

/// Adds imported rows to the contacts the scope sees; a row with the same name and company (case-insensitive) updates
/// that contact's numbers instead. Returns (added, updated).
pub fn merge(contacts: &mut Vec<Contact>, scope: &Scope, rows: Vec<Contact>) -> (usize, usize) {
    let identity = |c: &Contact| (c.name.trim().to_lowercase(), c.company.trim().to_lowercase());
    let mut index = HashMap::new();
    for (i, c) in contacts.iter().enumerate().filter(|(_, c)| scope.sees(c)) {
        index.entry(identity(c)).or_insert(i);
    }
    let (mut added, mut updated) = (0, 0);
    for row in rows {
        match index.entry(identity(&row)) {
            Entry::Occupied(at) => {
                let c = &mut contacts[*at.get()];
                let mut changed = false;
                for (field, new) in [(&mut c.internal, row.internal), (&mut c.landline, row.landline), (&mut c.mobile, row.mobile)] {
                    if !new.is_empty() && *field != new {
                        *field = new;
                        changed = true;
                    }
                }
                updated += usize::from(changed);
            }
            Entry::Vacant(slot) => {
                slot.insert(contacts.len());
                contacts.push(Contact {
                    id: uuid::Uuid::new_v4().to_string(),
                    key: scope.key.to_string(),
                    ..row
                });
                added += 1;
            }
        }
    }
    (added, updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact(key: &str, name: &str, internal: &str, landline: &str, mobile: &str) -> Contact {
        Contact {
            id: format!("id-{name}"),
            key: key.into(),
            name: name.into(),
            internal: internal.into(),
            landline: landline.into(),
            mobile: mobile.into(),
            ..Default::default()
        }
    }

    #[test]
    fn cleans_numbers() {
        for (raw, want) in [
            ("021 123 45 67", "0211234567"),
            ("+41 (0)21 123.45.67", "+41211234567"),
            ("0041 (0)21/123-45-67", "0041211234567"),
            ("(021) 123 45 67", "0211234567"),
            ("Tel: 9902", "9902"),
            ("021 123 45 67 ext 5", "0211234567"),
            ("*97", "*97"),
            ("n/a", ""),
            ("+", ""),
            ("", ""),
        ] {
            assert_eq!(clean_number(raw), want, "{raw}");
        }
    }

    #[test]
    fn same_number_in_every_form() {
        for n in ["0211234567", "+41211234567", "0041211234567", "211234567"] {
            assert_eq!(match_key(n), "211234567", "{n}");
        }
        assert_eq!(match_key("20"), "20");
        assert_ne!(match_key("20"), match_key("120"));
        assert_ne!(match_key("*97"), match_key("97"));
    }

    #[test]
    fn names() {
        let contacts = vec![
            contact("a", "Alice", "", "0211234567", ""),
            contact("b", "Bob", "", "", "+41211234567"),
            contact("gone", "Old", "30", "", ""),
            contact("b", "OnlyB", "", "", "0799999999"),
        ];
        let accounts = vec!["a".to_string(), "b".to_string()];
        let scope = |key, per_account| Scope { key, accounts: &accounts, per_account };
        assert_eq!(contact_name(&contacts, &scope("a", true), "0041211234567").as_deref(), Some("Alice"));
        assert_eq!(contact_name(&contacts, &scope("b", true), "0041211234567").as_deref(), Some("Bob"));
        assert_eq!(contact_name(&contacts, &scope("b", false), "0041211234567").as_deref(), Some("Bob"));
        assert_eq!(contact_name(&contacts, &scope("a", false), "0041211234567").as_deref(), Some("Alice"));
        assert_eq!(contact_name(&contacts, &scope("a", true), "0799999999"), None);
        assert_eq!(contact_name(&contacts, &scope("a", false), "0799999999").as_deref(), Some("OnlyB"));
        for per_account in [true, false] {
            assert_eq!(contact_name(&contacts, &scope("a", per_account), "30").as_deref(), Some("Old"));
            assert_eq!(contact_name(&contacts, &scope("b", per_account), "30").as_deref(), Some("Old"));
            assert_eq!(contact_name(&contacts, &scope("a", per_account), ""), None);
            for key in ["a", "b"] {
                let index = name_index(&contacts, &scope(key, per_account));
                for number in ["0041211234567", "0799999999", "30", "31", ""] {
                    assert_eq!(index.get(&match_key(number)).cloned(), contact_name(&contacts, &scope(key, per_account), number), "{key} {per_account} {number}");
                }
            }
        }
    }

    #[test]
    fn csv_french_semicolon() {
        let csv = "Nom;Pr\u{e9}nom;Soci\u{e9}t\u{e9};Interne;T\u{e9}l\u{e9}phone;Mobile\nDupont;Anne;\"Caf\u{e9}; Bar\";20;021 123 45 67;\n;;;;;\nVide;;;;;\n";
        let (rows, skipped) = parse_csv(csv.as_bytes()).unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(rows.len(), 1);
        let c = &rows[0];
        assert_eq!((c.id.as_str(), c.key.as_str()), ("", ""));
        assert_eq!(c.name, "Anne Dupont");
        assert_eq!(c.company, "Caf\u{e9}; Bar");
        assert_eq!(c.internal, "20");
        assert_eq!(c.landline, "0211234567");
        assert_eq!(c.mobile, "");
    }

    #[test]
    fn csv_outlook_and_google() {
        let outlook = "First Name,Last Name,Company,Business Fax,Business Phone,Mobile Phone\nAnne,Dupont,ACME,021 000 00 00,021 123 45 67,079 111 22 33\n";
        let (rows, skipped) = parse_csv(outlook.as_bytes()).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!((rows[0].name.as_str(), rows[0].company.as_str()), ("Anne Dupont", "ACME"));
        assert_eq!((rows[0].landline.as_str(), rows[0].mobile.as_str()), ("0211234567", "0791112233"));
        let google = "First Name,Last Name,Organization Name,Phone 1 - Label,Phone 1 - Value\nAnne,Dupont,ACME,Work,021 123 45 67\n";
        let (rows, _) = parse_csv(google.as_bytes()).unwrap();
        assert_eq!((rows[0].name.as_str(), rows[0].company.as_str(), rows[0].landline.as_str()), ("Anne Dupont", "ACME", "0211234567"));
    }

    #[test]
    fn csv_windows_1252() {
        let (rows, _) = parse_csv(b"Nom;Mobile\r\nLec\x9Cur H\xE9l\xE8ne;079 1\r\n").unwrap();
        assert_eq!(rows[0].name, "Lec\u{153}ur H\u{e9}l\u{e8}ne");
        assert_eq!(rows[0].mobile, "0791");
    }

    #[test]
    fn csv_utf8_bom_quotes_and_company_only() {
        let csv = "\u{feff}Name,Company,Phone\n\"Say \"\"hi\"\"\nthere\",,\"021 1, 022 2\"\n,ACME,0211\n";
        let (rows, skipped) = parse_csv(csv.as_bytes()).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(rows[0].name, "Say \"hi\"\nthere");
        assert_eq!(rows[0].landline, "0211");
        assert_eq!(rows[1].name, "ACME");
    }

    #[test]
    fn csv_without_header_is_refused() {
        assert_eq!(parse_csv(b"Dupont;021\n"), None);
        assert_eq!(parse_csv(b""), None);
    }

    #[test]
    fn merge_updates_same_name_and_company() {
        let accounts = vec!["a".to_string(), "b".to_string()];
        let mut contacts = vec![Contact {
            id: "x1".into(),
            key: "a".into(),
            name: "Anne Dupont".into(),
            company: "X".into(),
            landline: "0211234567".into(),
            ..Default::default()
        }];
        let row = || Contact {
            name: "anne dupont".into(),
            company: "x".into(),
            mobile: "0791112233".into(),
            ..Default::default()
        };
        let scope_a = Scope {
            key: "a",
            accounts: &accounts,
            per_account: true,
        };
        assert_eq!(merge(&mut contacts, &scope_a, vec![row()]), (0, 1));
        assert_eq!(contacts.len(), 1);
        let c = &contacts[0];
        assert_eq!((c.id.as_str(), c.key.as_str(), c.landline.as_str(), c.mobile.as_str()), ("x1", "a", "0211234567", "0791112233"));
        assert_eq!(merge(&mut contacts, &scope_a, vec![row()]), (0, 0));
        let scope_b = Scope {
            key: "b",
            accounts: &accounts,
            per_account: true,
        };
        assert_eq!(merge(&mut contacts, &scope_b, vec![row()]), (1, 0));
        assert_eq!(contacts.len(), 2);
        assert_eq!(contacts[1].key, "b");
        assert!(!contacts[1].id.is_empty());
    }

    #[test]
    fn merge_row_repeated_in_the_file_updates_the_added_contact() {
        let accounts = vec!["a".to_string()];
        let scope = Scope {
            key: "a",
            accounts: &accounts,
            per_account: true,
        };
        let mut contacts = vec![];
        let rows = vec![contact("", "Anne", "20", "", ""), contact("", " ANNE ", "", "", "0791112233")];
        assert_eq!(merge(&mut contacts, &scope, rows), (1, 1));
        assert_eq!(contacts.len(), 1);
        assert_eq!((contacts[0].name.as_str(), contacts[0].internal.as_str(), contacts[0].mobile.as_str()), ("Anne", "20", "0791112233"));
    }

    #[test]
    fn merge_shared_updates_the_contact_of_another_account() {
        let accounts = vec!["a".to_string(), "b".to_string()];
        let scope = Scope {
            key: "a",
            accounts: &accounts,
            per_account: false,
        };
        let mut contacts = vec![contact("b", "Bob", "21", "", "")];
        assert_eq!(merge(&mut contacts, &scope, vec![contact("", "Bob", "22", "", "")]), (0, 1));
        assert_eq!(contacts, [contact("b", "Bob", "22", "", "")]);
    }
}
