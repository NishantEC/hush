//! ALL of Hush's network code lives in this file. The rules, which the code below enforces:
//!
//! 1. Network only on an explicit user click (refresh the model list, download a model).
//!    Nothing here runs at launch, on a timer, or in the background.
//! 2. GET only, over https, to the model directory's host only (`MODELS_BASE_URL`).
//!    Redirects to any other host are refused. (http is allowed for localhost, for tests.)
//! 3. No telemetry: no identifiers, no cookies, no cache, nothing sent but the GET itself.
//! 4. "Never go online" (`State::never_online`) makes every request fail before a socket is
//!    opened, even if a UI path forgets to hide its button.
//! 5. Downloaded files are only ever handed to `models::install_into`, which checks sha256.
//!
//! Uses NSURLSession through objc2-foundation; no HTTP crate.
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_foundation::*;
use std::sync::{Arc, Mutex};

/// Where the model directory lives. Packs and the index are fetched from under this URL.
/// TODO(owner): replace with the real site URL once there is a domain. Until then every
/// request fails with a friendly "could not reach" message. For development, set the
/// `VEIL_MODELS_URL` environment variable (for example `http://127.0.0.1:8000`).
pub const MODELS_BASE_URL: &str = "https://hush.example";

pub fn base_url() -> String {
    std::env::var("VEIL_MODELS_URL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| MODELS_BASE_URL.to_string())
}

/// "scheme", "host:port" (lowercase) of an absolute URL, or None if it is not a plain one.
fn split(url: &str) -> Option<(&str, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    if auth.is_empty() || auth.contains('@') || auth.contains(' ') {
        return None;
    }
    Some((scheme, auth.to_ascii_lowercase()))
}

fn is_local(authority: &str) -> bool {
    let host = authority.rsplit_once(':').filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit())).map_or(authority, |(h, _)| h);
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// The gate every request goes through. Err carries a message fit to show the user.
pub fn check_request(url: &str, base: &str, never_online: bool) -> Result<(), String> {
    if never_online {
        return Err("“Never go online” is on. Turn it off in Models to download.".into());
    }
    let (Some((scheme, host)), Some((_, base_host))) = (split(url), split(base)) else {
        return Err("That address is not valid.".into());
    };
    if host != base_host {
        return Err(format!("Hush only talks to {base_host}, so it won't fetch from {host}."));
    }
    if scheme != "https" && !(scheme == "http" && is_local(&host)) {
        return Err("Hush only downloads over https.".into());
    }
    Ok(())
}

/// Open the directory's website in the default browser. Subject to "Never go online" too,
/// although the request is made by the browser, not by Hush.
pub fn open_models_page(never_online: bool) -> Result<(), String> {
    let url = base_url();
    check_request(&url, &url, never_online)?;
    let u = NSURL::URLWithString(&NSString::from_str(&url)).ok_or("That address is not valid.")?;
    objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&u);
    Ok(())
}

struct GuardIvars {
    base: String,
}

define_class!(
    /// Refuses redirects that leave the directory host.
    #[unsafe(super(NSObject))]
    #[ivars = GuardIvars]
    #[name = "HushRedirectGuard"]
    struct RedirectGuard;

    unsafe impl NSObjectProtocol for RedirectGuard {}
    unsafe impl NSURLSessionDelegate for RedirectGuard {}
    unsafe impl NSURLSessionTaskDelegate for RedirectGuard {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirect(&self, _s: &NSURLSession, _t: &NSURLSessionTask, _r: &NSHTTPURLResponse, req: &NSURLRequest, done: &block2::DynBlock<dyn Fn(*mut NSURLRequest)>) {
            let ok = req.URL().and_then(|u| u.absoluteString()).is_some_and(|u| check_request(&u.to_string(), &self.ivars().base, false).is_ok());
            let next: *mut NSURLRequest = if ok { req as *const NSURLRequest as *mut NSURLRequest } else { std::ptr::null_mut() };
            done.call((next,));
        }
    }
);

impl RedirectGuard {
    fn new(base: &str) -> Retained<Self> {
        let this = Self::alloc().set_ivars(GuardIvars { base: base.to_string() });
        unsafe { msg_send![super(this), init] }
    }
}

type Slot = Arc<Mutex<Option<Result<Vec<u8>, String>>>>;

/// One GET in flight. Poll it from a timer; drop or `cancel` to stop it.
pub struct Transfer {
    slot: Slot,
    task: Retained<NSURLSessionDataTask>,
    session: Retained<NSURLSession>,
    _guard: Retained<RedirectGuard>,
}

impl Transfer {
    /// (bytes so far, total if the server said).
    pub fn progress(&self) -> (u64, Option<u64>) {
        let got = self.task.countOfBytesReceived().max(0) as u64;
        let total = self.task.countOfBytesExpectedToReceive();
        (got, (total > 0).then_some(total as u64))
    }

