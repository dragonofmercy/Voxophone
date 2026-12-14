//! One authenticated HTTPS POST through WinHTTP: the Windows session (Negotiate, NTLM), certificate store, no proxy. The only unsafe code of the directories.
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Networking::WinHttp::*;

const MAX_ROUNDS: usize = 3;
const MAX_BODY: usize = 32 * 1024 * 1024;
const CONNECT_TIMEOUT_MS: i32 = 10_000;
const TRANSFER_TIMEOUT_MS: i32 = 30_000;
/// For the whole body: the timeout above starts again at each part received.
const BODY_DEADLINE: Duration = Duration::from_secs(60);

/// Holds the password: never give it a Debug that shows it.
pub enum Auth<'a> {
    Session,
    Password { username: &'a str, password: &'a str },
}

#[derive(Clone, Debug, PartialEq)]
pub enum HttpError {
    Unreachable,
    Certificate,
    Auth,
    Timeout,
    TooLarge,
    Status(u32),
    /// Windows error code.
    Other(u32),
}

fn http_error(code: u32) -> HttpError {
    match code {
        ERROR_WINHTTP_NAME_NOT_RESOLVED | ERROR_WINHTTP_CANNOT_CONNECT | ERROR_WINHTTP_CONNECTION_ERROR => HttpError::Unreachable,
        ERROR_WINHTTP_TIMEOUT => HttpError::Timeout,
        ERROR_WINHTTP_LOGIN_FAILURE => HttpError::Auth,
        ERROR_WINHTTP_SECURE_FAILURE
        | ERROR_WINHTTP_SECURE_CERT_CN_INVALID
        | ERROR_WINHTTP_SECURE_CERT_DATE_INVALID
        | ERROR_WINHTTP_SECURE_CERT_REVOKED
        | ERROR_WINHTTP_SECURE_CERT_REV_FAILED
        | ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE
        | ERROR_WINHTTP_SECURE_INVALID_CA
        | ERROR_WINHTTP_SECURE_INVALID_CERT => HttpError::Certificate,
        code => HttpError::Other(code),
    }
}

/// A host name alone (or an IPv4 address): no scheme, user, port or path.
pub fn valid_host(host: &str) -> bool {
    host.split('.').all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
}

/// The scheme to answer a 401 with: each one once, so a wrong password is not sent often enough to lock the user out. Never Basic or Digest.
fn next_scheme(offered: u32, tried: u32) -> Option<u32> {
    [WINHTTP_AUTH_SCHEME_NEGOTIATE, WINHTTP_AUTH_SCHEME_NTLM].into_iter().find(|s| offered & !tried & s != 0)
}

/// Last error of this thread: to be called right after the failed call.
fn last_error() -> HttpError {
    http_error(std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32)
}

