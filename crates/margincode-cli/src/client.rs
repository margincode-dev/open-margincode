use std::cell::Cell;
use std::fmt;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::net;

#[derive(Debug)]
pub enum CliError {
    Unreachable {
        url: String,
        detail: String,
    },
    /// `body` is the daemon's whole JSON answer (a stale remote checkpoint's `head_change`).
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    NoTask,
    NoProject,
    Local(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // EPERM, and what Windows says for it: the system refused, the daemon was not asked
            CliError::Unreachable { url, detail }
                if detail.contains("(os error 1)") || detail.contains("(os error 10013)") =>
            {
                write!(
                    f,
                    "cannot reach the Margincode daemon at {url}: a sandbox blocks this command's connections ({detail}). The daemon may well be running. Use av's MCP tools instead (`record`, `get_context`, `search_history`), or allow this command to run outside the sandbox."
                )
            }
            CliError::Unreachable { url, detail } => {
                // another machine's daemon is not started from here: `av up` would start a second,
                // empty memory beside it
                let cure = if crate::local::local_port(url).is_some() {
                    "Start one with `av up` (or `docker compose up -d`), or set AV_URL to point elsewhere."
                } else {
                    "Check this computer's network and try again in a minute: the server may be starting again."
                };
                write!(
                    f,
                    "cannot reach the Margincode daemon at {url} ({detail}). {cure}"
                )
            }
            CliError::Api {
                status, message, ..
            } => write!(f, "{message} (HTTP {status})"),
            CliError::NoTask => write!(
                f,
                "no task here: run `av task start --repo R --title T --goal G`, or pass --task <id> / set AV_TASK"
            ),
            CliError::NoProject => write!(
                f,
                "av has no project for this folder: go to your project's folder and run `av init` there once (a command that takes --repo can name a project instead)"
            ),
            CliError::Local(m) => write!(f, "{m}"),
        }
    }
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Characters of a plain-text error body shown in the message (a proxy's HTML page can be long).
const MAX_PLAIN_ERROR: usize = 300;

pub type Result<T> = std::result::Result<T, CliError>;

const CONNECT: Duration = Duration::from_secs(5);
const OVERALL: Duration = Duration::from_secs(300);

pub struct Client {
    base: String,
    /// The error is a proxy setting `av` cannot use.
    agent: std::result::Result<ureq::Agent, String>,
    overall: Duration,
    token: Option<String>,
    caller: Option<String>,
    warned: Cell<bool>,
    budget: Option<Budget>,
    background: bool,
}

/// How long a hook may wait on the daemon, all its requests together: the sum of each request's
/// own time (connect, send, answer), so local work between requests does not count. After a
/// transport error nothing more is sent.
struct Budget {
    total: Duration,
    spent: Cell<Duration>,
    failed: Cell<bool>,
    /// The daemon did not answer in time (not refused, not an HTTP status).
    timed_out: Cell<bool>,
}

fn overall_timeout() -> Duration {
    std::env::var("AV_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
        .map(Duration::from_secs)
        .unwrap_or(OVERALL)
}

fn agent(
    base: &str,
    connect: Duration,
    overall: Duration,
) -> std::result::Result<ureq::Agent, String> {
    let builder = net::builder(base)?;
    Ok(builder.timeout_connect(connect).timeout(overall).build())
}

/// Whether an I/O failure is a timeout. ureq 2.12 puts the `io::Error` in the source chain of a
/// transport error, and its own deadline surfaces as `TimedOut` (a socket's as `WouldBlock` on
/// unix); a refused connection is `ConnectionRefused`, however long the OS took.
fn is_timeout(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut e = Some(e);
    while let Some(x) = e {
        if let Some(io) = x.downcast_ref::<std::io::Error>() {
            return matches!(
                io.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            );
        }
        e = x.source();
    }
    false
}

/// `AV_CALLER`, the caller credential sent as `X-Av-Caller` (for an extension's
/// `CallerResolver`): unset or blank is none. Its value is never shown, not even when refused.
pub fn caller_from_env() -> Result<Option<String>> {
    let raw = std::env::var_os("AV_CALLER");
    header_value("AV_CALLER", raw.as_deref())
}

/// The bearer token (`--token` or `AV_TOKEN`), checked as `caller_from_env` checks its value.
pub fn token(raw: Option<&str>) -> Result<Option<String>> {
    header_value("AV_TOKEN (or --token)", raw.map(std::ffi::OsStr::new))
}

/// Whether `v` is safe to put in an HTTP header without ureq rejecting it and echoing the line.
pub(crate) fn is_valid_header_value(v: &str) -> bool {
    v.bytes()
        .all(|b| b == b' ' || b == b'\t' || b.is_ascii_graphic())
}

/// A non-empty token loaded from `credentials.json` or returned by `av login`. Refused without
/// echoing the value if empty or not printable ASCII.
pub fn stored_token(raw: &str, source: &str) -> Result<String> {
    let v = raw.trim();
    if !v.is_empty() && is_valid_header_value(v) {
        Ok(v.to_owned())
    } else {
        Err(CliError::Local(format!(
            "{source} is not a valid HTTP header value (printable ASCII only); its value is not shown"
        )))
    }
}

/// A credential for a header, trimmed; blank is none. ureq's own error for an invalid header
/// prints the whole header line, so a value that is not printable ASCII is refused here, by
/// `name` only.
fn header_value(name: &str, raw: Option<&std::ffi::OsStr>) -> Result<Option<String>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    match raw.to_str().map(str::trim) {
        Some("") => Ok(None),
        Some(v) if is_valid_header_value(v) => Ok(Some(v.to_owned())),
        _ => Err(CliError::Local(format!(
            "{name} is not a valid HTTP header value (printable ASCII only); its value is not shown"
        ))),
    }
}

/// Whether version `a` comes before `b`, by their numbers (`0.0.13` before `0.1`); false when
/// either has none.
pub(crate) fn older(a: &str, b: &str) -> bool {
    let numbers = |v: &str| -> Option<Vec<u64>> {
        let release = v.split(['-', '+']).next()?;
        release.split('.').map(|n| n.parse().ok()).collect()
    };
    matches!((numbers(a), numbers(b)), (Some(a), Some(b)) if a < b)
}

impl Client {
    pub fn new(base: &str, token: Option<String>, caller: Option<String>) -> Self {
        let overall = overall_timeout();
        Client {
            base: base.trim_end_matches('/').to_owned(),
            agent: agent(base, CONNECT.min(overall), overall),
            overall,
            token,
            caller,
            warned: Cell::new(false),
            budget: None,
            background: false,
        }
    }

    /// The same daemon for a hook that gives up after `total` of waiting on it.
    pub fn with_budget(&self, total: Duration) -> Client {
        Client {
            base: self.base.clone(),
            agent: agent(&self.base, CONNECT, OVERALL),
            overall: self.overall,
            token: self.token.clone(),
            caller: self.caller.clone(),
            warned: Cell::new(self.warned.get()),
            budget: Some(Budget {
                total,
                spent: Cell::new(Duration::ZERO),
                failed: Cell::new(false),
                timed_out: Cell::new(false),
            }),
            background: self.background,
        }
    }

    /// The same daemon for looks that no person waits for: they neither wake a sleeping workspace
    /// nor keep one awake, and warn of nothing.
    pub fn in_background(&self) -> Client {
        Client {
            base: self.base.clone(),
            agent: agent(&self.base, CONNECT.min(self.overall), self.overall),
            overall: self.overall,
            token: self.token.clone(),
            caller: self.caller.clone(),
            warned: Cell::new(true),
            budget: None,
            background: true,
        }
    }

    /// The same daemon, asked with another key.
    pub fn with_token(&self, token: Option<String>) -> Client {
        Client {
            token,
            ..self.with_budget(self.budget_left().unwrap_or_default())
        }
    }

    /// Remaining time in this hook's budget, or `None` outside a budgeted hook.
    pub fn budget_left(&self) -> Option<Duration> {
        let b = self.budget.as_ref()?;
        Some(b.total.saturating_sub(b.spent.get()))
    }

    /// Counts local waiting (such as a remote checkout lock) against the hook's budget.
    pub fn charge_budget(&self, elapsed: Duration) {
        if let Some(b) = &self.budget {
            b.spent.set(b.spent.get() + elapsed);
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// Gives the next requests the whole budget again (a poll after a deliberate wait), unless a
    /// request already failed.
    pub fn restart_budget(&self) {
        if let Some(b) = &self.budget {
            b.spent.set(Duration::ZERO);
        }
    }

    /// Sends nothing more, as after a failed request.
    pub fn give_up(&self) {
        if let Some(b) = &self.budget {
            b.failed.set(true);
        }
    }

    /// The error every request of this hook gets once it has given up, or when its budget is 0
    /// (it asks nothing), so a hook can skip the local work that would lead to one.
    pub fn given_up(&self) -> Option<CliError> {
        let b = self.budget.as_ref()?;
        let detail = if b.failed.get() {
            "skipped: it did not answer a moment ago"
        } else if b.total.is_zero() {
            "skipped: the hook's budget is 0 s"
        } else {
            return None;
        };
        Some(CliError::Unreachable {
            url: self.base.clone(),
            detail: detail.into(),
        })
    }

    /// Whether this hook gave up because the daemon did not answer within its budget.
    pub fn timed_out(&self) -> bool {
        self.budget.as_ref().is_some_and(|b| b.timed_out.get())
    }

    fn unreachable(&self, detail: String) -> CliError {
        CliError::Unreachable {
            url: self.base.clone(),
            detail,
        }
    }

    fn transport_failed(&self, timed_out: bool) {
        if let Some(b) = &self.budget {
            b.failed.set(true);
            if timed_out {
                b.timed_out.set(true);
            }
        }
    }

    /// Runs one request, counting its time against the budget.
    fn timed<T>(&self, send: impl FnOnce() -> Result<T>) -> Result<T> {
        let started = Instant::now();
        let res = send();
        if let Some(b) = &self.budget {
            b.spent.set(b.spent.get() + started.elapsed());
        }
        res
    }

    /// Without a budget `cap` bounds the request (default `OVERALL`); with one the request gets
    /// what is left of it, whatever `cap` says.
    fn request(&self, method: &str, path: &str, cap: Option<Duration>) -> Result<ureq::Request> {
        let url = format!("{}{path}", self.base);
        let req = match &self.budget {
            None => self
                .agent
                .as_ref()
                .map_err(|e| self.unreachable(e.clone()))?
                .request(method, &url)
                .timeout(cap.unwrap_or(self.overall)),
            Some(b) => {
                if let Some(e) = self.given_up() {
                    return Err(e);
                }
                let left = b.total.saturating_sub(b.spent.get());
                if left.is_zero() {
                    self.transport_failed(true);
                    return Err(CliError::Unreachable {
                        url: self.base.clone(),
                        detail: format!("no answer within the hook's {} s", b.total.as_secs()),
                    });
                }
                // in ureq 2.12 the agent's connect timeout replaces the request's deadline while
                // connecting (`stream.rs`, `connect_deadline`)
                agent(&self.base, CONNECT.min(left), OVERALL)
                    .map_err(|e| self.unreachable(e))?
                    .request(method, &url)
                    .timeout(left)
            }
        };
        self.authed(req)
    }

    /// A request with no overall limit: each read or write waits at most `AV_TIMEOUT_SECS`
    /// (default `OVERALL`), so a long body that keeps moving is never cut off. A hook's budget
    /// still bounds the whole request.
    fn idle_request(&self, method: &str, path: &str) -> Result<ureq::Request> {
        if self.budget.is_some() {
            return self.request(method, path, None);
        }
        let idle = net::builder(&self.base)
            .map_err(|e| self.unreachable(e))?
            .timeout_connect(CONNECT.min(self.overall))
            .timeout_read(self.overall)
            .timeout_write(self.overall)
            .build();
        self.authed(idle.request(method, &format!("{}{path}", self.base)))
    }

    /// `req` with the token and the caller credential.
    /// Every request says it comes from `av` (`X-Av-Client`): the daemon stores records written
    /// through it with source `cli` (or `hook`, for the Stop hook's draft). A claim, not proof.
    fn authed(&self, req: ureq::Request) -> Result<ureq::Request> {
        let mut req = req.set("X-Av-Client", "cli");
        if self.background {
            req = req.set("X-Av-Background", "1");
        }
        let req = match &self.token {
            Some(t) => {
                if !is_valid_header_value(t) {
                    return Err(CliError::Local(
                        "the token is not a valid HTTP header value (printable ASCII only); its value is not shown".into(),
                    ));
                }
                req.set("Authorization", &format!("Bearer {t}"))
            }
            None => req,
        };
        Ok(match &self.caller {
            Some(c) => {
                if !is_valid_header_value(c) {
                    return Err(CliError::Local(
                        "AV_CALLER is not a valid HTTP header value (printable ASCII only); its value is not shown".into(),
                    ));
                }
                req.set("X-Av-Caller", c)
            }
            None => req,
        })
    }

    /// A response body; a failure while reading it fails the budget as a transport error does.
    fn read_body(&self, resp: ureq::Response) -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let res = std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes);
        if let Err(e) = &res {
            self.transport_failed(is_timeout(e));
        }
        res.map(|_| bytes)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value> {
        self.post_as(path, body, None)
    }

    /// The daemon refuses it once the task has been claimed again.
    pub fn post_as(&self, path: &str, body: &Value, generation: Option<i64>) -> Result<Value> {
        self.timed(|| {
            let mut req = self.request("POST", path, None)?;
            if let Some(g) = generation {
                req = req.set("x-av-generation", &g.to_string());
            }
            self.finish(path, req.send_json(body))
        })
    }

    /// Asks the daemon to name the owner in the `.av-task` it hands out (`X-Av-Name-Owner`).
    pub fn post_naming_owner(&self, path: &str, body: &Value) -> Result<Value> {
        self.timed(|| {
            let req = self.request("POST", path, None)?;
            self.finish(path, req.set("x-av-name-owner", "1").send_json(body))
        })
    }

    pub fn delete(&self, path: &str) -> Result<Value> {
        self.timed(|| {
            let req = self.request("DELETE", path, None)?;
            self.finish(path, req.call())
        })
    }

    pub fn delete_with(&self, path: &str, body: &Value) -> Result<Value> {
        self.timed(|| {
            let req = self.request("DELETE", path, None)?;
            self.finish(path, req.send_json(body))
        })
    }

    pub fn put(&self, path: &str, body: &Value) -> Result<Value> {
        self.timed(|| {
            let req = self.request("PUT", path, None)?;
            self.finish(path, req.send_json(body))
        })
    }

    pub fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value> {
        self.timed(|| {
            let mut req = self.request("GET", path, None)?;
            for (k, v) in query {
                req = req.query(k, v);
            }
            self.finish(path, req.call())
        })
    }

    /// The version the daemon states on `/healthz`, empty when it states none; `None` when it does
    /// not answer.
    pub fn running_version(&self) -> Option<String> {
        let ask = || {
            let req = self.request("GET", "/healthz", Some(Duration::from_secs(2)))?;
            let resp = req.call().map_err(|e| CliError::Local(e.to_string()))?;
            Ok(resp.header("x-av-version").unwrap_or_default().to_owned())
        };
        self.timed(ask).ok()
    }

    /// `get` of a plain-text body (e.g. `/healthz`), with a short timeout.
    pub fn get_text(&self, path: &str) -> Result<String> {
        self.timed(|| {
            let req = self.request("GET", path, Some(Duration::from_secs(2)))?;
            match req.call() {
                Ok(resp) => self
                    .read_body(resp)
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .map_err(|e| CliError::Local(format!("reading {path}: {e}"))),
                other => self.finish(path, other).map(|_| String::new()),
            }
        })
    }

    /// `post_as` with a raw body (a remote checkpoint's patch) and query parameters.
    pub fn post_bytes(
        &self,
        path: &str,
        query: &[(&str, &str)],
        body: &[u8],
        generation: Option<i64>,
    ) -> Result<Value> {
        self.timed(|| {
            let mut req = self.request("POST", path, None)?;
            for (k, v) in query {
                req = req.query(k, v);
            }
            if let Some(g) = generation {
                req = req.set("x-av-generation", &g.to_string());
            }
            let req = req.set("content-type", "text/x-diff");
            self.finish(path, req.send_bytes(body))
        })
    }

    /// Posts the file at `from` (`size` bytes) without reading it into memory.
    pub fn post_file(
        &self,
        path: &str,
        query: &[(&str, &str)],
        from: &std::path::Path,
        size: u64,
    ) -> Result<Value> {
        let file = std::fs::File::open(from)
            .map_err(|e| CliError::Local(format!("cannot read what to send: {e}")))?;
        self.timed(|| {
            let mut req = self.idle_request("POST", path)?;
            for (k, v) in query {
                req = req.query(k, v);
            }
            let req = req
                .set("content-type", "application/octet-stream")
                .set("content-length", &size.to_string());
            self.finish(path, req.send(file))
        })
    }

    pub fn get_bytes_with(
        &self,
        path: &str,
        query: &[(&str, &str)],
        want: &[&str],
    ) -> Result<(Vec<u8>, Vec<Option<String>>)> {
        self.timed(|| {
            let mut req = self.request("GET", path, None)?;
            for (k, v) in query {
                req = req.query(k, v);
            }
            match req.call() {
                Ok(resp) => {
                    self.check_version(&resp);
                    let headers = want
                        .iter()
                        .map(|h| resp.header(h).map(str::to_owned))
                        .collect();
                    let bytes = self
                        .read_body(resp)
                        .map_err(|e| CliError::Local(format!("reading {path}: {e}")))?;
                    Ok((bytes, headers))
                }
                other => self.finish(path, other).map(|_| (Vec::new(), Vec::new())),
            }
        })
    }

    pub fn get_bytes(&self, path: &str, query: &[(&str, &str)]) -> Result<Vec<u8>> {
        self.timed(|| {
            let mut req = self.request("GET", path, None)?;
            for (k, v) in query {
                req = req.query(k, v);
            }
            match req.call() {
                Ok(resp) => self
                    .read_body(resp)
                    .map_err(|e| CliError::Local(format!("reading {path}: {e}"))),
                other => self.finish(path, other).map(|_| Vec::new()),
            }
        })
    }

    /// `get` whose body is copied to `out` as it arrives; it fails only when the daemon falls
    /// silent for `AV_TIMEOUT_SECS`, however long the whole answer takes.
    pub fn get_to(&self, path: &str, out: &mut dyn std::io::Write) -> Result<()> {
        self.timed(|| {
            let req = self.idle_request("GET", path)?;
            match req.call() {
                Ok(resp) => {
                    self.check_version(&resp);
                    std::io::copy(&mut resp.into_reader(), out)
                        .map(|_| ())
                        .map_err(|e| {
                            CliError::Local(if is_timeout(&e) {
                                format!(
                                    "copying {path}: the daemon sent nothing for {} s; set AV_TIMEOUT_SECS to wait longer",
                                    self.overall.as_secs()
                                )
                            } else {
                                format!("copying {path}: {e}")
                            })
                        })
                }
                other => self.finish(path, other).map(|_| ()),
            }
        })
    }

    /// Only for a daemon on this machine: a server elsewhere is not the user's to update.
    fn check_version(&self, resp: &ureq::Response) {
        if let Some(v) = resp.header("x-av-version")
            && v != VERSION
            && crate::local::local_port(&self.base).is_some()
            && !self.warned.replace(true)
        {
            eprintln!(
                "av: warning: the daemon at {} is version {v} but this av is {VERSION}; some commands may not work until they match: {}",
                self.base,
                if older(v, VERSION) {
                    "run `av up` to restart it as this version"
                } else {
                    "update av"
                }
            );
        }
    }

    fn finish(
        &self,
        path: &str,
        res: std::result::Result<ureq::Response, ureq::Error>,
    ) -> Result<Value> {
        match &res {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => self.check_version(resp),
            Err(_) => {}
        }
        match res {
            Ok(resp) => self
                .read_body(resp)
                .map_err(|e| e.to_string())
                .and_then(|b| {
                    if b.is_empty() {
                        Ok(Value::Null)
                    } else {
                        serde_json::from_slice(&b).map_err(|e| e.to_string())
                    }
                })
                .map_err(|e| CliError::Local(format!("bad response from daemon: {e}"))),
            Err(ureq::Error::Status(status, resp)) => {
                let daemon = resp.header("x-av-version").map(str::to_owned);
                // axum answers a path or body it cannot parse in plain text, which says what is wrong.
                let text = self
                    .read_body(resp)
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default();
                let body = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
                let plain = text.trim();
                let plain = (body.is_null() && !plain.is_empty())
                    .then(|| plain.chars().take(MAX_PLAIN_ERROR).collect::<String>());
                let message = body["error"].as_str().map(str::to_owned);
                // A 404 the daemon's own handlers send carries an `error`; a bare one means the
                // route does not exist there, and every route this av calls exists in this av.
                let message = match (message, status) {
                    (Some(m), _) => m,
                    (None, 404) => {
                        let theirs = daemon
                            .map(|v| format!("version {v}"))
                            .unwrap_or_else(|| "an unknown version".to_owned());
                        format!(
                            "the daemon at {} does not serve {path}: it is probably older than this av (daemon {theirs}, av {VERSION}); {}",
                            self.base,
                            // a server elsewhere is not the user's to update
                            if crate::local::local_port(&self.base).is_some() {
                                "update the daemon"
                            } else {
                                "it comes there with that server's next update"
                            }
                        )
                    }
                    (None, _) => plain.unwrap_or_else(|| "request failed".to_owned()),
                };
                Err(CliError::Api {
                    status,
                    message,
                    body,
                })
            }
            Err(ureq::Error::Transport(t)) => {
                let timed_out = is_timeout(&t);
                self.transport_failed(timed_out);
                let mut detail = if timed_out {
                    format!("timed out ({t})")
                } else {
                    t.to_string()
                };
                detail += &net::explain(&self.base, &detail);
                for secret in [self.token.as_deref(), self.caller.as_deref()]
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                {
                    if detail.contains(secret) {
                        detail = detail.replace(secret, "[redacted]");
                    }
                }
                Err(CliError::Unreachable {
                    url: self.base.clone(),
                    detail,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_daemon_of_this_machine_is_to_be_started_here() {
        let said = |url: &str| {
            let (url, detail) = (url.to_owned(), "Connection refused".to_owned());
            CliError::Unreachable { url, detail }.to_string()
        };
        assert!(said("http://127.0.0.1:7420").contains("`av up`"));
        let hosted = said("https://av.example.com/o/lamps");
        assert!(!hosted.contains("av up"), "{hosted}");
        assert!(hosted.contains("try again in a minute"), "{hosted}");
    }

    #[test]
    fn a_connection_a_sandbox_blocks_is_not_a_daemon_to_start() {
        let said = |detail: &str| {
            let url = "http://127.0.0.1:7420".to_owned();
            let detail = detail.to_owned();
            CliError::Unreachable { url, detail }.to_string()
        };
        // what Codex 0.180.0's sandbox gives on Linux
        let blocked = said("Connect error: Operation not permitted (os error 1)");
        assert!(
            blocked.contains("a sandbox blocks") && blocked.contains("`record`"),
            "{blocked}"
        );
        assert!(!blocked.contains("av up"), "{blocked}");
        let refused = said("Connect error: Connection refused (os error 111)");
        assert!(refused.contains("Start one with `av up`"), "{refused}");
    }
}
