//! `av` and a daemon on another machine: the proxy between them and the certificate it shows.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;

use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, PKCS_ED25519};

use super::*;

/// No name server knows it, so only a proxy gets a request there.
const HOST: &str = "daemon.example.test";

type Seen = Arc<Mutex<Vec<String>>>;

/// A certificate authority no computer trusts, and the file that names it.
struct Authority {
    issuer: Issuer<'static, KeyPair>,
    dir: TempDir,
}

impl Authority {
    fn new(name: &str) -> Authority {
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.distinguished_name.push(DnType::CommonName, name);
        let key = KeyPair::generate_for(&PKCS_ED25519).unwrap();
        let dir = TempDir::new().unwrap();
        let pem = params.self_signed(&key).unwrap().pem();
        std::fs::write(dir.path().join("ca.pem"), pem).unwrap();
        Authority {
            issuer: Issuer::new(params, key),
            dir,
        }
    }

    fn file(&self) -> String {
        self.dir.path().join("ca.pem").to_str().unwrap().to_owned()
    }

    /// A daemon on https with a certificate for `name`, valid until the end of `until`: its port
    /// and the requests it got.
    fn daemon(&self, name: &str, until: i32) -> (u16, Seen) {
        let mut params = CertificateParams::new(vec![name.to_owned()]).unwrap();
        params.not_after = rcgen::date_time_ymd(until, 12, 31);
        let key = KeyPair::generate_for(&PKCS_ED25519).unwrap();
        let cert = params.signed_by(&key, &self.issuer).unwrap();
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.der().clone()], key.into())
            .unwrap();
        let config = Arc::new(config);
        serve(move |conn, seen| {
            let tls = rustls::ServerConnection::new(config.clone()).unwrap();
            let mut conn = rustls::StreamOwned::new(tls, conn);
            let head = read_head(&mut conn);
            if !head.is_empty() {
                seen.lock().unwrap().push(head);
                let _ = conn.write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n[]",
                );
            }
        })
    }
}

fn serve(answer: impl Fn(TcpStream, &Seen) + Send + Sync + 'static) -> (u16, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Seen::default();
    let (log, answer) = (seen.clone(), Arc::new(answer));
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let (log, answer) = (log.clone(), answer.clone());
            std::thread::spawn(move || answer(conn, &log));
        }
    });
    (port, seen)
}

/// The request line and headers; empty when the client left before sending them.
fn read_head(conn: &mut impl Read) -> String {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        match conn.read(&mut byte) {
            Ok(1) => head.push(byte[0]),
            _ => return String::new(),
        }
    }
    String::from_utf8(head).unwrap()
}

pub(super) fn tunnel(client: TcpStream, to: u16) {
    let server = TcpStream::connect(("127.0.0.1", to)).unwrap();
    let copy = |mut from: TcpStream, mut to: TcpStream| {
        let _ = std::io::copy(&mut from, &mut to);
        let _ = to.shutdown(std::net::Shutdown::Write);
    };
    let (c, s) = (client.try_clone().unwrap(), server.try_clone().unwrap());
    std::thread::spawn(move || copy(s, c));
    copy(client, server);
}

/// An HTTP proxy that opens every tunnel to the port `to`, whatever host was asked for.
fn http_proxy(to: u16) -> (u16, Seen) {
    serve(move |mut conn, seen| {
        seen.lock().unwrap().push(read_head(&mut conn));
        conn.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        tunnel(conn, to);
    })
}

/// The same as a SOCKS5 proxy (RFC 1928, no sign-in); it keeps the host names asked for.
fn socks_proxy(to: u16) -> (u16, Seen) {
    serve(move |mut conn, seen| {
        let mut head = [0; 2];
        conn.read_exact(&mut head).unwrap();
        conn.read_exact(&mut vec![0; head[1].into()]).unwrap();
        conn.write_all(&[5, 0]).unwrap();
        let mut request = [0; 5];
        conn.read_exact(&mut request).unwrap();
        assert_eq!(request[3], 3, "a host name: the proxy looks it up, not av");
        let mut host = vec![0; request[4].into()];
        conn.read_exact(&mut host).unwrap();
        conn.read_exact(&mut [0; 2]).unwrap();
        seen.lock().unwrap().push(String::from_utf8(host).unwrap());
        conn.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
        tunnel(conn, to);
    })
}

/// `av` with `env` as its only proxy and certificate settings.
fn av_through(env: &[(&str, &str)], url: &str, args: &[&str]) -> Output {
    let scratch = TempDir::new().unwrap();
    let mut cmd = av_command(url, scratch.path());
    for name in ["http_proxy", "https_proxy", "all_proxy", "no_proxy"] {
        cmd.env_remove(name).env_remove(name.to_uppercase());
    }
    cmd.env_remove("SSL_CERT_FILE").env_remove("SSL_CERT_DIR");
    cmd.envs(env.iter().copied()).args(args).output().unwrap()
}

