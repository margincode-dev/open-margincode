//! How `av` reaches a daemon on another machine: through the proxy the environment names, and
//! trusting the certificate authorities this computer trusts beside those built into `av`.

use std::net::IpAddr;
use std::sync::{Arc, OnceLock};

use ipnet::IpNet;
use percent_encoding::percent_decode_str;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};
use url::{Host, Url};

/// For an agent that sends requests to `base`. The error names the proxy setting `av` cannot
/// use, never its value.
pub fn builder(base: &str) -> Result<ureq::AgentBuilder, String> {
    let mut builder = ureq::AgentBuilder::new();
    let Ok(url) = Url::parse(base) else {
        return Ok(builder); // the request says what is wrong with it
    };
    if url.scheme() == "https" {
        builder = builder.tls_config(tls_config());
    }
    if let Some((name, value)) = proxy_for(&url, env) {
        builder = builder.proxy(proxy(name, &value)?);
    }
    Ok(builder)
}

/// What a failed request to `base` leaves out of its error: the proxy it went through, and the
/// way out when nobody this computer trusts issued the certificate.
pub fn explain(base: &str, error: &str) -> String {
    let mut more = String::new();
    if let Ok(url) = Url::parse(base)
        && let Some((name, _)) = proxy_for(&url, env)
    {
        more += &format!("; through the proxy in {name}");
    }
    if error.contains("UnknownIssuer") {
        more += "; this computer does not trust who issued that certificate: if your network \
                 inspects HTTPS, set SSL_CERT_FILE to a file with its certificate";
    }
    more
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// The variable that names the proxy for `url`, and its value.
fn proxy_for(url: &Url, var: impl Fn(&str) -> Option<String>) -> Option<(&'static str, String)> {
    let set = |names: &[&'static str]| {
        names.iter().find_map(|name| {
            let value = var(name).filter(|v| !v.trim().is_empty())?;
            Some((*name, value))
        })
    };
    let host = url.host()?;
    if is_this_machine(&host) {
        return None;
    }
    if let Some((_, list)) = set(&["no_proxy", "NO_PROXY"])
        && goes_direct(&host, &list)
    {
        return None;
    }
    match url.scheme() {
        "https" => set(&["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"]),
        "http" => set(&["http_proxy", "HTTP_PROXY", "all_proxy", "ALL_PROXY"]),
        _ => None,
    }
}

fn ip_of(host: &Host<&str>) -> Option<IpAddr> {
    match host {
        Host::Domain(_) => None,
        Host::Ipv4(ip) => Some(IpAddr::V4(*ip)),
        Host::Ipv6(ip) => Some(ip.to_canonical()),
    }
}

fn is_this_machine(host: &Host<&str>) -> bool {
    if let Host::Domain(name) = host {
        let name = name.trim_end_matches('.');
        return name == "localhost" || name.ends_with(".localhost");
    }
    // connecting to 0.0.0.0 or [::] reaches this machine
    ip_of(host).is_some_and(|ip| ip.is_loopback() || ip.is_unspecified())
}

/// Whether the `NO_PROXY` list names `host`: a name covers its subdomains, with or without a dot
/// or `*.` before it.
fn goes_direct(host: &Host<&str>, list: &str) -> bool {
    list.split([',', ' ']).any(|entry| match (entry, host) {
        ("", _) => false,
        ("*", _) => true,
        (_, Host::Domain(name)) => {
            let entry = entry.trim_start_matches(['*', '.']).to_ascii_lowercase();
            let sub = name.strip_suffix(&entry);
            sub.is_some_and(|sub| sub.is_empty() || sub.ends_with('.'))
        }
        _ => ip_of(host).is_some_and(|ip| {
            entry.parse() == Ok(ip) || entry.parse::<IpNet>().is_ok_and(|net| net.contains(&ip))
        }),
    })
}

/// The proxy in `value`, for ureq 2.12, which takes no `https://` proxy, no IPv6 address, no
/// user without a password, and sends a percent-encoded password as it is written.
fn proxy(name: &str, value: &str) -> Result<ureq::Proxy, String> {
    let read = || {
        let mut value = value.trim().to_owned();
        if !value.contains("://") {
            value.insert_str(0, "http://");
        }
        let url = Url::parse(&value).ok()?;
        let host = url
            .host_str()
            .filter(|h| !h.is_empty() && !h.starts_with('['))?;
        // ureq has a SOCKS5 proxy look the host up, which is what the `h` asks for
        let scheme = url.scheme().replace("socks5h", "socks5");
        let mut plain = format!("{scheme}://");
        if !url.username().is_empty() {
            for part in [url.username(), ":", url.password().unwrap_or_default(), "@"] {
                plain += &percent_decode_str(part).decode_utf8_lossy();
            }
        }
        plain += host;
        if let Some(port) = url.port() {
            plain += &format!(":{port}");
        }
        ureq::Proxy::new(plain).ok()
    };
    read().ok_or_else(|| {
        format!(
            "{name} names a proxy av cannot use (its value is not shown): it takes \
             http://HOST:PORT or socks5://HOST:PORT; a host in NO_PROXY is reached without one"
        )
    })
}

fn tls_config() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    let make = || {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let roots = Roots {
            built_in: trusting(
                webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect(),
                &provider,
            )
            .expect("av has built-in roots"),
            computer: OnceLock::new(),
            provider: provider.clone(),
        };
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring has TLS 1.2 and 1.3")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(roots))
            .with_no_client_auth();
        Arc::new(config)
    };
    CONFIG.get_or_init(make).clone()
}

