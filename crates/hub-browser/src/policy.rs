use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

use crate::BrowserError;

/// Domain rules. Deny wins over allow. A non-empty allow list is exclusive.
/// Private and loopback hosts are refused unless `allow_private` is set.
#[derive(Debug, Clone, Default)]
pub struct DomainPolicy {
    pub allow: Vec<String>,
    pub deny: Vec<String>,
    pub allow_private: bool,
}

fn blocked(reason: impl Into<String>) -> BrowserError {
    BrowserError::Blocked {
        reason: reason.into(),
    }
}

fn normalize(domain: &str) -> String {
    domain.trim().trim_matches('.').to_ascii_lowercase()
}

/// True if `host` is `rule` or a subdomain of it.
fn matches(host: &str, rule: &str) -> bool {
    let rule = normalize(rule);
    host.strip_suffix(&rule)
        .is_some_and(|rest| !rule.is_empty() && (rest.is_empty() || rest.ends_with('.')))
}

fn private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || a == 0
        || a >= 240
        || (a == 100 && (64..128).contains(&b)) // carrier-grade NAT
}

fn private_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    // IPv4 carried inside IPv6: mapped, compatible, NAT64 and 6to4.
    let embedded = |hi: u16, lo: u16| private_v4(Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo)));
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (s[0] & 0xfe00) == 0xfc00
        || (s[0] & 0xffc0) == 0xfe80
        || (s[..5] == [0; 5] && (s[5] == 0 || s[5] == 0xffff) && embedded(s[6], s[7]))
        || (s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] && embedded(s[6], s[7]))
        || (s[0] == 0x2002 && embedded(s[1], s[2]))
}

pub(crate) fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => private_v4(ip),
        IpAddr::V6(ip) => private_v6(ip),
    }
}

impl DomainPolicy {
    /// Checks the URL text. Names are not resolved here.
    pub fn check(&self, url: &str) -> Result<Url, BrowserError> {
        let url = Url::parse(url).map_err(|e| BrowserError::InvalidUrl {
            reason: e.to_string(),
        })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(blocked(format!("scheme '{}' is not allowed", url.scheme())));
        }
        let (host, private) = match url.host() {
            Some(Host::Ipv4(ip)) => (ip.to_string(), private_v4(ip)),
            Some(Host::Ipv6(ip)) => (ip.to_string(), private_v6(ip)),
            Some(Host::Domain(d)) => {
                let d = normalize(d);
                let local = !d.contains('.')
                    || ["localhost", "local", "internal", "home.arpa"]
                        .iter()
                        .any(|s| matches(&d, s));
                (d, local)
            }
            None => return Err(blocked("URL has no host")),
        };
        if private && !self.allow_private {
            return Err(blocked(format!("'{host}' is a private or local host")));
        }
        if self.deny.iter().any(|r| matches(&host, r)) {
            return Err(blocked(format!("'{host}' is on the deny list")));
        }
        if !self.allow.is_empty() && !self.allow.iter().any(|r| matches(&host, r)) {
            return Err(blocked(format!("'{host}' is not on the allow list")));
        }
        Ok(url)
    }
}
