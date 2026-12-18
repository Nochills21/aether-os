//! Local-link guard: only private, link-local or loopback addresses may be
//! discovered, paired or connected.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub fn is_on_link(address: &str) -> bool {
    let address = address.trim();
    if address.is_empty() {
        return false;
    }
    let lower = address.to_ascii_lowercase();
    if lower.starts_with("bluetooth:") || lower.ends_with(".local") || lower.starts_with("qr:") {
        return true;
    }
    let trimmed = address.trim_start_matches('[').trim_end_matches(']');
    let host = trimmed.split('%').next().unwrap_or(trimmed);
    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => is_private_v4(v4),
            IpAddr::V6(v6) => is_local_v6(v6),
        };
    }
    // Legacy host form such as 192.168.1.23:41338.
    if let Some(host) = address.split(':').next() {
        if let Ok(ip) = host.parse::<Ipv4Addr>() {
            return is_private_v4(ip);
        }
        let low = host.to_ascii_lowercase();
        return low.ends_with(".lan");
    }
    false
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local() || ip.is_loopback()
}

fn is_local_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    ip.is_loopback() || (first & 0xffc0) == 0xfe80 || (first & 0xfe00) == 0xfc00
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_and_link_local_addresses_are_on_link() {
        for address in [
            "10.0.0.8",
            "172.16.4.2",
            "192.168.1.23",
            "169.254.10.1",
            "127.0.0.1",
            "fe80::20c:29ff:fe00:1",
            "fd00::1",
            "::1",
            "studio.local",
            "printer.lan",
            "bluetooth:AA:BB",
            "qr:phone",
        ] {
            assert!(is_on_link(address), "{address} should be on-link");
        }
    }

    #[test]
    fn public_and_malformed_addresses_are_rejected() {
        for address in [
            "",
            "8.8.8.8",
            "203.0.113.9",
            "1.1.1.1",
            "2001:db8::1",
            "2606:4700::1111",
            "example.com",
            "aether-peer",
            "aether-peer:41338",
            "https://192.168.1.1",
        ] {
            assert!(!is_on_link(address), "{address} should be rejected");
        }
    }
}
