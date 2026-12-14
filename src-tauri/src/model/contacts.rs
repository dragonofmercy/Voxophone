//! Phonebook: contact numbers, who an account sees, name lookup and CSV import. Pure, no I/O.

use serde::{Deserialize, Serialize};
use std::collections::{hash_map::Entry, HashMap};

/// One of the two parts of a name: which one it starts with, or is sorted by.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum NamePart {
    First,
    Last,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Contact {
    pub id: String,
    /// Account it was created on.
    pub key: String,
    pub first_name: String,
    /// Also holds a name that is not known in two parts (a service, a full name). Files written before the split have it as `name`.
    #[serde(alias = "name")]
    pub last_name: String,
    pub company: String,
    pub home: String,
    /// Extensions included. Files written before had it as `landline`.
    #[serde(alias = "landline")]
    pub work: String,
    pub mobile: String,
    /// Id of the directory it comes from; blank for a local contact.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub directory: String,
}

impl Contact {
    pub fn numbers(&self) -> [&str; 3] {
        [&self.home, &self.work, &self.mobile]
    }

    /// The whole name as shown, starting with `part`.
    pub fn name(&self, part: NamePart) -> String {
        let (a, b) = match part {
            NamePart::First => (&self.first_name, &self.last_name),
            NamePart::Last => (&self.last_name, &self.first_name),
        };
        format!("{a} {b}").trim().to_string()
    }
}

/// Which contacts an account sees.
pub struct Scope<'a> {
    pub key: &'a str,
    /// Keys of the existing accounts.
    pub accounts: &'a [String],
    pub per_account: bool,
    /// Ids of the directories ticked on the account `key`.
    pub directories: &'a [String],
}

impl Scope<'_> {
    /// Everything when shared; else its own contacts, those of a deleted account and the ticked directories.
    pub fn sees(&self, c: &Contact) -> bool {
        if !c.directory.is_empty() {
            return !self.per_account || self.directories.contains(&c.directory);
        }
        !self.per_account || c.key == self.key || !self.accounts.contains(&c.key)
    }
}

