//! Whose request it is, for the rate limits (`lib/rate-limit.ts`, `lib/api/ip-allowlist.ts`).

use std::net::{IpAddr, Ipv6Addr};
use std::sync::LazyLock;

use http::HeaderMap;

use crate::js;

/// Cloudflare's edge, the list of `lib/api/cloudflare-ranges.ts` (`scripts/web-rs/__tests__/rust-api.test.ts` holds the two together).
const CLOUDFLARE: [&str; 22] = [
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

/// A header as `Headers.get` gives it: several of one name joined, bytes read as Latin-1.
pub fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    let between = if name == "cookie" { "; " } else { ", " };
    let mut all = headers
        .get_all(name)
        .iter()
        .map(|value| value.as_bytes().iter().map(|byte| char::from(*byte)).collect::<String>());
    let mut joined = all.next()?;
    for value in all {
        joined.push_str(between);
        joined.push_str(&value);
    }
    Some(joined.trim_matches([' ', '\t']).to_owned())
}

/// An address, one of IPv4 inside IPv6 as the IPv4 it is.
fn address(text: &str) -> Option<IpAddr> {
    let address: IpAddr = js::trim(text).parse().ok()?;
    Some(match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
        IpAddr::V4(_) => address,
    })
}

fn is_cloudflare(text: &str) -> bool {
    /// Whether it is IPv6, the network, and how far to shift an address to compare it.
    static RANGES: LazyLock<Vec<(bool, u128, u32)>> = LazyLock::new(|| {
        let range = |range: &&str| {
            let (network, prefix) = range.split_once('/')?;
            let (v6, network) = bits(network.parse().ok()?);
            let shift = if v6 { 128 } else { 32 } - prefix.parse::<u32>().ok()?;
            Some((v6, network >> shift, shift))
        };
        CLOUDFLARE.iter().filter_map(range).collect()
    });
    address(text).map(bits).is_some_and(|(v6, value)| {
        RANGES.iter().any(|(of_v6, network, shift)| v6 == *of_v6 && value >> shift == *network)
    })
}

fn bits(address: IpAddr) -> (bool, u128) {
    match address {
        IpAddr::V4(v4) => (false, u32::from(v4).into()),
        IpAddr::V6(v6) => (true, v6.into()),
    }
}

/// The address the proxy in front of us saw: the hop it wrote at the end of `X-Forwarded-For`, never what a client
/// wrote before it. `CF-Connecting-IP` counts only when that hop is Cloudflare's.
pub fn client_ip(headers: &HeaderMap, trusted_hops: usize) -> String {
    let cloudflare = header(headers, "cf-connecting-ip").map(|v| js::trim(&v).to_owned()).filter(|v| !v.is_empty());
    let forwarded = header(headers, "x-forwarded-for").unwrap_or_default();
    let hops: Vec<&str> = forwarded.split(',').map(js::trim).filter(|hop| !hop.is_empty()).collect();
    if !hops.is_empty() {
        let hop = hops[hops.len().saturating_sub(trusted_hops)];
        return cloudflare.filter(|_| is_cloudflare(hop)).unwrap_or_else(|| hop.to_owned());
    }
    let real = || header(headers, "x-real-ip").map(|v| js::trim(&v).to_owned()).filter(|v| !v.is_empty());
    cloudflare.or_else(real).unwrap_or_else(|| "127.0.0.1".to_owned())
}

/// What a limit counts under: IPv4 as it is, IPv6 by its /64, which one host has all of.
pub fn limited(ip: &str) -> String {
    match address(ip) {
        None => js::trim(ip).to_owned(),
        Some(IpAddr::V4(v4)) => v4.to_string(),
        Some(IpAddr::V6(v6)) => {
            let [a, b, c, d, ..] = Ipv6Addr::segments(&v6);
            format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
        }
    }
}

#[cfg(test)]
mod tests {
    use http::{HeaderName, HeaderValue};

    use super::*;

    fn ip(headers: &[(&'static str, &'static str)]) -> String {
        let headers = headers.iter().map(|(k, v)| (HeaderName::from_static(k), HeaderValue::from_static(v))).collect();
        client_ip(&headers, 1)
    }

    /// `lib/__tests__/client-ip.test.ts`.
    #[test]
    fn a_client_cannot_choose_its_address() {
        assert_eq!(ip(&[("x-forwarded-for", "1.1.1.1, 203.0.113.9")]), "203.0.113.9");
        assert_eq!(ip(&[("x-forwarded-for", "203.0.113.9"), ("cf-connecting-ip", "1.2.3.4")]), "203.0.113.9");
        assert_eq!(ip(&[("x-forwarded-for", "x, 172.64.0.1"), ("cf-connecting-ip", "1.2.3.4")]), "1.2.3.4");
        assert_eq!(ip(&[("x-forwarded-for", "2606:4700::1"), ("cf-connecting-ip", "1.2.3.4")]), "1.2.3.4");
        assert_eq!(ip(&[("x-forwarded-for", " , "), ("x-real-ip", "9.9.9.9")]), "9.9.9.9");
        assert_eq!(ip(&[("cf-connecting-ip", "1.2.3.4")]), "1.2.3.4");
        assert_eq!(ip(&[]), "127.0.0.1");
    }

    #[test]
    fn several_headers_are_one_list() {
        let mut headers = HeaderMap::new();
        for value in ["1.1.1.1", "2.2.2.2"] {
            headers.append("x-forwarded-for", HeaderValue::from_static(value));
        }
        assert_eq!((client_ip(&headers, 1), client_ip(&headers, 2)), ("2.2.2.2".into(), "1.1.1.1".into()));
        assert_eq!(client_ip(&headers, 9), "1.1.1.1");
    }

    #[test]
    fn a_host_has_one_budget_for_all_its_addresses() {
        assert_eq!(limited("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::/64");
        assert_eq!(limited("::ffff:203.0.113.9"), "203.0.113.9");
        assert_eq!(limited("::1"), "0:0:0:0::/64");
        assert_eq!(limited(" unknown "), "unknown");
        assert_eq!(limited("01.2.3.4"), "01.2.3.4");
    }
}
