use super::*;
use libp2p::{Multiaddr, PeerId, identity::Keypair, multiaddr::Protocol};

fn peer() -> PeerId {
    let keypair = Keypair::generate_ed25519();
    PeerId::from_public_key(&keypair.public())
}

fn tcp(port: u16) -> Multiaddr {
    format!("/ip4/203.0.113.7/tcp/{port}")
        .parse()
        .expect("valid multiaddr")
}

#[test]
fn lookup_addresses_are_canonicalised_and_deduplicated() {
    let target = peer();
    let foreign = peer();
    let entries = vec![
        (foreign, vec![tcp(4001).with(Protocol::P2p(target))]),
        (
            target,
            vec![
                tcp(4001),
                tcp(4001).with(Protocol::P2p(target)),
                tcp(4002).with(Protocol::P2p(foreign)),
                tcp(4003)
                    .with(Protocol::P2p(foreign))
                    .with(Protocol::P2pCircuit),
            ],
        ),
    ];

    let addresses = dial_addresses_for_peer(&target, entries);
    assert_eq!(addresses.len(), 2);
    assert_eq!(
        addresses[0],
        tcp(4001).with(Protocol::P2p(target)).to_string()
    );
    assert!(addresses[1].ends_with(&format!("/p2p-circuit/p2p/{target}")));
}

#[test]
fn lookup_addresses_are_capped() {
    let target = peer();
    let entries: Vec<_> = (4001..4012).map(|port| (target, vec![tcp(port)])).collect();

    let addresses = dial_addresses_for_peer(&target, entries);
    assert_eq!(addresses.len(), MAX_LOOKUP_ADDRESSES);
    assert!(
        addresses
            .iter()
            .all(|addr| addr.ends_with(&target.to_string()))
    );
}

#[test]
fn lookup_result_matches_only_its_own_query() {
    let target = peer();
    let canonical = target.to_string();
    assert!(result_matches_query(&canonical, &canonical));
    assert!(result_matches_query("12D3KooWraw", "12D3KooWraw"));
    assert!(!result_matches_query("first", "second"));
    assert!(!result_matches_query(&canonical, &peer().to_string()));
    // Unparseable IDs (the "invalid peer ID" failure) compare as plain text.
    assert!(!result_matches_query("not a peer id", &canonical));
    assert!(result_matches_query("not a peer id", "not a peer id"));
}

#[test]
fn lookup_notice_distinguishes_success_and_failure() {
    let peer_id = "12D3KooWtest".to_string();
    assert_eq!(
        result_notice(&peer_id, &[], Some("timed out")),
        "Peer lookup failed for 12D3KooWtest: timed out"
    );
    assert_eq!(
        result_notice(&peer_id, &[], None),
        "No usable addresses found for 12D3KooWtest"
    );
    assert_eq!(
        result_notice(&peer_id, &["/ip4/1.2.3.4/tcp/4001/p2p/x".to_string()], None),
        "Found 12D3KooWtest at 1 address(es); dialing /ip4/1.2.3.4/tcp/4001/p2p/x"
    );
}