/// First and last name of an imported contact: those of the source when it has both, else its full name, whole, as the last name
/// (nothing is guessed); `instead` when it has no name at all.
pub fn split_name(first: &str, last: &str, full: &str, instead: &str) -> (String, String) {
    if !full.is_empty() && (first.is_empty() || last.is_empty()) {
        (String::new(), full.into())
    } else if first.is_empty() && last.is_empty() {
        (String::new(), instead.into())
    } else {
        (first.into(), last.into())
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

/// The contacts the scope sees in the order names are looked up: its own, the other local ones, the directories'.
fn visible<'a>(contacts: &'a [Contact], scope: &'a Scope) -> impl Iterator<Item = &'a Contact> {
    let own = contacts.iter().filter(|c| c.directory.is_empty() && c.key == scope.key);
    let others = contacts.iter().filter(|c| c.directory.is_empty() && c.key != scope.key && scope.sees(c));
    own.chain(others).chain(contacts.iter().filter(|c| !c.directory.is_empty() && scope.sees(c)))
}

/// Name, starting with `part`, of the contact owning `number`, the first one `visible` gives. For many numbers, use `name_index`.
pub fn contact_name(contacts: &[Contact], scope: &Scope, part: NamePart, number: &str) -> Option<String> {
    let key = match_key(number);
    if key.is_empty() {
        return None;
    }
    visible(contacts, scope).find(|c| c.numbers().iter().any(|n| match_key(n) == key)).map(|c| c.name(part))
}

/// `contact_name` for every known number, by `match_key`.
pub fn name_index(contacts: &[Contact], scope: &Scope, part: NamePart) -> HashMap<String, String> {
    let mut index = HashMap::new();
    for c in visible(contacts, scope) {
        for key in c.numbers().map(match_key).into_iter().filter(|k| !k.is_empty()) {
            index.entry(key).or_insert_with(|| c.name(part));
        }
    }
    index
}

#[derive(Clone, Copy, PartialEq)]
enum Col {
    Ignore,
    Company,
    First,
    Last,
    FullName,
    Mobile,
    Home,
    Work,
    /// Switchboard of the company: a work number only when the row has no other one.
    CompanyPhone,
    /// A number whose kind is written in this other column, row by row (Google).
    Labeled(usize),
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

/// Words of a folded header or label for a number at home.
const HOME: [&str; 5] = ["home", "domicile", "maison", "prive", "personnel"];

/// Kind of the column, from its folded header alone.
fn column(h: &str) -> Col {
    let has = |words: &[&str]| words.iter().any(|w| h.contains(w));
    let is = |words: &[&str]| words.contains(&h);
    let company = has(&["societe", "entreprise", "company", "organi"]);
    if has(&["fax", "telecop", "telex", "teleav", "pager", "assistant", "internet"]) || h.ends_with(" - label") || h.ends_with(" - type") {
        Col::Ignore
    } else if is(&["prenom", "first name", "given name"]) {
        Col::First
    } else if is(&["nom de famille", "last name", "family name", "surname"]) {
        Col::Last
    } else if is(&["nom", "name", "nom complet", "full name", "display name", "nom affiche"]) {
        Col::FullName
    } else if has(&["mobile", "portable", "natel"]) {
        Col::Mobile
    } else if has(&["interne", "internal", "extension"]) || is(&["poste"]) {
        Col::Work
    } else if has(&["tel", "phone", "fixe"]) || is(&["numero", "number", "home", "domicile", "prive", "work", "travail", "professionnel"]) {
        if company {
            Col::CompanyPhone
        } else if has(&HOME) {
            Col::Home
        } else {
            Col::Work
        }
    } else if company && !has(&["title", "titre", "department", "departement", "type", "id", "yomi", "symbol", "location", "job"]) {
        Col::Company
    } else {
        Col::Ignore
    }
}

/// Kind of each column of the header line.
fn columns(header: &[String]) -> Vec<Col> {
    let names: Vec<String> = header.iter().map(|h| fold(h)).collect();
    let mut cols: Vec<Col> = names.iter().map(|h| column(h)).collect();
    // "Nom" next to "Prenom" is the last name, unless another column is ("Name,Given Name,Family Name").
    let last = cols.contains(&Col::First) && !cols.contains(&Col::Last);
    for (col, h) in cols.iter_mut().zip(&names) {
        if last && matches!(h.as_str(), "nom" | "name") {
            *col = Col::Last;
        }
        // Google: "Phone 1 - Label" (or "Type") names the kind of "Phone 1 - Value".
        if let Some(phone) = h.strip_suffix(" - value").filter(|p| p.starts_with("phone ")) {
            let label = names.iter().position(|n| n.strip_prefix(phone).is_some_and(|end| matches!(end, " - label" | " - type")));
            *col = label.map_or(Col::Work, Col::Labeled);
        }
    }
    cols
}

/// Kind of a number from its Google label.
fn labeled(label: &str) -> Col {
    let l = fold(label);
    let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
    if has(&["fax", "telecop"]) {
        Col::Ignore
    } else if has(&["mobile", "portable"]) {
        Col::Mobile
    } else if has(&HOME) {
        Col::Home
    } else {
        Col::Work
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
            0x80 => '\u{20AC}',
            0x85 => '\u{2026}',
            0x8A => '\u{160}',
            0x8C => '\u{152}',
            0x8E => '\u{17d}',
            0x91 => '\u{2018}',
            0x92 => '\u{2019}',
            0x93 => '\u{201C}',
            0x94 => '\u{201D}',
            0x96 => '\u{2013}',
            0x97 => '\u{2014}',
            0x9A => '\u{161}',
            0x9C => '\u{153}',
            0x9E => '\u{17e}',
            0x9F => '\u{178}',
            b => b as char,
        })
        .collect()
}

/// Typographic quotes, dashes and ellipsis in ASCII. On a cell only: in the whole text they would pass for CSV quotes.
fn ascii_punctuation(cell: &str) -> String {
    cell.replace(['\u{2018}', '\u{2019}'], "'").replace(['\u{201C}', '\u{201D}'], "\"").replace(['\u{2013}', '\u{2014}'], "-").replace('\u{2026}', "...")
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

/// A number Excel turned into 4,17911E+10: its digits are lost.
fn is_scientific(s: &str) -> bool {
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    s.match_indices(['e', 'E']).any(|(i, _)| {
        let exponent = &s[i + 1..];
        digit(s[..i].chars().next_back()) && digit(exponent.strip_prefix(['+', '-']).unwrap_or(exponent).chars().next())
    })
}

/// Splits at ` / `, but not after an area code alone: `021 / 123 45 67` is one number.
fn split_slashes(s: &str) -> Vec<String> {
    let area_code = |p: &str| {
        let n = clean_number(p);
        (2..=4).contains(&n.len()) && n.starts_with('0') && n.chars().all(|c| c.is_ascii_digit())
    };
    let mut parts: Vec<String> = Vec::new();
    for part in s.split(" / ") {
        match parts.last_mut() {
            Some(last) if area_code(last) => *last += part,
            _ => parts.push(part.to_string()),
        }
    }
    parts
}

/// First dialable number among the cells. A cell may list several: `:::`, `;`, `,`, ` / ` or a line break.
pub(crate) fn first_number<'a>(cells: impl Iterator<Item = &'a str>) -> String {
    cells
        .flat_map(|cell| {
            let cell = cell.replace(":::", ";");
            // Before the split at commas, which can be the decimal one.
            let parts = cell.split([';', '\n', '\r']).flat_map(split_slashes).filter(|p| !is_scientific(p));
            parts.flat_map(|p| p.split(',').map(clean_number).collect::<Vec<_>>()).collect::<Vec<_>>()
        })
        .find(|n| !n.is_empty())
        .unwrap_or_default()
}

/// Contacts (blank id and key) of a CSV file and the number of rows skipped (no name or no number; blank lines do not count).
/// None when the header has no name column or no number column.
pub fn parse_csv(bytes: &[u8]) -> Option<(Vec<Contact>, usize)> {
    let text = decode(bytes);
    let first_line = text.lines().next().unwrap_or("");
    let count = |s: char| first_line.matches(s).count();
    let sep = [';', ',', '\t'].into_iter().max_by_key(|&s| (count(s), s == ';')).unwrap();
    let mut rows = read_records(&text, sep).into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty()));
    let cols = columns(&rows.next()?);
    let has = |wanted: fn(&Col) -> bool| cols.iter().any(wanted);
    if !has(|c| matches!(c, Col::FullName | Col::Last | Col::First | Col::Company)) || !has(|c| matches!(c, Col::Mobile | Col::Home | Col::Work | Col::CompanyPhone | Col::Labeled(_))) {
        return None;
    }
    let (mut contacts, mut skipped) = (Vec::new(), 0);
    for row in rows {
        let row: Vec<String> = row.iter().map(|v| ascii_punctuation(v.trim())).collect();
        let kind_of = |c: &Col| match c {
            Col::Labeled(at) => labeled(row.get(*at).map_or("", String::as_str)),
            c => *c,
        };
        let cells = |kind: Col| cols.iter().zip(&row).filter(move |(c, _)| kind_of(c) == kind).map(|(_, v)| v.as_str());
        let text = |kind: Col| cells(kind).find(|v| !v.is_empty()).unwrap_or("").to_string();
        let company = text(Col::Company);
        let (first_name, last_name) = split_name(&text(Col::First), &text(Col::Last), &text(Col::FullName), &company);
        let c = Contact {
            first_name,
            last_name,
            company,
            home: first_number(cells(Col::Home)),
            work: first_number(cells(Col::Work).chain(cells(Col::CompanyPhone))),
            mobile: first_number(cells(Col::Mobile)),
            ..Default::default()
        };
        if c.name(NamePart::First).is_empty() || c.numbers().iter().all(|n| n.is_empty()) {
            skipped += 1;
        } else {
            contacts.push(c);
        }
    }
    Some((contacts, skipped))
}