fn check(ok: i32) -> Result<(), HttpError> {
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A WinHTTP handle, closed on drop.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, HttpError> {
        if raw.is_null() {
            Err(last_error())
        } else {
            Ok(Handle(raw))
        }
    }

    fn set_option(&self, option: u32, value: u32) -> Result<(), HttpError> {
        // SAFETY: the handle is open, and the buffer is a live u32 given with its size.
        check(unsafe { WinHttpSetOption(self.0, option, (&raw const value).cast(), size_of::<u32>() as u32) })
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: WinHTTP gave this non-null handle, and only this drop closes it.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// POSTs a SOAP body to `https://<host><path>` and returns the body of a 200 or 500 (SOAP fault) answer.
pub fn post(host: &str, path: &str, body: &str, auth: &Auth) -> Result<Vec<u8>, HttpError> {
    if !valid_host(host) {
        return Err(HttpError::Other(ERROR_WINHTTP_INVALID_URL));
    }
    let (agent, host, verb, path) = (wide("Voxophone"), wide(host), wide("POST"), wide(path));
    let headers = wide("Content-Type: text/xml; charset=utf-8\r\n");

    // No proxy: one could ask for the credentials of the Windows session before TLS starts. The server is on premises.
    // SAFETY: `agent` is NUL-terminated and outlives the call; no proxy names without a proxy.
    let session = Handle::new(unsafe { WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, null(), null(), 0) })?;
    // SAFETY: the session handle is open.
    check(unsafe { WinHttpSetTimeouts(session.0, CONNECT_TIMEOUT_MS, CONNECT_TIMEOUT_MS, TRANSFER_TIMEOUT_MS, TRANSFER_TIMEOUT_MS) })?;
    // SAFETY: the session handle is open and outlives this one (dropped in reverse order); `host` is NUL-terminated.
    let connection = Handle::new(unsafe { WinHttpConnect(session.0, host.as_ptr(), 443, 0) })?;
    // SAFETY: the connection handle is open and outlives this one; `verb` and `path` are NUL-terminated, the null arguments mean the defaults.
    let request = Handle::new(unsafe { WinHttpOpenRequest(connection.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE) })?;
    // A redirect would take the credentials along.
    request.set_option(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_REDIRECTS)?;
    // Low = the session signs in to this host, which the user typed, over checked TLS. High = never, only the given password does.
    let autologon = match auth {
        Auth::Session => WINHTTP_AUTOLOGON_SECURITY_LEVEL_LOW,
        Auth::Password { .. } => WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
    };
    request.set_option(WINHTTP_OPTION_AUTOLOGON_POLICY, autologon)?;

    // Once, not at each round: WinHTTP keeps them on the request.
    // SAFETY: the request handle is open; `headers` is NUL-terminated (length -1).
    check(unsafe { WinHttpAddRequestHeaders(request.0, headers.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD) })?;

    let mut tried = 0;
    for _ in 0..MAX_ROUNDS {
        let length = body.len() as u32;
        // SAFETY: the request handle is open; no more headers; `body` is `length` bytes long and lives past the answer.
        check(unsafe { WinHttpSendRequest(request.0, null(), 0, body.as_ptr().cast(), length, length, 0) })?;
        // SAFETY: the request handle is open and a request was sent.
        if unsafe { WinHttpReceiveResponse(request.0, null_mut()) } == 0 {
            match last_error() {
                HttpError::Other(ERROR_WINHTTP_RESEND_REQUEST) => continue,
                e => return Err(e),
            }
        }
        match (status(&request)?, auth) {
            (code @ (200 | 500), _) => return answer(code, read_body(&request)?),
            (401, Auth::Password { username, password }) => {
                let (mut offered, mut first, mut target) = (0, 0, 0);
                // SAFETY: the request handle has its answer; the three outputs are live u32.
                let ok = unsafe { WinHttpQueryAuthSchemes(request.0, &mut offered, &mut first, &mut target) };
                let scheme = next_scheme(offered, tried).filter(|_| ok != 0).ok_or(HttpError::Auth)?;
                tried |= scheme;
                let (username, password) = (wide(username), wide(password));
                // SAFETY: the request handle is open; both strings are NUL-terminated and WinHTTP copies them.
                check(unsafe { WinHttpSetCredentials(request.0, WINHTTP_AUTH_TARGET_SERVER, scheme, username.as_ptr(), password.as_ptr(), null_mut()) })?;
            }
            // The session was refused: WinHTTP already answered the challenge itself.
            (401, Auth::Session) => return Err(HttpError::Auth),
            (code, _) => return Err(HttpError::Status(code)),
        }
    }
    Err(HttpError::Auth)
}

/// A 500 is worth reading only when it holds a SOAP fault, not the error page of the web server.
fn answer(code: u32, body: Vec<u8>) -> Result<Vec<u8>, HttpError> {
    let namespace = b"http://schemas.xmlsoap.org/soap/envelope/";
    if code == 500 && !body.windows(namespace.len()).any(|w| w == namespace) {
        return Err(HttpError::Status(code));
    }
    Ok(body)
}

fn status(request: &Handle) -> Result<u32, HttpError> {
    let (mut code, mut size) = (0u32, size_of::<u32>() as u32);
    // SAFETY: the request handle has its answer; FLAG_NUMBER writes one u32 into `code`, whose size is given; no header name nor index.
    check(unsafe { WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&raw mut code).cast(), &mut size, null_mut()) })?;
    Ok(code)
}