    /// The finished body (or an error message) once, then None.
    pub fn poll(&self) -> Option<Result<Vec<u8>, String>> {
        self.slot.lock().unwrap().take()
    }

    pub fn cancel(&self) {
        self.task.cancel();
        self.session.invalidateAndCancel();
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.session.invalidateAndCancel();
    }
}

/// Start a GET of `url` (absolute) against the real directory.
pub fn start(url: &str, never_online: bool) -> Result<Transfer, String> {
    start_in(url, &base_url(), never_online)
}

pub fn start_in(url: &str, base: &str, never_online: bool) -> Result<Transfer, String> {
    check_request(url, base, never_online)?;
    let nsurl = NSURL::URLWithString(&NSString::from_str(url)).ok_or("That address is not valid.")?;
    let req = NSMutableURLRequest::requestWithURL(&nsurl);
    req.setHTTPMethod(&NSString::from_str("GET"));
    req.setTimeoutInterval(30.0);
    req.setHTTPShouldHandleCookies(false);
    let cfg = NSURLSessionConfiguration::ephemeralSessionConfiguration(); // no cookies, no disk cache
    cfg.setTimeoutIntervalForResource(900.0);
    let guard = RedirectGuard::new(base);
    let session = unsafe {
        NSURLSession::sessionWithConfiguration_delegate_delegateQueue(&cfg, Some(ProtocolObject::from_ref(&*guard)), None)
    };
    let slot: Slot = Arc::new(Mutex::new(None));
    let out = slot.clone();
    let block = RcBlock::new(move |data: *mut NSData, resp: *mut NSURLResponse, err: *mut NSError| {
        let result = if !err.is_null() {
            let msg = unsafe { &*err }.localizedDescription().to_string();
            Err(format!("Could not reach the model directory ({msg})."))
        } else if resp.is_null() || data.is_null() {
            Err("The model directory sent nothing back.".to_string())
        } else {
            let status: isize = unsafe { msg_send![&*resp, statusCode] };
            if status == 200 {
                Ok(unsafe { &*data }.to_vec())
            } else {
                Err(format!("The model directory answered with an error (HTTP {status})."))
            }
        };
        *out.lock().unwrap() = Some(result);
    });
    let task = unsafe { session.dataTaskWithRequest_completionHandler(&req, &block) };
    task.resume();
    Ok(Transfer { slot, task, session, _guard: guard })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    const BASE: &str = "https://models.example.test";

    #[test]
    fn never_go_online_blocks_everything() {
        assert!(check_request("https://models.example.test/models/index.json", BASE, false).is_ok());
        let e = check_request("https://models.example.test/models/index.json", BASE, true).unwrap_err();
        assert!(e.contains("Never go online"));
        // and at the entry point, before any session exists
        assert!(start_in("https://models.example.test/x", BASE, true).err().unwrap().contains("Never go online"));
    }

    #[test]
    fn only_the_directory_host_over_https() {
        assert!(check_request("https://evil.test/x", BASE, false).is_err());
        assert!(check_request("https://models.example.test.evil.test/x", BASE, false).is_err());
        assert!(check_request("https://user@models.example.test/x", BASE, false).is_err());
        assert!(check_request("http://models.example.test/x", BASE, false).is_err());
        assert!(check_request("ftp://models.example.test/x", BASE, false).is_err());
        assert!(check_request("https://MODELS.example.test/x", BASE, false).is_ok());
        assert!(check_request("http://127.0.0.1:8000/a", "http://127.0.0.1:8000", false).is_ok());
        assert!(check_request("http://127.0.0.1:9000/a", "http://127.0.0.1:8000", false).is_err());
        assert!(check_request("http://models.example.test/a", "http://models.example.test", false).is_err());
    }

    /// Real NSURLSession against a throwaway localhost server: GET works, and a redirect off-host is refused.
    #[test]
    fn get_over_localhost_and_offhost_redirect_refused() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in l.incoming().flatten().take(2) {
                let mut s = s;
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                assert!(req.starts_with("GET "), "{req}");
                let resp = if req.contains("/hello") {
                    "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello".to_string()
                } else {
                    "HTTP/1.1 302 Found\r\nLocation: http://example.invalid/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                };
                let _ = s.write_all(resp.as_bytes());
            }
        });
        let base = format!("http://127.0.0.1:{port}");
        let wait = |t: &Transfer| {
            for _ in 0..200 {
                if let Some(r) = t.poll() {
                    return r;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err("timeout".into())
        };
        let t = start_in(&format!("{base}/hello"), &base, false).unwrap();
        assert_eq!(wait(&t).unwrap(), b"hello");
        let t = start_in(&format!("{base}/away"), &base, false).unwrap();
        assert!(wait(&t).is_err(), "off-host redirect must not be followed");
    }
}