/// Adds imported rows to the contacts the scope sees; a row with the same name and company (case-insensitive) updates
/// that contact's numbers (and splits its name when only the row has it in two parts) instead; directory contacts are never touched. Returns (added, updated).
pub fn merge(contacts: &mut Vec<Contact>, scope: &Scope, rows: Vec<Contact>) -> (usize, usize) {
    let identity = |c: &Contact| (c.name(NamePart::First).to_lowercase(), c.company.trim().to_lowercase());
    let mut index = HashMap::new();
    // Its own contacts first, as in `visible`.
    for own in [true, false] {
        for (i, c) in contacts.iter().enumerate().filter(|(_, c)| c.directory.is_empty() && (c.key == scope.key) == own && scope.sees(c)) {
            index.entry(identity(c)).or_insert(i);
        }
    }
    let (mut added, mut updated) = (0, 0);
    for row in rows {
        match index.entry(identity(&row)) {
            Entry::Occupied(at) => {
                let c = &mut contacts[*at.get()];
                let mut changed = false;
                // The same name, now known in two parts.
                if c.first_name.is_empty() && !row.first_name.is_empty() {
                    (c.first_name, c.last_name) = (row.first_name, row.last_name);
                    changed = true;
                }
                for (field, new) in [(&mut c.home, row.home), (&mut c.work, row.work), (&mut c.mobile, row.mobile)] {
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

    fn contact(key: &str, name: &str, home: &str, work: &str, mobile: &str) -> Contact {
        Contact {
            id: format!("id-{name}"),
            key: key.into(),
            last_name: name.into(),
            home: home.into(),
            work: work.into(),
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

    fn scope<'a>(key: &'a str, accounts: &'a [String], per_account: bool, directories: &'a [String]) -> Scope<'a> {
        Scope { key, accounts, per_account, directories }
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
        let scope = |key, per_account| scope(key, &accounts, per_account, &[]);
        assert_eq!(contact_name(&contacts, &scope("a", true), NamePart::First, "0041211234567").as_deref(), Some("Alice"));
        assert_eq!(contact_name(&contacts, &scope("b", true), NamePart::First, "0041211234567").as_deref(), Some("Bob"));
        assert_eq!(contact_name(&contacts, &scope("b", false), NamePart::First, "0041211234567").as_deref(), Some("Bob"));
        assert_eq!(contact_name(&contacts, &scope("a", false), NamePart::First, "0041211234567").as_deref(), Some("Alice"));
        assert_eq!(contact_name(&contacts, &scope("a", true), NamePart::First, "0799999999"), None);
        assert_eq!(contact_name(&contacts, &scope("a", false), NamePart::First, "0799999999").as_deref(), Some("OnlyB"));
        for per_account in [true, false] {
            assert_eq!(contact_name(&contacts, &scope("a", per_account), NamePart::First, "30").as_deref(), Some("Old"));
            assert_eq!(contact_name(&contacts, &scope("b", per_account), NamePart::First, "30").as_deref(), Some("Old"));
            assert_eq!(contact_name(&contacts, &scope("a", per_account), NamePart::First, ""), None);
            for key in ["a", "b"] {
                let index = name_index(&contacts, &scope(key, per_account), NamePart::First);
                for number in ["0041211234567", "0799999999", "30", "31", ""] {
                    assert_eq!(index.get(&match_key(number)).cloned(), contact_name(&contacts, &scope(key, per_account), NamePart::First, number), "{key} {per_account} {number}");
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
        assert_eq!(c.name(NamePart::First), "Anne Dupont");
        assert_eq!(c.company, "Caf\u{e9}; Bar");
        // Both are work numbers: the first one is kept.
        assert_eq!((c.home.as_str(), c.work.as_str()), ("", "20"));
        assert_eq!(c.mobile, "");
    }

    #[test]
    fn csv_outlook_and_google() {
        let outlook = "First Name,Last Name,Company,Business Fax,Business Phone,Mobile Phone\nAnne,Dupont,ACME,021 000 00 00,021 123 45 67,079 111 22 33\n";
        let (rows, skipped) = parse_csv(outlook.as_bytes()).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!((rows[0].name(NamePart::First).as_str(), rows[0].company.as_str()), ("Anne Dupont", "ACME"));
        assert_eq!((rows[0].work.as_str(), rows[0].mobile.as_str()), ("0211234567", "0791112233"));
        let google = "First Name,Last Name,Organization Name,Phone 1 - Label,Phone 1 - Value\nAnne,Dupont,ACME,Work,021 123 45 67\n";
        let (rows, _) = parse_csv(google.as_bytes()).unwrap();
        assert_eq!((rows[0].name(NamePart::First).as_str(), rows[0].company.as_str(), rows[0].work.as_str()), ("Anne Dupont", "ACME", "0211234567"));
    }

    fn parse(csv: &str) -> Vec<Contact> {
        parse_csv(csv.as_bytes()).unwrap().0
    }

    #[test]
    fn csv_outlook_french_ignores_fax_and_the_like() {
        let rows = parse("Pr\u{e9}nom;Nom;Soci\u{e9}t\u{e9};T\u{e9}l\u{e9}copie (bureau);T\u{e9}l\u{e9}phone (bureau);T\u{e9}l. mobile\nAnne;Dupont;ACME;021 000 00 00;021 123 45 67;079 111 22 33\n");
        assert_eq!((rows[0].name(NamePart::First).as_str(), rows[0].company.as_str()), ("Anne Dupont", "ACME"));
        assert_eq!((rows[0].work.as_str(), rows[0].mobile.as_str()), ("0211234567", "0791112233"));
        for ignored in ["T\u{e9}lex", "T\u{e9}l\u{e9}avertisseur", "Pager Phone", "T\u{e9}l\u{e9}phone de l'assistant(e)", "Assistant's Phone", "Site internet", "Business Fax"] {
            let rows = parse(&format!("Nom;{ignored};T\u{e9}l\u{e9}phone\nAnne;11;20\n"));
            assert_eq!((rows[0].home.as_str(), rows[0].work.as_str()), ("", "20"), "{ignored}");
        }
        for home in ["Home Phone", "T\u{e9}l\u{e9}phone (domicile)", "T\u{e9}l. priv\u{e9}", "Domicile"] {
            let rows = parse(&format!("Nom;{home};T\u{e9}l\u{e9}phone\nAnne;11;20\n"));
            assert_eq!((rows[0].home.as_str(), rows[0].work.as_str()), ("11", "20"), "{home}");
        }
    }

    #[test]
    fn csv_outlook_com_company_is_not_its_main_phone() {
        let rows = parse("First Name,Last Name,Company Main Phone,Business Phone,Company\nAnne,Dupont,021 000 00 00,021 123 45 67,ACME\nBob,Martin,021 000 00 00,,ACME\n");
        assert_eq!((rows[0].company.as_str(), rows[0].work.as_str()), ("ACME", "0211234567"));
        assert_eq!((rows[1].company.as_str(), rows[1].work.as_str()), ("ACME", "0210000000"));
    }

    #[test]
    fn csv_google_old_format() {
        let rows = parse("Name,Given Name,Family Name,Organization 1 - Type,Organization 1 - Name,Organization 1 - Title,Phone 1 - Type,Phone 1 - Value\nAnne Dupont,Anne,Dupont,Work,ACME,CEO,Mobile,079 111 22 33\n,Bob,Martin,,,,,20\n");
        assert_eq!(
            (rows[0].name(NamePart::First).as_str(), rows[0].company.as_str(), rows[0].work.as_str(), rows[0].mobile.as_str()),
            ("Anne Dupont", "ACME", "", "0791112233")
        );
        assert_eq!((rows[1].name(NamePart::First).as_str(), rows[1].company.as_str(), rows[1].work.as_str()), ("Bob Martin", "", "20"));
        assert_eq!(
            parse("Nom;Pr\u{e9}nom;Nom complet;Mobile\nDupont;Anne;Anne C. Dupont;1\nDupont;Anne;;1\n").iter().map(|c| c.name(NamePart::First)).collect::<Vec<_>>(),
            ["Anne Dupont", "Anne Dupont"]
        );
    }

    #[test]
    fn csv_google_label_gives_the_kind_of_number() {
        let rows = parse("First Name,Last Name,Phone 1 - Label,Phone 1 - Value,Phone 2 - Label,Phone 2 - Value\nAnne,Dupont,Mobile,079 111 22 33,Work,021 123 45 67\nBob,Martin,Work Fax,021 000 00 00,* Portable,079 1\n");
        assert_eq!((rows[0].work.as_str(), rows[0].mobile.as_str()), ("0211234567", "0791112233"));
        assert_eq!((rows[1].work.as_str(), rows[1].mobile.as_str()), ("", "0791"));
        let rows = parse("Name,Phone 1 - Label,Phone 1 - Value,Phone 2 - Label,Phone 2 - Value\nAnne,Home,11,Work,20\n");
        assert_eq!((rows[0].home.as_str(), rows[0].work.as_str()), ("11", "20"));
        // A digit in a label is no number.
        assert_eq!(parse_csv(b"Name,Phone 1 - Label,Phone 1 - Value\nAnne,Line 2,\n"), Some((vec![], 1)));
    }

    #[test]
    fn csv_scientific_notation_is_no_number() {
        for cell in ["4,17911E+10", "4.17911E+10", " 4E+10 ", "4,17911e10"] {
            assert_eq!(first_number([cell].into_iter()), "", "{cell}");
        }
        assert_eq!(first_number(["4,17911E+10; 021 1"].into_iter()), "0211");
        let (rows, skipped) = parse_csv(b"Nom;Interne;Mobile\nAnne;20;4,17911E+10\nBob;;4,17911E+10\n").unwrap();
        assert_eq!((rows.len(), skipped), (1, 1));
        let accounts = vec!["a".to_string()];
        let scope = scope("a", &accounts, true, &[]);
        let mut contacts = vec![contact("a", "Anne", "", "20", "0791112233")];
        assert_eq!(merge(&mut contacts, &scope, rows), (0, 0));
        assert_eq!(contacts[0].mobile, "0791112233");
    }

    #[test]
    fn csv_several_numbers_in_a_cell() {
        for cell in ["021 123 45 67\n022 1", "021 123 45 67\r\n022 1", "021 123 45 67 / 022 1", "021/123 45 67", "n/a / 021 123 45 67", "021 123 45 67 ::: 022 1"] {
            assert_eq!(first_number([cell].into_iter()), "0211234567", "{cell}");
        }
    }

    #[test]
    fn csv_slash_after_an_area_code_does_not_split() {
        for (cell, want) in [
            ("021 / 123 45 67", "0211234567"),
            ("021 123 45 67 / 079 111 22 33", "0211234567"),
            ("20 / 079 111 22 33", "20"),
            ("021 / 123 45 67 / 079 111 22 33", "0211234567"),
        ] {
            assert_eq!(first_number([cell].into_iter()), want, "{cell}");
        }
    }

    #[test]
    fn csv_windows_1252_punctuation() {
        // The curly quotes are text, not the quotes of the CSV.
        let (rows, _) = parse_csv(b"Nom;Soci\xE9t\xE9;Mobile\n\x93Chez\x94 l\x91\x92ami;\"A \x96 B; \x93C\x94 \x97\x85 \x80\";1\n").unwrap();
        assert_eq!(rows[0].name(NamePart::First), "\"Chez\" l''ami");
        assert_eq!(rows[0].company, "A - B; \"C\" -... \u{20AC}");
        assert_eq!(rows[0].mobile, "1");
    }

    #[test]
    fn csv_windows_1252() {
        let (rows, _) = parse_csv(b"Nom;Mobile\r\nLec\x9Cur H\xE9l\xE8ne;079 1\r\n").unwrap();
        assert_eq!(rows[0].name(NamePart::First), "Lec\u{153}ur H\u{e9}l\u{e8}ne");
        assert_eq!(rows[0].mobile, "0791");
    }

    #[test]
    fn csv_utf8_bom_quotes_and_company_only() {
        let csv = "\u{feff}Name,Company,Phone\n\"Say \"\"hi\"\"\nthere\",,\"021 1, 022 2\"\n,ACME,0211\n";
        let (rows, skipped) = parse_csv(csv.as_bytes()).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(rows[0].name(NamePart::First), "Say \"hi\"\nthere");
        assert_eq!(rows[0].work, "0211");
        assert_eq!(rows[1].name(NamePart::First), "ACME");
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
            last_name: "Anne Dupont".into(),
            company: "X".into(),
            work: "0211234567".into(),
            ..Default::default()
        }];
        let row = || Contact {
            last_name: "anne dupont".into(),
            company: "x".into(),
            mobile: "0791112233".into(),
            ..Default::default()
        };
        let scope_a = scope("a", &accounts, true, &[]);
        assert_eq!(merge(&mut contacts, &scope_a, vec![row()]), (0, 1));
        assert_eq!(contacts.len(), 1);
        let c = &contacts[0];
        assert_eq!((c.id.as_str(), c.key.as_str(), c.work.as_str(), c.mobile.as_str()), ("x1", "a", "0211234567", "0791112233"));
        assert_eq!(merge(&mut contacts, &scope_a, vec![row()]), (0, 0));
        let scope_b = scope("b", &accounts, true, &[]);
        assert_eq!(merge(&mut contacts, &scope_b, vec![row()]), (1, 0));
        assert_eq!(contacts.len(), 2);
        assert_eq!(contacts[1].key, "b");
        assert!(!contacts[1].id.is_empty());
    }

    #[test]
    fn merge_row_repeated_in_the_file_updates_the_added_contact() {
        let accounts = vec!["a".to_string()];
        let scope = scope("a", &accounts, true, &[]);
        let mut contacts = vec![];
        let rows = vec![contact("", "Anne", "20", "", ""), contact("", " ANNE ", "", "", "0791112233")];
        assert_eq!(merge(&mut contacts, &scope, rows), (1, 1));
        assert_eq!(contacts.len(), 1);
        assert_eq!((contacts[0].name(NamePart::First).as_str(), contacts[0].home.as_str(), contacts[0].mobile.as_str()), ("Anne", "20", "0791112233"));
    }

    #[test]
    fn merge_shared_updates_the_contact_of_another_account() {
        let accounts = vec!["a".to_string(), "b".to_string()];
        let scope = scope("a", &accounts, false, &[]);
        let mut contacts = vec![contact("b", "Bob", "21", "", "")];
        assert_eq!(merge(&mut contacts, &scope, vec![contact("", "Bob", "22", "", "")]), (0, 1));
        assert_eq!(contacts, [contact("b", "Bob", "22", "", "")]);
    }

    #[test]
    fn merge_shared_updates_its_own_copy_first() {
        let accounts = vec!["a".to_string(), "b".to_string()];
        let scope = scope("a", &accounts, false, &[]);
        let mut contacts = vec![contact("b", "Bob", "21", "", ""), contact("a", "Bob", "21", "", "")];
        assert_eq!(merge(&mut contacts, &scope, vec![contact("", "Bob", "22", "", "")]), (0, 1));
        assert_eq!(contacts, [contact("b", "Bob", "21", "", ""), contact("a", "Bob", "22", "", "")]);
    }

    fn dir_contact(directory: &str, name: &str, work: &str) -> Contact {
        Contact {
            last_name: name.into(),
            work: work.into(),
            directory: directory.into(),
            ..Default::default()
        }
    }

    #[test]
    fn scope_sees_ticked_directories() {
        let accounts = vec!["a".to_string(), "b".to_string()];
        let (d1, none) = (vec!["d1".to_string()], vec![]);
        let c = dir_contact("d1", "Dora", "021");
        let sees = |key, directories: &[String], per_account| scope(key, &accounts, per_account, directories).sees(&c);
        assert!(sees("a", &d1, true));
        assert!(!sees("b", &none, true));
        assert!(!sees("b", &["d2".to_string()], true));
        assert!(sees("b", &none, false));
        // A blank key is not a deleted account for a directory contact.
        assert!(!sees("a", &none, true));
    }

    #[test]
    fn directory_names_come_last() {
        let accounts = vec!["a".to_string(), "b".to_string()];
        let d1 = vec!["d1".to_string()];
        let n = "0211234567";
        let contacts = [dir_contact("d1", "Dir", n), contact("b", "Other", "", n, ""), contact("a", "Own", "", n, "")];
        let scope = scope("a", &accounts, false, &d1);
        let key = match_key(n);
        for (list, want) in [(&contacts[..], "Own"), (&contacts[..2], "Other"), (&contacts[..1], "Dir")] {
            assert_eq!(contact_name(list, &scope, NamePart::First, n).as_deref(), Some(want));
            assert_eq!(name_index(list, &scope, NamePart::First)[&key], want);
        }
    }

    #[test]
    fn merge_never_touches_directories() {
        let accounts = vec!["a".to_string()];
        let d1 = vec!["d1".to_string()];
        let scope = scope("a", &accounts, false, &d1);
        for per_account in [false, true] {
            let mut contacts = vec![dir_contact("d1", "Dora", "021")];
            let row = Contact {
                last_name: "Dora".into(),
                mobile: "079".into(),
                ..Default::default()
            };
            assert_eq!(merge(&mut contacts, &Scope { per_account, ..scope }, vec![row]), (1, 0));
            assert_eq!(contacts[0], dir_contact("d1", "Dora", "021"));
            assert_eq!((contacts[1].key.as_str(), contacts[1].directory.as_str()), ("a", ""));
        }
    }

    #[test]
    fn name_in_two_parts() {
        let split = |first: &str, last: &str, full: &str| split_name(first, last, full, "ACME");
        let some = |first: &str, last: &str| (first.to_string(), last.to_string());
        assert_eq!(split("Anne", "Dupont", "Dupont A."), some("Anne", "Dupont"));
        assert_eq!(split("Anne", "", "Anne Dupont"), some("", "Anne Dupont"));
        assert_eq!(split("Anne", "", ""), some("Anne", ""));
        assert_eq!(split("", "", "Support"), some("", "Support"));
        assert_eq!(split("", "", ""), some("", "ACME"));
        let c = |first: &str, last: &str| Contact {
            first_name: first.into(),
            last_name: last.into(),
            ..Default::default()
        };
        assert_eq!(c("Anne", "Dupont").name(NamePart::First), "Anne Dupont");
        assert_eq!(c("Anne", "Dupont").name(NamePart::Last), "Dupont Anne");
        for part in [NamePart::First, NamePart::Last] {
            assert_eq!((c("", "Support").name(part), c("Anne", "").name(part)), ("Support".into(), "Anne".into()));
        }
        let old: Contact = serde_json::from_str(r#"{"id":"1","name":"Anne Dupont","landline":"021"}"#).unwrap();
        assert_eq!((old.first_name.as_str(), old.last_name.as_str(), old.work.as_str()), ("", "Anne Dupont", "021"));
    }

    #[test]
    fn merge_splits_the_name_of_an_older_contact() {
        let accounts = vec!["a".to_string()];
        let scope = scope("a", &accounts, true, &[]);
        let mut contacts = vec![contact("a", "Anne Dupont", "20", "", "")];
        let rows = || parse("Pr\u{e9}nom;Nom;Interne\nAnne;Dupont;20\n");
        assert_eq!(merge(&mut contacts, &scope, rows()), (0, 1));
        assert_eq!((contacts.len(), contacts[0].first_name.as_str(), contacts[0].last_name.as_str()), (1, "Anne", "Dupont"));
        assert_eq!(merge(&mut contacts, &scope, rows()), (0, 0));
        // A full name never undoes it.
        assert_eq!(merge(&mut contacts, &scope, parse("Nom complet;Interne\nAnne Dupont;20\n")), (0, 0));
        assert_eq!(contacts[0].first_name, "Anne");
    }
}