fn read_body(request: &Handle) -> Result<Vec<u8>, HttpError> {
    let (mut body, mut chunk) = (Vec::new(), vec![0u8; 64 * 1024]);
    let start = Instant::now();
    loop {
        if start.elapsed() > BODY_DEADLINE {
            return Err(HttpError::Timeout);
        }
        // Asked first: a read of more than what has arrived could wait for the whole chunk, past the deadline.
        let (mut available, mut read) = (0, 0);
        // SAFETY: the request handle has its answer and `available` is a live u32.
        check(unsafe { WinHttpQueryDataAvailable(request.0, &mut available) })?;
        if available == 0 {
            return Ok(body);
        }
        let wanted = available.min(chunk.len() as u32);
        // SAFETY: the request handle has its answer; `chunk` is writable for `wanted` bytes, at most its length, and `read` is a live u32.
        check(unsafe { WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), wanted, &mut read) })?;
        if read == 0 {
            return Ok(body);
        }
        if body.len() + read as usize > MAX_BODY {
            return Err(HttpError::TooLarge);
        }
        body.extend_from_slice(&chunk[..read as usize]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_error_codes() {
        for (code, want) in [
            (ERROR_WINHTTP_NAME_NOT_RESOLVED, HttpError::Unreachable),
            (ERROR_WINHTTP_CANNOT_CONNECT, HttpError::Unreachable),
            (ERROR_WINHTTP_CONNECTION_ERROR, HttpError::Unreachable),
            (ERROR_WINHTTP_TIMEOUT, HttpError::Timeout),
            (ERROR_WINHTTP_SECURE_FAILURE, HttpError::Certificate),
            (ERROR_WINHTTP_SECURE_CERT_CN_INVALID, HttpError::Certificate),
            (ERROR_WINHTTP_LOGIN_FAILURE, HttpError::Auth),
            // No common TLS version: the advice about the name would mislead.
            (ERROR_WINHTTP_SECURE_CHANNEL_ERROR, HttpError::Other(12157)),
            (87, HttpError::Other(87)),
        ] {
            assert_eq!(http_error(code), want, "{code}");
        }
    }

    #[test]
    fn checks_the_host() {
        for host in ["mail.example.com", "mail-1.example.com", "server", "192.0.2.1"] {
            assert!(valid_host(host), "{host}");
        }
        for host in [
            "",
            " ",
            "https://mail.example.com",
            "mail.example.com/EWS",
            "mail.example.com:443",
            "mail example.com",
            "mail.example.com ",
            "user@mail.example.com",
            "mail..example.com",
            ".example.com",
            "mail.example.com\0",
            "[::1]",
        ] {
            assert!(!valid_host(host), "{host:?}");
        }
        // Refused before any connection.
        assert_eq!(post("https://mail.example.com", "/", "", &Auth::Session), Err(HttpError::Other(ERROR_WINHTTP_INVALID_URL)));
    }

    #[test]
    fn server_error_page_is_no_fault() {
        let fault = br#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault/></s:Body></s:Envelope>"#.to_vec();
        assert_eq!(answer(500, fault.clone()), Ok(fault));
        for body in ["", "<html><body>Runtime Error</body></html>"] {
            assert_eq!(answer(500, body.into()), Err(HttpError::Status(500)));
            assert_eq!(answer(200, body.into()), Ok(body.into()));
        }
    }

    #[test]
    fn picks_negotiate_then_ntlm_once_each() {
        let (negotiate, ntlm) = (WINHTTP_AUTH_SCHEME_NEGOTIATE, WINHTTP_AUTH_SCHEME_NTLM);
        let clear = WINHTTP_AUTH_SCHEME_BASIC | WINHTTP_AUTH_SCHEME_DIGEST;
        assert_eq!(next_scheme(clear | ntlm | negotiate, 0), Some(negotiate));
        assert_eq!(next_scheme(clear | ntlm | negotiate, negotiate), Some(ntlm));
        assert_eq!(next_scheme(ntlm, 0), Some(ntlm));
        assert_eq!(next_scheme(negotiate | ntlm, negotiate | ntlm), None);
        assert_eq!(next_scheme(clear, 0), None);
    }
}
