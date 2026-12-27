//! `NetworkDetails` summary and address-selection helpers.

use super::is_loopback_addr;
use super::relay::address_has_ip;
use super::{NetworkDetails, NetworkInterfaceInfo};

impl NetworkInterfaceInfo {
    /// Refresh derived frontend-visible display fields from raw fields.
    pub fn refresh_display_fields(&mut self) {
        let mac = self.mac.as_deref().unwrap_or("no MAC");
        let loopback = if self.internal { " (loopback)" } else { "" };
        self.heading = format!("{} — {mac}{loopback}", self.name);
        self.ipv4_summary = self.ipv4.join(", ");
        self.ipv6_summary = self.ipv6.join(", ");
    }
}

/// Listen addresses that are relayed circuit addresses.
#[must_use]
pub fn circuit_listen_addrs(listen_addrs: &[String]) -> Vec<String> {
    listen_addrs
        .iter()
        .filter(|a| a.contains("/p2p-circuit"))
        .cloned()
        .collect()
}

impl NetworkDetails {
    /// Canonical DHT status summary shown by both frontends.
    #[must_use]
    pub fn dht_status_summary(&self) -> String {
        let state = if self.dht_connected {
            "connected"
        } else {
            "not connected"
        };
        format!(
            "{state} ({}, {} routing peers, {} cached hints; bootstrap {} ok / {} failed)",
            self.dht_mode,
            self.dht_routing_peers,
            self.dht_routing_cache_hints,
            self.dht_bootstrap_successes,
            self.dht_bootstrap_failures
        )
    }

    /// Canonical `AutoNAT` status summary shown by both frontends.
    #[must_use]
    pub fn autonat_status_summary(&self) -> String {
        let nat = self.nat_public_addr.as_deref().map_or_else(
            || self.nat_status.clone(),
            |addr| format!("{} ({addr})", self.nat_status),
        );
        format!(
            "{nat} — probes {} ok / {} failed",
            self.nat_probe_successes, self.nat_probe_failures
        )
    }

    /// Canonical hole-punch status summary shown by both frontends.
    ///
    /// Empty when `AutoNAT` has confirmed a public address: `DCUtR` hole punching
    /// is only relevant behind NAT, so both frontends omit the row entirely
    /// instead of duplicating the `nat_status` check.
    #[must_use]
    pub fn hole_punch_status_summary(&self) -> String {
        if self.nat_status == "Public" {
            return String::new();
        }
        format!(
            "{}/{} succeeded",
            self.hole_punch_successes, self.hole_punch_attempts
        )
    }

    /// Canonical relay status summary shown by both frontends.
    #[must_use]
    pub fn relay_status_summary(&self) -> String {
        if self.relay_reservations.is_empty() {
            self.relay_status.clone()
        } else {
            format!(
                "{} ({})",
                self.relay_status,
                self.relay_reservations.join(", ")
            )
        }
    }

    /// Canonical DHT announcement summary shown by both frontends.
    #[must_use]
    pub fn dht_announcement_summary_text(&self) -> String {
        if self.dht_announced {
            format!("Announced ({})", self.dht_announce_status)
        } else {
            self.dht_announce_status.clone()
        }
    }

    /// Canonical `UPnP` status summary shown by both frontends.
    #[must_use]
    pub fn upnp_status_summary(&self) -> String {
        if self.upnp_mappings.is_empty() {
            return self.upnp_status.clone();
        }
        format!("{} ({})", self.upnp_status, self.upnp_mappings.join(", "))
    }

    fn compute_candidate_public_dht_ips(&self) -> Vec<String> {
        let mut ips: Vec<String> = Vec::new();
        for interface in &self.interfaces {
            for ip in interface.ipv4.iter().chain(&interface.ipv6) {
                if ip.starts_with("127.") || ip == "::1" || ip == "0:0:0:0:0:0:0:1" {
                    continue;
                }
                if !ips.contains(ip) {
                    ips.push(ip.clone());
                }
            }
        }
        ips
    }