/// rustls's own check of a certificate (issuer, dates, host name) against `roots`; `None` when
/// there are none.
fn trusting(
    roots: RootCertStore,
    provider: &Arc<CryptoProvider>,
) -> Option<Arc<WebPkiServerVerifier>> {
    WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .ok()
}

/// Checks a certificate against the roots built into `av` and, only when none of them issued it,
/// against the computer's (`SSL_CERT_FILE` and `SSL_CERT_DIR`, else the system's store). Both are
/// rustls's own whole check. The computer's are read only then because on macOS that can take
/// hundreds of milliseconds (astral-sh/uv#2362), and every hook is a new `av`.
#[derive(Debug)]
struct Roots {
    built_in: Arc<WebPkiServerVerifier>,
    computer: OnceLock<Option<Arc<WebPkiServerVerifier>>>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Roots {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let check = |roots: &WebPkiServerVerifier| {
            roots.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
        };
        let checked = check(&self.built_in);
        if !matches!(
            checked,
            Err(Error::InvalidCertificate(CertificateError::UnknownIssuer))
        ) {
            return checked;
        }
        let computer = self.computer.get_or_init(|| {
            let mut roots = RootCertStore::empty();
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            trusting(roots, &self.provider)
        });
        computer.as_deref().map_or(checked, check)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.built_in.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.built_in.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.built_in.supported_verify_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The variable whose proxy a request to `url` goes through.
    fn chosen(url: &str, vars: &[(&str, &str)]) -> Option<&'static str> {
        let var = |name: &str| {
            let (_, value) = vars.iter().find(|(n, _)| *n == name)?;
            Some((*value).to_owned())
        };
        proxy_for(&Url::parse(url).unwrap(), var).map(|(name, _)| name)
    }

    #[test]
    fn the_proxy_follows_the_scheme_and_the_lower_case_name_comes_first() {
        let all = [
            ("http_proxy", "p"),
            ("HTTP_PROXY", "p"),
            ("https_proxy", "p"),
            ("HTTPS_PROXY", "p"),
            ("all_proxy", "p"),
            ("ALL_PROXY", "p"),
        ];
        let https = "https://av.example.com";
        let http = "http://av.example.com:7420";
        assert_eq!(chosen(https, &all), Some("https_proxy"));
        assert_eq!(chosen(https, &all[3..]), Some("HTTPS_PROXY"));
        assert_eq!(chosen(https, &all[4..]), Some("all_proxy"));
        assert_eq!(chosen(https, &all[5..]), Some("ALL_PROXY"));
        assert_eq!(chosen(https, &all[..2]), None);
        assert_eq!(chosen(http, &all), Some("http_proxy"));
        assert_eq!(chosen(http, &all[1..]), Some("HTTP_PROXY"));
        assert_eq!(chosen(http, &all[2..]), Some("all_proxy"));
        assert_eq!(
            chosen(https, &[("https_proxy", " "), ("ALL_PROXY", "p")]),
            Some("ALL_PROXY"),
            "a blank one is not set"
        );
        assert_eq!(chosen(https, &[]), None);
    }

