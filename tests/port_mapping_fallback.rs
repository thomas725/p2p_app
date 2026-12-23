#![cfg(feature = "upnp")]
//! Integration coverage for the NAT-PMP fallback's pure helpers.
//! (No router/network involved: target selection + addr formatting only.)

use std::net::Ipv4Addr;

use libp2p::Multiaddr;
use p2p_app::port_mapping_fallback::{
    NatPmpProtocol as Protocol, external_multiaddr, mapping_targets,
};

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
    assert_eq!(
        mapping_targets(&[]),
        [] as [(
            p2p_app::port_mapping_fallback::NatPmpProtocol,
            u16,
            std::string::String
        ); 0]
    );
    assert_eq!(
        mapping_targets(&addrs(&["/ip4/192.168.1.99/tcp/0"])),
        [] as [(
            p2p_app::port_mapping_fallback::NatPmpProtocol,
            u16,
            std::string::String
        ); 0]
    );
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

#[test]
fn pcp_map_request_tcp_layout_matches_rfc6887() {
    use p2p_app::port_mapping_fallback::pcp_map_request;
    let client: Ipv4Addr = "10.0.0.5".parse().unwrap();
    let nonce = [1_u8; 12];
    let req = pcp_map_request(1200, client, Protocol::TCP, 8080, nonce);
    assert_eq!(req[1], 1); // MAP
    assert_eq!(&req[4..8], &1200_u32.to_be_bytes());
    assert_eq!(&req[20..24], &[10, 0, 0, 5]);
    assert_eq!(req[36], 6); // TCP
    assert_eq!(&req[40..42], &8080_u16.to_be_bytes());
    assert_eq!(&req[42..44], &8080_u16.to_be_bytes());
}

#[test]
fn pcp_map_request_layout_matches_rfc6887() {
    use p2p_app::port_mapping_fallback::pcp_map_request;
    let client: Ipv4Addr = "192.168.1.99".parse().unwrap();
    let nonce = [7_u8; 12];
    let req = pcp_map_request(3600, client, Protocol::UDP, 4001, nonce);
    assert_eq!(req.len(), 60);
    assert_eq!(req[0], 2); // version
    assert_eq!(req[1], 1); // R=0, opcode MAP
    assert_eq!(&req[2..4], &[0, 0]);
    assert_eq!(&req[4..8], &3600_u32.to_be_bytes());
    // IPv4-mapped client IP at offset 8, suggested ext IP all-zero.
    assert_eq!(&req[8..18], &[0_u8; 10]);
    assert_eq!(&req[18..20], &[0xff, 0xff]);
    assert_eq!(&req[20..24], &[192, 168, 1, 99]);
    assert_eq!(&req[24..36], &nonce);
    assert_eq!(req[36], 17); // UDP
    assert_eq!(&req[40..42], &4001_u16.to_be_bytes());
    assert_eq!(&req[42..44], &4001_u16.to_be_bytes());
    assert_eq!(&req[44..60], &[0_u8; 16]);
}

#[test]
fn parse_pcp_map_response_validates_and_extracts() {
    use p2p_app::port_mapping_fallback::parse_pcp_map_response;
    let nonce = [9_u8; 12];
    let mut resp = [0_u8; 60];
    resp[0] = 2;
    resp[1] = 0x81; // R=1, opcode MAP
    resp[3] = 0; // success
    resp[4..8].copy_from_slice(&7200_u32.to_be_bytes());
    resp[24..36].copy_from_slice(&nonce);
    resp[36] = 6; // TCP
    resp[40..42].copy_from_slice(&4001_u16.to_be_bytes());
    resp[42..44].copy_from_slice(&4002_u16.to_be_bytes());
    // Assigned external IP as IPv4-mapped IPv6 in bytes 44..60.
    resp[44..60].copy_from_slice(&{
        let mut m = [0_u8; 16];
        m[10] = 0xff;
        m[11] = 0xff;
        m[12..16].copy_from_slice(&[203, 0, 113, 7]);
        m
    });
    let parsed = parse_pcp_map_response(&resp, &nonce, Protocol::TCP, 4001);
    assert_eq!(parsed, Some(("203.0.113.7".parse().unwrap(), 4002, 7200)));

    // Wrong nonce, wrong result code, and non-mapped external IP all reject.
    let mut bad_nonce = resp;
    bad_nonce[24] ^= 0xff;
    assert_eq!(
        parse_pcp_map_response(&bad_nonce, &nonce, Protocol::TCP, 4001),
        None
    );
    let mut bad_result = resp;
    bad_result[3] = 2;
    assert_eq!(
        parse_pcp_map_response(&bad_result, &nonce, Protocol::TCP, 4001),
        None
    );
    let mut bad_ip = resp;
    bad_ip[48] = 1; // breaks the IPv4-mapped prefix
    assert_eq!(
        parse_pcp_map_response(&bad_ip, &nonce, Protocol::TCP, 4001),
        None
    );
    let mut bad_proto = resp;
    bad_proto[36] = 17; // UDP, but we asked for TCP
    assert_eq!(
        parse_pcp_map_response(&bad_proto, &nonce, Protocol::TCP, 4001),
        None
    );
    let mut bad_port = resp;
    bad_port[40..42].copy_from_slice(&9999_u16.to_be_bytes());
    assert_eq!(
        parse_pcp_map_response(&bad_port, &nonce, Protocol::TCP, 4001),
        None
    );
}
