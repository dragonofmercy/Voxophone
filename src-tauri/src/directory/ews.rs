//! Exchange Web Services: lists the public contact folders and reads their contacts. Read only: `FindFolder` and `FindItem` are the only operations.
use super::winhttp::{self, Auth, HttpError};
use crate::i18n::{t, t_args};
use crate::model::contacts::{first_number, split_name, Contact};
use roxmltree::{Document, Node};
use serde::Serialize;
use std::collections::VecDeque;

const PATH: &str = "/EWS/Exchange.asmx";
// shortcut: at most 500 folders listed, one request each; walk from a folder picked by the user if a server ever has more
const MAX_FOLDERS: usize = 500;
const PAGE: u32 = 500;
// shortcut: at most 100 000 contacts per folder; raise it if a real folder ever holds more
const MAX_PAGES: usize = 200;
/// Where a landline comes from, best first.
const LANDLINES: [&str; 7] = ["BusinessPhone", "CompanyMainPhone", "BusinessPhone2", "PrimaryPhone", "HomePhone", "HomePhone2", "OtherTelephone"];
const MOBILE: &str = "MobilePhone";

/// Sends a SOAP envelope and gives the answer's body.
pub trait Transport {
    fn post(&self, body: &str) -> Result<Vec<u8>, HttpError>;
}

/// The real one. No Debug: it holds the password.
pub struct Server {
    pub host: String,
    /// User name and password; None = the Windows session.
    pub login: Option<(String, String)>,
}

