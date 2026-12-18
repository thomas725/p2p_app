//! Reachability recorders: listen/external addresses, `UPnP`, `NAT`, hole punches.

use super::{push_unique, with_live};

/// Record a swarm listen address.
pub fn record_listen_addr(addr: &str) {
    with_live(|live| push_unique(&mut live.listen_addrs, addr));
}

/// Record an externally observed address candidate (unconfirmed).
pub fn record_external_candidate(addr: &str) {
    with_live(|live| push_unique(&mut live.external_candidates, addr));
}

/// Record a confirmed externally reachable address.
pub fn record_external_addr(addr: &str) {
    with_live(|live| push_unique(&mut live.external_addrs, addr));
}

/// Drop an externally reachable address that expired.
pub fn expire_external_addr(addr: &str) {
    with_live(|live| {
        live.external_addrs.retain(|a| a != addr);
        live.external_candidates.retain(|a| a != addr);
    });
}

/// Record a successful `UPnP` port mapping.
pub fn record_upnp_mapped(local_addr: &str, external_addr: &str) {
    let mapping = format!("{local_addr} -> {external_addr}");
    with_live(|live| {
        push_unique(&mut live.upnp_mappings, &mapping);
        live.upnp_status = "Mapping active".to_string();
        push_unique(&mut live.external_addrs, external_addr);
    });
}

/// Record an expired `UPnP` port mapping.
pub fn record_upnp_mapping_expired(local_addr: &str, external_addr: &str) {
    let mapping = format!("{local_addr} -> {external_addr}");
    with_live(|live| {
        live.upnp_mappings.retain(|m| m != &mapping);
        live.upnp_status = if live.upnp_mappings.is_empty() {
            "No active mapping".to_string()
        } else {
            "Mapping active".to_string()
        };
        live.external_addrs.retain(|a| a != external_addr);
    });
}

/// Record a `UPnP` gateway/discovery failure.
pub fn record_upnp_status(status: &str) {
    with_live(|live| {
        live.upnp_status = status.to_string();
    });
}

/// Record `AutoNAT`'s current verdict.
pub fn record_nat_status(status: &str, public_addr: Option<&str>) {
    with_live(|live| {
        live.nat_status = status.to_string();
        live.nat_public_addr = public_addr.map(ToString::to_string);
    });
}

/// Record the outcome of one `AutoNAT` dial-back probe.
pub fn record_nat_probe(success: bool) {
    with_live(|live| {
        if success {
            live.nat_probe_successes = live.nat_probe_successes.saturating_add(1);
        } else {
            live.nat_probe_failures = live.nat_probe_failures.saturating_add(1);
        }
    });
}

/// Record the outcome of one `DCUtR` hole-punch attempt.
pub fn record_hole_punch(success: bool) {
    with_live(|live| {
        live.hole_punch_attempts = live.hole_punch_attempts.saturating_add(1);
        if success {
            live.hole_punch_successes = live.hole_punch_successes.saturating_add(1);
        }
    });
}