#[test]
fn a_daemon_behind_a_proxy_with_a_certificate_the_computer_trusts_is_reached() {
    let ca = Authority::new("the network's");
    let (daemon, requests) = ca.daemon(HOST, 4000);
    let (port, asked) = http_proxy(daemon);
    let proxy = format!("http://ana:p%40ss@127.0.0.1:{port}/");
    let env = [
        ("HTTPS_PROXY", proxy.as_str()),
        ("SSL_CERT_FILE", &ca.file()),
    ];
    let url = format!("https://{HOST}");

    let got = ok(av_through(&env, &url, &["repo", "list"]));
    assert!(got.contains("no repos"), "{got}");
    // `av export` reads its answer without an overall limit, on an agent of its own
    av_through(&env, &url, &["export", "--repo", "demo"]);

    let requests = requests.lock().unwrap();
    assert!(requests[0].contains("/v1/repos "), "{requests:?}");
    assert!(requests[1].contains("/export "), "{requests:?}");
    for ask in asked.lock().unwrap().iter() {
        assert!(ask.starts_with(&format!("CONNECT {HOST}:443 ")), "{ask}");
        // "ana:p@ss"
        assert!(ask.contains("YW5hOnBAc3M="), "{ask}");
    }
}

#[test]
fn a_socks_proxy_is_asked_for_the_host_by_name() {
    let ca = Authority::new("the network's");
    let (daemon, requests) = ca.daemon(HOST, 4000);
    let (port, asked) = socks_proxy(daemon);
    let proxy = format!("socks5h://127.0.0.1:{port}");
    let env = [("ALL_PROXY", proxy.as_str()), ("SSL_CERT_FILE", &ca.file())];
    ok(av_through(
        &env,
        &format!("https://{HOST}"),
        &["repo", "list"],
    ));
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert_eq!(*asked.lock().unwrap(), [HOST]);
}

#[test]
fn a_certificate_that_does_not_hold_is_refused_before_anything_is_sent() {
    let ca = Authority::new("the network's");
    let stranger = Authority::new("a stranger's");
    let refused = |name: &str, until: i32, trusted: &str| {
        let (daemon, requests) = ca.daemon(name, until);
        let (port, _) = http_proxy(daemon);
        let proxy = format!("http://ana:p%40ss@127.0.0.1:{port}");
        let env = [
            ("HTTPS_PROXY", proxy.as_str()),
            ("SSL_CERT_FILE", trusted),
            ("AV_TOKEN", "fake-token"),
        ];
        let o = av_through(&env, &format!("https://{HOST}"), &["repo", "list"]);
        assert!(!o.status.success());
        assert!(requests.lock().unwrap().is_empty(), "nothing was sent");
        let said = err(&o);
        for secret in ["ana", "p@ss", "p%40ss", "fake-token"] {
            assert!(!said.contains(secret), "{said}");
        }
        assert!(said.contains("through the proxy in HTTPS_PROXY"), "{said}");
        said
    };
    let said = refused(HOST, 4000, &stranger.file());
    assert!(said.contains("UnknownIssuer"), "{said}");
    assert!(said.contains("SSL_CERT_FILE"), "the way out: {said}");
    let said = refused("other.example.test", 4000, &ca.file());
    assert!(said.contains("not valid for name"), "{said}");
    let said = refused(HOST, 2020, &ca.file());
    assert!(said.contains("expired"), "{said}");
}

#[test]
fn a_daemon_on_this_machine_is_never_asked_through_a_proxy() {
    let ca = Authority::new("the network's");
    let (daemon, requests) = ca.daemon("localhost", 4000);
    let (port, asked) = http_proxy(daemon);
    let proxy = format!("http://127.0.0.1:{port}");
    let env = [
        ("HTTPS_PROXY", proxy.as_str()),
        ("HTTP_PROXY", &proxy),
        ("ALL_PROXY", &proxy),
        ("SSL_CERT_FILE", &ca.file()),
    ];
    let url = format!("https://localhost:{daemon}");
    ok(av_through(&env, &url, &["repo", "list"]));
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn a_proxy_av_cannot_use_is_named_without_its_value() {
    let env = [("HTTPS_PROXY", "https://ana:secret@proxy.example.test:8443")];
    let o = av_through(&env, &format!("https://{HOST}"), &["repo", "list"]);
    assert!(!o.status.success());
    let said = err(&o);
    assert!(
        said.contains("HTTPS_PROXY names a proxy av cannot use"),
        "{said}"
    );
    assert!(
        !said.contains("secret") && !said.contains("proxy.example.test"),
        "{said}"
    );
}