impl Transport for Server {
    fn post(&self, body: &str) -> Result<Vec<u8>, HttpError> {
        let auth = match &self.login {
            Some((username, password)) => Auth::Password { username, password },
            None => Auth::Session,
        };
        winhttp::post(&self.host, PATH, body, &auth)
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    pub id: String,
    pub path: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EwsError {
    Http(HttpError),
    /// The server's ResponseCode, or the code of a SOAP fault.
    Server(String),
    /// Not a complete EWS answer.
    Invalid,
}

impl EwsError {
    /// For the user, in the current language.
    pub fn text(&self) -> String {
        let other = |code: &str| t_args("directories.errors.other", &[("code", code)]);
        match self {
            EwsError::Http(HttpError::Unreachable) => t("directories.errors.unreachable"),
            EwsError::Http(HttpError::Timeout) => t("directories.errors.timeout"),
            EwsError::Http(HttpError::Certificate) => t("directories.errors.certificate"),
            EwsError::Http(HttpError::Auth) => t("directories.errors.auth"),
            EwsError::Http(HttpError::TooLarge) => t("directories.errors.tooLarge"),
            EwsError::Http(HttpError::Status(code)) => other(&format!("HTTP {code}")),
            EwsError::Http(HttpError::Other(code)) => other(&format!("WinHTTP {code}")),
            EwsError::Server(code) => match code.as_str() {
                "ErrorAccessDenied" => t("directories.errors.denied"),
                "ErrorFolderNotFound" | "ErrorItemNotFound" => t("directories.errors.folder"),
                code => other(code),
            },
            EwsError::Invalid => t("directories.errors.invalid"),
        }
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn folder_id(id: &str) -> String {
    format!(r#"<t:FolderId Id="{}"/>"#, escape(id))
}

/// First element with this local name under `node`, at any depth.
fn find<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.descendants().find(|n| n.has_tag_name(name))
}

/// Child element with this local name.
fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.has_tag_name(name))
}

/// Trimmed text of the child element with this local name; blank when absent.
fn child_text<'a>(node: Node<'a, '_>, name: &str) -> &'a str {
    child(node, name).and_then(|n| n.text()).unwrap_or("").trim()
}

/// Drops the characters XML 1.0 forbids, raw or as references (`&#x1;`): Exchange sends those of old contacts, and one would make the whole answer unreadable.
fn drop_forbidden(text: &str) -> String {
    let allowed = |c: char| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{FFFD}' | '\u{10000}'..);
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("&#") {
        let (before, reference) = rest.split_at(at);
        out.extend(before.chars().filter(|c| allowed(*c)));
        let digits = reference[2..].split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        let end = 2 + digits.len();
        let code = digits.strip_prefix('x').map_or_else(|| digits.parse(), |hex| u32::from_str_radix(hex, 16));
        let forbidden = code.is_ok_and(|n| !char::from_u32(n).is_some_and(allowed));
        if forbidden && reference[end..].starts_with(';') {
            rest = &reference[end + 1..];
        } else {
            // Kept, or left for the parser to refuse.
            out.push_str(&reference[..end]);
            rest = &reference[end..];
        }
    }
    out.extend(rest.chars().filter(|c| allowed(*c)));
    out
}

/// Runs one operation; `read` gets the RootFolder of a successful answer and gives None when it is not complete.
fn call<T>(transport: &dyn Transport, operation: &str, read: impl FnOnce(Node) -> Option<T>) -> Result<T, EwsError> {
    let envelope = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types" xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages"><s:Header><t:RequestServerVersion Version="Exchange2013"/></s:Header><s:Body>{operation}</s:Body></s:Envelope>"#
    );
    let body = transport.post(&envelope).map_err(EwsError::Http)?;
    let text = std::str::from_utf8(&body).map_err(|_| EwsError::Invalid)?;
    let text = drop_forbidden(text);
    let doc = Document::parse(&text).map_err(|_| EwsError::Invalid)?;
    let root = doc.root_element();
    let code = find(root, "ResponseCode").or_else(|| find(root, "faultcode")).and_then(|n| n.text()).ok_or(EwsError::Invalid)?.trim();
    if code != "NoError" {
        // A faultcode is a qualified name (`a:ErrorSchemaValidation`).
        return Err(EwsError::Server(code.rsplit(':').next().unwrap_or(code).to_string()));
    }
    find(root, "RootFolder").and_then(read).ok_or(EwsError::Invalid)
}

struct Subfolder {
    id: String,
    name: String,
    class: String,
    count: u32,
    children: u32,
}

fn subfolders(transport: &dyn Transport, parent: &str) -> Result<Vec<Subfolder>, EwsError> {
    let operation = format!(
        r#"<m:FindFolder Traversal="Shallow"><m:FolderShape><t:BaseShape>Default</t:BaseShape><t:AdditionalProperties><t:FieldURI FieldURI="folder:FolderClass"/></t:AdditionalProperties></m:FolderShape><m:ParentFolderIds>{parent}</m:ParentFolderIds></m:FindFolder>"#
    );
    call(transport, &operation, |root| {
        if root.attribute("IncludesLastItemInRange") == Some("false") {
            return None;
        }
        let number = |f, name| child_text(f, name).parse().unwrap_or(0);
        let folders = find(root, "Folders")?.children().filter(Node::is_element);
        folders
            .map(|f| {
                Some(Subfolder {
                    id: child(f, "FolderId")?.attribute("Id")?.to_string(),
                    name: child_text(f, "DisplayName").to_string(),
                    class: child_text(f, "FolderClass").to_string(),
                    count: number(f, "TotalCount"),
                    children: number(f, "ChildFolderCount"),
                })
            })
            .collect()
    })
}

/// The contact folders among the public folders, sorted by path. `Deep` traversal does not exist there: one request per parent folder.
pub fn contact_folders(transport: &dyn Transport) -> Result<Vec<FolderInfo>, EwsError> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([(r#"<t:DistinguishedFolderId Id="publicfoldersroot"/>"#.to_string(), String::new())]);
    for visited in 0..MAX_FOLDERS {
        let Some((parent, prefix)) = queue.pop_front() else { break };
        let folders = match subfolders(transport, &parent) {
            // A folder the user has no right on, or deleted meanwhile: left out with its children.
            Err(EwsError::Server(code)) if visited > 0 && matches!(code.as_str(), "ErrorAccessDenied" | "ErrorFolderNotFound" | "ErrorItemNotFound") => continue,
            folders => folders?,
        };
        for f in folders {
            let path = format!("{prefix}{}", f.name);
            if f.children > 0 {
                queue.push_back((folder_id(&f.id), format!("{path}/")));
            }
            if f.class.starts_with("IPF.Contact") {
                found.push(FolderInfo { id: f.id, path, count: f.count });
            }
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

/// None for anything but a contact with a name and a number.
fn contact(item: Node) -> Option<Contact> {
    if !item.has_tag_name("Contact") {
        return None;
    }
    let phones = child(item, "PhoneNumbers")?;
    let number = |key: &str| first_number(phones.children().filter(|n| n.attribute("Key") == Some(key)).filter_map(|n| n.text()));
    let landlines: Vec<String> = LANDLINES.into_iter().map(number).filter(|n| !n.is_empty()).collect();
    let short = |n: &&String| n.chars().filter(char::is_ascii_digit).count() <= 5;
    let company = child_text(item, "CompanyName");
    let instead = [child_text(item, "FileAs"), company].into_iter().find(|n| !n.is_empty()).unwrap_or("");
    let (first_name, last_name) = split_name(child_text(item, "GivenName"), child_text(item, "Surname"), child_text(item, "DisplayName"), instead);
    if first_name.is_empty() && last_name.is_empty() {
        return None;
    }
    let c = Contact {
        first_name,
        last_name,
        company: company.to_string(),
        internal: landlines.first().filter(short).cloned().unwrap_or_default(),
        landline: landlines.iter().find(|n| !short(n)).cloned().unwrap_or_default(),
        mobile: number(MOBILE),
        ..Default::default()
    };
    (!landlines.is_empty() || !c.mobile.is_empty()).then_some(c)
}

/// Every contact of a folder with a name and a number; id, key and directory are left blank. All pages or an error, never a part.
pub fn contacts(transport: &dyn Transport, folder: &str) -> Result<Vec<Contact>, EwsError> {
    let fields: String = ["DisplayName", "GivenName", "Surname", "FileAs", "CompanyName"].iter().map(|f| format!(r#"<t:FieldURI FieldURI="contacts:{f}"/>"#)).collect();
    let phones: String = LANDLINES.iter().chain([&MOBILE]).map(|k| format!(r#"<t:IndexedFieldURI FieldURI="contacts:PhoneNumber" FieldIndex="{k}"/>"#)).collect();
    let parent = folder_id(folder);
    let mut found = Vec::new();
    let mut offset = 0;
    for _ in 0..MAX_PAGES {
        let operation = format!(
            r#"<m:FindItem Traversal="Shallow"><m:ItemShape><t:BaseShape>IdOnly</t:BaseShape><t:AdditionalProperties>{fields}{phones}</t:AdditionalProperties></m:ItemShape><m:IndexedPageItemView MaxEntriesReturned="{PAGE}" Offset="{offset}" BasePoint="Beginning"/><m:ParentFolderIds>{parent}</m:ParentFolderIds></m:FindItem>"#
        );
        let next = call(transport, &operation, |root| {
            found.extend(find(root, "Items")?.children().filter_map(contact));
            if root.attribute("IncludesLastItemInRange") == Some("true") {
                return Some(None);
            }
            // A page that does not advance would be asked for again without end.
            root.attribute("IndexedPagingOffset")?.parse::<u32>().ok().filter(|next| *next > offset).map(Some)
        })?;
        match next {
            Some(next) => offset = next,
            None => return Ok(found),
        }
    }
    Err(EwsError::Invalid)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::model::contacts::NamePart;
    use std::cell::RefCell;

    /// Gives the canned answers in order and records the requests.
    pub struct Fake {
        answers: RefCell<Vec<Result<Vec<u8>, HttpError>>>,
        bodies: RefCell<Vec<String>>,
    }

    impl Fake {
        pub fn new(answers: Vec<Result<String, HttpError>>) -> Self {
            Fake {
                answers: RefCell::new(answers.into_iter().rev().map(|a| a.map(String::into_bytes)).collect()),
                bodies: RefCell::default(),
            }
        }

        pub fn requests(&self) -> usize {
            self.bodies.borrow().len()
        }
    }

    impl Transport for Fake {
        fn post(&self, body: &str) -> Result<Vec<u8>, HttpError> {
            self.bodies.borrow_mut().push(body.to_string());
            self.answers.borrow_mut().pop().expect("one request too many")
        }
    }

    fn envelope_of(message: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><m:Response xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><m:ResponseMessages>{message}</m:ResponseMessages></m:Response></s:Body></s:Envelope>"#
        )
    }

    pub fn refused(code: &str) -> String {
        envelope_of(&format!(r#"<m:ResponseMessage ResponseClass="Error"><m:MessageText>No.</m:MessageText><m:ResponseCode>{code}</m:ResponseCode></m:ResponseMessage>"#))
    }

    fn folder(tag: &str, id: &str, class: &str, name: &str, total: u32, children: u32) -> String {
        format!(r#"<t:{tag}><t:FolderId Id="{id}" ChangeKey="k"/><t:FolderClass>{class}</t:FolderClass><t:DisplayName>{name}</t:DisplayName><t:TotalCount>{total}</t:TotalCount><t:ChildFolderCount>{children}</t:ChildFolderCount></t:{tag}>"#)
    }

    fn folders(list: &[String]) -> String {
        envelope_of(&format!(
            r#"<m:FindFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:RootFolder TotalItemsInView="{}" IncludesLastItemInRange="true"><t:Folders>{}</t:Folders></m:RootFolder></m:FindFolderResponseMessage>"#,
            list.len(),
            list.concat()
        ))
    }

    pub fn page(next: u32, last: bool, items: &str) -> String {
        envelope_of(&format!(
            r#"<m:FindItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:RootFolder IndexedPagingOffset="{next}" TotalItemsInView="900" IncludesLastItemInRange="{last}"><t:Items>{items}</t:Items></m:RootFolder></m:FindItemResponseMessage>"#
        ))
    }

    pub fn item(tag: &str, fields: &[(&str, &str)], phones: &[(&str, &str)]) -> String {
        let fields: String = fields.iter().map(|(k, v)| format!("<t:{k}>{v}</t:{k}>")).collect();
        let phones: String = phones.iter().map(|(k, v)| format!(r#"<t:Entry Key="{k}">{v}</t:Entry>"#)).collect();
        format!(r#"<t:{tag}><t:ItemId Id="i" ChangeKey="k"/>{fields}<t:PhoneNumbers>{phones}</t:PhoneNumbers></t:{tag}>"#)
    }

    fn read(items: &str) -> Vec<Contact> {
        contacts(&Fake::new(vec![Ok(page(1, true, items))]), "f").unwrap()
    }

    #[test]
    fn walks_folders() {
        let t = Fake::new(vec![
            Ok(folders(&[
                folder("Folder", "b&amp;&quot;1", "IPF.Note", "B", 4, 1),
                folder("ContactsFolder", "d1", "IPF.Contact", "D", 5, 0),
                folder("ContactsFolder", "a1", "IPF.Contact", "A", 12, 0),
            ])),
            Ok(folders(&[folder("ContactsFolder", "c1", "IPF.Contact.Custom", "C", 3, 0)])),
        ]);
        let info = |id: &str, path: &str, count| FolderInfo { id: id.into(), path: path.into(), count };
        assert_eq!(contact_folders(&t), Ok(vec![info("a1", "A", 12), info("c1", "B/C", 3), info("d1", "D", 5)]));
        let bodies = t.bodies.borrow();
        assert_eq!(bodies.len(), 2);
        assert!(bodies[0].contains(r#"<t:DistinguishedFolderId Id="publicfoldersroot"/>"#) && bodies[0].contains(r#"Traversal="Shallow""#));
        assert!(bodies[1].contains(r#"<t:FolderId Id="b&amp;&quot;1"/>"#), "{}", bodies[1]);
        assert!(bodies.iter().all(|b| Document::parse(b).is_ok()));
    }

    #[test]
    fn skips_unreadable_child_folder() {
        let root = || Ok(folders(&[folder("Folder", "b", "IPF.Note", "B", 0, 1), folder("Folder", "d", "IPF.Note", "D", 0, 1)]));
        let t = Fake::new(vec![root(), Ok(refused("ErrorAccessDenied")), Ok(folders(&[folder("ContactsFolder", "e", "IPF.Contact", "E", 1, 0)]))]);
        let paths: Vec<String> = contact_folders(&t).unwrap().into_iter().map(|f| f.path).collect();
        assert_eq!(paths, ["D/E"]);
        for code in ["ErrorFolderNotFound", "ErrorItemNotFound"] {
            let t = Fake::new(vec![root(), Ok(refused(code)), Ok(folders(&[]))]);
            assert_eq!(contact_folders(&t), Ok(vec![]));
        }
        // Anything else is not a matter of rights: no partial list.
        let t = Fake::new(vec![root(), Ok(refused("ErrorServerBusy"))]);
        assert_eq!(contact_folders(&t), Err(EwsError::Server("ErrorServerBusy".into())));
        let part = folders(&[]).replace(r#"IncludesLastItemInRange="true""#, r#"IncludesLastItemInRange="false""#);
        for answers in [vec![Ok(part.clone())], vec![root(), Ok(part)]] {
            assert_eq!(contact_folders(&Fake::new(answers)), Err(EwsError::Invalid));
        }
        let t = Fake::new(vec![root(), Err(HttpError::Timeout)]);
        assert_eq!(contact_folders(&t), Err(EwsError::Http(HttpError::Timeout)));
        let t = Fake::new(vec![Ok(refused("ErrorAccessDenied"))]);
        assert_eq!(contact_folders(&t), Err(EwsError::Server("ErrorAccessDenied".into())));
    }

    #[test]
    fn folder_walk_is_bounded() {
        // Every folder has a child: only the limit stops the walk.
        let endless = (0..MAX_FOLDERS).map(|_| Ok(folders(&[folder("Folder", "x", "IPF.Note", "X", 0, 1)]))).collect();
        let t = Fake::new(endless);
        assert_eq!(contact_folders(&t), Ok(vec![]));
        assert_eq!(t.requests(), MAX_FOLDERS);
    }

    #[test]
    fn reads_contacts_in_pages() {
        let one = |name: &str| item("Contact", &[("DisplayName", name)], &[("BusinessPhone", "021 123 45 67")]);
        let t = Fake::new(vec![Ok(page(500, false, &one("Alice"))), Ok(page(501, true, &one("Bob")))]);
        let read = contacts(&t, "a&b").unwrap();
        assert_eq!(read.iter().map(|c| c.last_name.as_str()).collect::<Vec<_>>(), ["Alice", "Bob"]);
        assert!(read.iter().all(|c| c.id.is_empty() && c.key.is_empty() && c.directory.is_empty()));
        let bodies = t.bodies.borrow();
        assert!(bodies[0].contains(r#"Offset="0""#) && bodies[0].contains(r#"MaxEntriesReturned="500""#) && bodies[0].contains(r#"<t:FolderId Id="a&amp;b"/>"#));
        assert!(bodies[1].contains(r#"Offset="500""#));
        assert!(bodies.iter().all(|b| Document::parse(b).is_ok()));
    }

    #[test]
    fn contact_paging_is_bounded() {
        // Always one more page, each one advancing.
        let t = Fake::new((1..=MAX_PAGES as u32).map(|n| Ok(page(n, false, ""))).collect());
        assert_eq!(contacts(&t, "f"), Err(EwsError::Invalid));
        assert_eq!(t.requests(), MAX_PAGES);
    }

    #[test]
    fn maps_numbers() {
        let numbers = |tag: &str, phones: &[(&str, &str)]| read(&item(tag, &[("DisplayName", "Alice")], phones)).pop().map(|c| [c.internal, c.landline, c.mobile]);
        let some = |internal: &str, landline: &str, mobile: &str| Some([internal.to_string(), landline.to_string(), mobile.to_string()]);
        assert_eq!(numbers("Contact", &[("MobilePhone", "079 123 45 67"), ("BusinessPhone", "+41 21 123 45 67")]), some("", "+41211234567", "0791234567"));
        assert_eq!(numbers("Contact", &[("HomePhone", "021 123 45 67"), ("BusinessPhone", "21")]), some("21", "0211234567", ""));
        // A short number after a long one is not the extension.
        assert_eq!(numbers("Contact", &[("BusinessPhone", "021 123 45 67"), ("HomePhone", "21")]), some("", "0211234567", ""));
        assert_eq!(numbers("Contact", &[("BusinessPhone", " "), ("CompanyMainPhone", "021 123 45 60")]), some("", "0211234560", ""));
        // Two numbers typed in one field: the first one, as on CSV import.
        assert_eq!(numbers("Contact", &[("BusinessPhone", "021 123 45 67 / 021 123 45 68")]), some("", "0211234567", ""));
        assert_eq!(numbers("Contact", &[("BusinessFax", "021 123 45 69")]), None);
        assert_eq!(numbers("DistributionList", &[("BusinessPhone", "021 123 45 67")]), None);
    }

    #[test]
    fn names() {
        let name = |fields: &[(&str, &str)]| read(&item("Contact", fields, &[("MobilePhone", "079 123 45 67")])).pop().map(|c| (c.name(NamePart::First), c.company));
        let some = |name: &str, company: &str| Some((name.to_string(), company.to_string()));
        let all = [("FileAs", "Martin, Alice"), ("DisplayName", "Alice M. &amp; Co"), ("GivenName", "Alice"), ("CompanyName", "Example"), ("Surname", "Martin")];
        assert_eq!(name(&all), some("Alice Martin", "Example"));
        assert_eq!(name(&[("DisplayName", "Alice M. &amp; Co"), ("GivenName", "Alice")]), some("Alice M. & Co", ""));
        assert_eq!(name(&[("DisplayName", " "), ("FileAs", "Martin, Alice"), ("GivenName", "Alice"), ("Surname", "Martin")]), some("Alice Martin", ""));
        assert_eq!(name(&[("Surname", "Martin"), ("FileAs", "M")]), some("Martin", ""));
        assert_eq!(name(&[("FileAs", "Martin, Alice"), ("CompanyName", "Example")]), some("Martin, Alice", "Example"));
        assert_eq!(name(&[("CompanyName", "Example")]), some("Example", "Example"));
        // It would hide the caller's own name behind a blank one.
        assert_eq!(name(&[]), None);
    }

    #[test]
    fn control_characters_do_not_hide_the_folder() {
        let one = |name: &str| item("Contact", &[("DisplayName", name)], &[("BusinessPhone", "021 123 45 67")]);
        let names = |items: &[&str]| read(&items.iter().map(|n| one(n)).collect::<String>()).into_iter().map(|c| c.last_name).collect::<Vec<_>>();
        assert_eq!(names(&["Al&#x1;ice&#31; Martin", "Bob"]), ["Alice Martin", "Bob"]);
        // Raw ones, U+FFFE and half a surrogate pair too.
        assert_eq!(names(&["Al\u{1}ice\u{fffe}", "B&#xFFFE;o&#xD83D;b"]), ["Alice", "Bob"]);
        // Allowed references and escaped text stay.
        assert_eq!(names(&["A&#x9;&#10;&#13;&#233;&#x1F600;", "A&amp;#x1;B"]), ["A\t\n\r\u{e9}\u{1f600}", "A&#x1;B"]);
        // What is no reference at all is still refused.
        assert_eq!(contacts(&Fake::new(vec![Ok(page(1, true, &one("A&#x1 B")))]), "f"), Err(EwsError::Invalid));
    }

    #[test]
    fn error_response_is_an_error() {
        let failing = |answer: String| contacts(&Fake::new(vec![Ok(answer)]), "f").unwrap_err();
        assert_eq!(failing(refused("ErrorAccessDenied")), EwsError::Server("ErrorAccessDenied".into()));
        let fault =
            |detail: &str| format!(r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><faultcode xmlns:a="urn:t">a:ErrorSchemaValidation</faultcode><faultstring>No.</faultstring>{detail}</s:Fault></s:Body></s:Envelope>"#);
        assert_eq!(failing(fault("")), EwsError::Server("ErrorSchemaValidation".into()));
        assert_eq!(failing(fault(r#"<detail><e:ResponseCode xmlns:e="urn:e">ErrorServerBusy</e:ResponseCode></detail>"#)), EwsError::Server("ErrorServerBusy".into()));
        let whole = page(1, true, "");
        assert_eq!(failing(whole[..whole.len() - 20].to_string()), EwsError::Invalid);
        assert_eq!(failing("<html><body>Sign in</body></html>".into()), EwsError::Invalid);
        // NoError without the list is no empty folder.
        assert_eq!(failing(refused("NoError")), EwsError::Invalid);
        assert_eq!(failing(page(0, false, "")), EwsError::Invalid);
        let t = Fake::new(vec![Ok(page(500, false, "")), Ok(page(500, false, ""))]);
        assert_eq!(contacts(&t, "f"), Err(EwsError::Invalid));
        // A later page failing is no shorter folder either.
        let t = Fake::new(vec![Ok(page(500, false, "")), Err(HttpError::Unreachable)]);
        assert_eq!(contacts(&t, "f"), Err(EwsError::Http(HttpError::Unreachable)));
    }

    #[test]
    fn error_texts() {
        let server = |code: &str| EwsError::Server(code.into()).text();
        assert_eq!(EwsError::Http(HttpError::Unreachable).text(), "Serveur injoignable");
        assert_eq!(EwsError::Http(HttpError::Timeout).text(), "Le serveur ne répond pas");
        assert_eq!(EwsError::Http(HttpError::Certificate).text(), "Le certificat du serveur n'est pas valable pour ce nom. Essayez l'adresse utilisée pour le webmail.");
        assert_eq!(EwsError::Http(HttpError::Auth).text(), "Connexion refusée : vérifiez la session Windows ou l'identifiant et le mot de passe");
        assert_eq!(server("ErrorAccessDenied"), "Accès refusé à ce dossier");
        for code in ["ErrorFolderNotFound", "ErrorItemNotFound"] {
            assert_eq!(server(code), "Dossier introuvable : rechargez la liste des dossiers");
        }
        assert_eq!(server("ErrorServerBusy"), "Erreur du serveur (ErrorServerBusy)");
        assert_eq!(EwsError::Http(HttpError::Status(404)).text(), "Erreur du serveur (HTTP 404)");
        assert_eq!(EwsError::Http(HttpError::Other(12157)).text(), "Erreur du serveur (WinHTTP 12157)");
        assert_eq!(EwsError::Http(HttpError::TooLarge).text(), "La réponse du serveur est trop volumineuse");
        assert_eq!(EwsError::Invalid.text(), "La réponse du serveur est illisible : vérifiez son adresse");
    }

    #[test]
    fn folder_info_is_camel_case() {
        let f = FolderInfo { id: "i".into(), path: "A/B".into(), count: 2 };
        assert_eq!(serde_json::to_value(f).unwrap(), serde_json::json!({ "id": "i", "path": "A/B", "count": 2 }));
    }
}
