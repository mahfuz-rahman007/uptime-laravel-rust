use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;

use laravel::http::client::reqwest::Url;
use laravel::http::client::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use laravel::http::client::reqwest::redirect::Policy;
use laravel::http::client::{Client, Response};
use laravel::prelude::*;
use laravel::stream::TryStreamExt;
use laravel::task;

const MAX_REDIRECTS: usize = 5;

/// Sends requests to user-supplied URLs, and only ever connects to public addresses.
pub struct SiteClient {
    http: Client,
}

impl SiteClient {
    pub fn new() -> Self {
        Self {
            http: Client::new()
                .timeout(10.seconds())
                .user_agent("uptime-wall")
                .configure_transport(|transport| {
                    transport
                        // A proxy would resolve hosts itself and skip the resolver below...
                        .no_proxy()
                        .dns_resolver(Arc::new(PublicResolver))
                        .redirect(Policy::custom(|attempt| {
                            if attempt.previous().len() > MAX_REDIRECTS {
                                attempt.error("too many redirects")
                            } else if is_allowed(attempt.url()) {
                                attempt.follow()
                            } else {
                                attempt.error("redirected to a URL that isn't allowed")
                            }
                        }))
                }),
        }
    }

    pub async fn head(&self, url: &str) -> laravel::Result<Response> {
        // The resolver never sees IP address hosts, so check the URL as well...
        if !Url::parse(url).is_ok_and(|url| is_allowed(&url)) {
            return Err(io::Error::other("the URL isn't allowed").into());
        }

        Ok(self.http.head(url).await?)
    }
}

impl SiteClient {
    /// Returns the status and at most `limit` bytes of the body, never buffering more.
    pub async fn get_limited(&self, url: &str, limit: usize) -> laravel::Result<(u16, Vec<u8>)> {
        if !Url::parse(url).is_ok_and(|url| is_allowed(&url)) {
            return Err(io::Error::other("the URL isn't allowed").into());
        }

        let response = self.http.get(url).stream().await?;
        let status = response.status().as_u16();
        let mut chunks = response.chunks();
        let mut body = Vec::new();

        while body.len() < limit {
            let Some(chunk) = chunks.try_next().await? else { break };
            body.extend_from_slice(&chunk[..chunk.len().min(limit - body.len())]);
        }

        Ok((status, body))
    }
}

impl Default for SiteClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a URL is allowed and its host currently has a public address.
pub async fn is_public_url(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };

    let Some(host) = url.host_str().filter(|_| is_allowed(&url)) else {
        return false;
    };

    matches!(
        task::timeout(5.seconds(), public_addresses(host)).await,
        Ok(Ok(addresses)) if !addresses.is_empty()
    )
}

struct PublicResolver;

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses = public_addresses(name.as_str()).await?;

            if addresses.is_empty() {
                return Err("the host has no public address".into());
            }

            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

async fn public_addresses(host: &str) -> io::Result<Vec<SocketAddr>> {
    let addresses = tokio::net::lookup_host((unbracketed(host), 0)).await?;

    Ok(addresses.filter(|address| is_public(address.ip())).collect())
}

fn is_allowed(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };

    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && unbracketed(host).parse::<IpAddr>().map_or(true, is_public)
}

fn unbracketed(host: &str) -> &str {
    host.trim_start_matches('[').trim_end_matches(']')
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let reserved = matches!(
        ip.octets(),
        [0 | 240..=255, ..] | [100, 64..=127, ..] | [192, 0, 0, _] | [192, 88, 99, _] | [198, 18..=19, ..]
    );

    !(reserved
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        || ip.is_multicast())
}

/// Allows only global unicast (2000::/3), minus its special-purpose and IPv4-tunneling ranges.
fn is_public_v6(ip: Ipv6Addr) -> bool {
    match ip.segments() {
        [0x2001, 0x0000..=0x01ff, ..] | [0x2001, 0x0db8, ..] => false,
        [0x2002, ..] | [0x3fff, 0x0000..=0x0fff, ..] => false,
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_http_urls_without_credentials_are_allowed() {
        for url in [
            "https://example.com",
            "http://1.1.1.1:8080/status",
            "https://[2606:4700:4700::1111]",
        ] {
            assert!(is_allowed(&Url::parse(url).unwrap()), "{url} should be allowed");
        }

        for url in [
            "ftp://example.com",
            "https://user:secret@example.com",
            "http://127.0.0.1",
            "http://2130706433",
            "http://0x7f.1",
            "http://0.0.0.0",
            "http://10.0.0.1",
            "http://100.64.0.1",
            "http://169.254.169.254/latest/meta-data",
            "http://172.16.0.1",
            "http://192.168.1.1",
            "http://198.18.0.1",
            "http://224.0.0.1",
            "http://255.255.255.255",
            "http://[::]",
            "http://[::1]",
            "http://[::ffff:127.0.0.1]",
            "http://[64:ff9b::7f00:1]",
            "http://[2001::1]",
            "http://[2001:db8::1]",
            "http://[2002:7f00:1::]",
            "http://[fc00::1]",
            "http://[fe80::1]",
            "http://[ff02::1]",
        ] {
            assert!(!is_allowed(&Url::parse(url).unwrap()), "{url} should be blocked");
        }
    }

    #[tokio::test]
    async fn the_resolver_refuses_names_that_point_to_this_machine() {
        assert!(PublicResolver.resolve("localhost".parse().unwrap()).await.is_err());
    }
}