    #[test]
    fn this_machine_is_never_reached_through_a_proxy() {
        for host in [
            "localhost",
            "LocalHost.",
            "av.localhost",
            "127.0.0.1",
            "127.9.9.9",
            "127.1",
            "0.0.0.0",
            "[::1]",
            "[::]",
            "[::ffff:127.0.0.1]",
        ] {
            for scheme in ["http", "https"] {
                let url = format!("{scheme}://{host}:7420");
                let vars = [("ALL_PROXY", "p"), ("NO_PROXY", "example.com")];
                assert_eq!(chosen(&url, &vars), None, "{url}");
            }
        }
        for host in ["localhost.example.com", "notlocalhost", "128.0.0.1"] {
            let url = format!("http://{host}:7420");
            let through = chosen(&url, &[("ALL_PROXY", "p")]);
            assert_eq!(through, Some("ALL_PROXY"), "{url}");
        }
    }

    #[test]
    fn no_proxy_names_hosts_domains_addresses_and_ranges() {
        let direct = |host: &str, list: &str| {
            let url = format!("https://{host}");
            chosen(&url, &[("HTTPS_PROXY", "p"), ("NO_PROXY", list)]).is_none()
        };
        for (host, list) in [
            ("av.example.com", "*"),
            ("av.example.com", "av.example.com"),
            ("av.example.com", "other.test, Example.com"),
            ("av.example.com", "other.test .example.com"),
            ("av.example.com", "*.example.com"),
            ("example.com", ".example.com"),
            ("10.1.2.3", "10.1.2.3"),
            ("10.1.2.3", "10.0.0.0/8"),
            ("[fd00::7]", "fd00::/8"),
        ] {
            assert!(direct(host, list), "{host} in {list}");
        }
        for (host, list) in [
            ("av.example.com", ""),
            ("av.example.com", " , ."),
            ("notexample.com", "example.com"),
            ("example.com.evil.test", "example.com"),
            ("11.1.2.3", "10.0.0.0/8"),
            ("10.1.2.3", "2.3"),
        ] {
            assert!(!direct(host, list), "{host} not in {list}");
        }
        assert_eq!(
            chosen(
                "https://av.example.com",
                &[
                    ("ALL_PROXY", "p"),
                    ("no_proxy", "example.com"),
                    ("NO_PROXY", "other.test")
                ]
            ),
            None
        );
    }

    #[test]
    fn a_proxy_is_read_as_curl_reads_it() {
        let same = |given: &str, read: &str| {
            let read = ureq::Proxy::new(read).unwrap();
            assert_eq!(proxy("ALL_PROXY", given).unwrap(), read, "{given}");
        };
        same("proxy.test:3128", "http://proxy.test:3128");
        same(" http://proxy.test/ ", "http://proxy.test:80");
        same(
            "http://ana:p%40s%3As%2F@proxy.test:3128",
            "http://ana:p@s:s/@proxy.test:3128",
        );
        same("http://ana@proxy.test:3128", "http://ana:@proxy.test:3128");
        same("socks5h://proxy.test", "socks5://proxy.test:1080");
    }

    #[test]
    fn a_proxy_av_cannot_use_is_an_error_without_its_value() {
        for value in [
            "https://ana:secret@proxy.test",
            "ftp://ana:secret@proxy.test",
            "http://ana:sec#ret@proxy.test",
            "http://ana:secret@[::1]:3128",
            "http://ana:secret@",
        ] {
            let said = proxy("https_proxy", value).unwrap_err();
            assert!(said.starts_with("https_proxy names a proxy"), "{said}");
            for part in ["ana", "sec", "proxy.test"] {
                assert!(!said.contains(part), "{said}");
            }
        }
    }
}