    /// Refresh derived frontend-visible summary strings from raw fields.
    pub fn refresh_summaries(&mut self) {
        for interface in &mut self.interfaces {
            interface.refresh_display_fields();
        }
        self.candidate_public_dht_ips = self.compute_candidate_public_dht_ips();
        self.dht_status = self.dht_status_summary();
        self.autonat_status = self.autonat_status_summary();
        self.hole_punch_status = self.hole_punch_status_summary();
        self.relay_summary = self.relay_status_summary();
        self.dht_announcement_summary = self.dht_announcement_summary_text();
        self.upnp_summary = self.upnp_status_summary();
    }

    /// Addresses a remote peer could use to reach us, best first.
    #[must_use]
    pub fn reachable_addresses(&self) -> Vec<String> {
        let mut addrs: Vec<String> = self
            .external_addrs
            .iter()
            .filter(|addr| !is_loopback_addr(addr))
            .cloned()
            .collect();
        for addr in &self.listen_addrs {
            if !is_loopback_addr(addr) && !addrs.contains(addr) {
                addrs.push(addr.clone());
            }
        }
        addrs
    }

    /// Listen addresses that are relayed circuit addresses.
    #[must_use]
    pub fn circuit_listen_addrs(&self) -> Vec<String> {
        circuit_listen_addrs(&self.listen_addrs)
    }

    /// Addresses to advertise in the DHT peer record.
    ///
    /// Behind NAT the only dialable addresses are the relayed circuits, so
    /// when `AutoNAT` says `Private` **and** we hold a relay reservation this
    /// narrows to those (announcing `LAN` addresses would produce a record
    /// remote peers cannot dial). Otherwise the normal external/listen list is
    /// used, with any circuit addresses appended — they are reachable for
    /// peers able to use the relay.
    #[must_use]
    pub fn announce_addresses(&self, self_peer_id: &str) -> Vec<String> {
        self.announce_addresses_for_ips(self_peer_id, &[])
    }

    /// Addresses to advertise, restricted to an explicit IP allow-list.
    ///
    /// An empty `allowed_ips` means "any available" and preserves
    /// [`Self::announce_addresses`]. Relay circuits stay available even with an
    /// explicit list: behind NAT they can be the only dialable path, and the
    /// list is about which local IPs we publish, not the operator's relays.
    #[must_use]
    pub fn announce_addresses_for_ips(
        &self,
        self_peer_id: &str,
        allowed_ips: &[String],
    ) -> Vec<String> {
        let circuits = self.relay_circuit_addresses(self_peer_id);
        if self.nat_status == "Private" && !self.relay_reservations.is_empty() {
            return circuits;
        }
        let mut addrs: Vec<String> = self
            .reachable_addresses()
            .into_iter()
            .filter(|addr| !addr.contains("/p2p-circuit"))
            .filter(|addr| {
                allowed_ips.is_empty() || allowed_ips.iter().any(|ip| address_has_ip(addr, ip))
            })
            .collect();
        for circuit in circuits {
            if !addrs.contains(&circuit) {
                addrs.push(circuit);
            }
        }
        addrs
    }

    /// Relay circuit addresses we can be reached on, completed with
    /// `/p2p/<self>`.
    ///
    /// The relay client confirms a reservation with the full
    /// `/…/p2p/<relay>/p2p-circuit/p2p/<self>` address (as an external
    /// address), while a raw circuit listener address can omit the trailing
    /// self id — every entry is completed here so the advertised form is
    /// always dialable.
    #[must_use]
    pub fn relay_circuit_addresses(&self, self_peer_id: &str) -> Vec<String> {
        let suffix = format!("/p2p/{self_peer_id}");
        let mut circuits: Vec<String> = Vec::new();
        for addr in self.external_addrs.iter().chain(&self.listen_addrs) {
            if !addr.contains("/p2p-circuit") {
                continue;
            }
            let full = if addr.ends_with(&suffix) {
                addr.clone()
            } else {
                format!("{addr}{suffix}")
            };
            if !circuits.contains(&full) {
                circuits.push(full);
            }
        }
        circuits
    }
}
