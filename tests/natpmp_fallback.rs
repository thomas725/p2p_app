#![cfg(feature = "upnp")]
//! Integration coverage for the NAT-PMP fallback's pure helpers.
//! (No router/network involved: target selection + addr formatting only.)

use std::net::Ipv4Addr;

use libp2p::Multiaddr;
use p2p_app::natpmp_fallback::{NatPmpProtocol as Protocol, external_multiaddr, mapping_targets};

fn addrs(list: &[&str]) -> Vec<Multiaddr> {
    list.iter().map(|s| s.parse().expect("multiaddr")).collect()
}

#[test]
fn mapping_targets_dedupes_ipv4_ports_and_skips_v6_and_zero() {
    let targets = mapping_targets(&addrs(&[
        "/ip4/192.168.1.99/tcp/4001",
        "/ip4/192.168.1.99/tcp/4001",
        "/ip4/192.168.1.99/udp/4001",
        "/ip6/::1/tcp/4002",
        "/ip4/192.168.1.99/tcp/0",
        "/dns4/example.com/tcp/4003",
    ]));
    let pairs: Vec<(Protocol, u16)> = targets.iter().map(|(p, port, _)| (*p, *port)).collect();
    assert_eq!(pairs, vec![(Protocol::TCP, 4001), (Protocol::UDP, 4001)]);
}

#[test]
fn mapping_targets_empty_for_no_usable_addrs() {
    assert!(mapping_targets(&[]).is_empty());
    assert!(mapping_targets(&addrs(&["/ip4/192.168.1.99/tcp/0"])).is_empty());
}

#[test]
fn external_multiaddr_formats_per_protocol() {
    let ip: Ipv4Addr = "203.0.113.7".parse().unwrap();
    assert_eq!(
        external_multiaddr(ip, Protocol::TCP, 4001).to_string(),
        "/ip4/203.0.113.7/tcp/4001"
    );
    assert_eq!(
        external_multiaddr(ip, Protocol::UDP, 4001).to_string(),
        "/ip4/203.0.113.7/udp/4001"
    );
}
