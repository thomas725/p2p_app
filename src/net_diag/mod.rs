//! Live network diagnostics: interfaces, reachability, relay and DHT state.
//!
//! Both frontends (TUI Settings tab and Flutter "Node & Network") render a
//! snapshot produced by [`snapshot`]. The swarm event loop feeds the live
//! fields through the `record_*` functions while it translates libp2p events;
//! keeping the state here means no frontend has to duplicate libp2p
//! bookkeeping, and the polled snapshot is always the single source of truth.
//!
//! Network interfaces (name, MAC, IPv4/IPv6) come from the OS via
//! [`network_interface`]; they are cached for a few seconds because both
//! frontends may render the snapshot on every frame.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

/// How long the OS interface list is cached, in seconds.
pub(super) const INTERFACE_CACHE_TTL_SECS: f64 = 5.0;

/// Minimum interval between DHT announcements, in seconds.
const ANNOUNCE_INTERVAL_SECS: f64 = 60.0;

/// One OS network interface with its MAC and IP addresses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterfaceInfo {
    /// Interface name (`eth0`, `wlan0`, `lo`, …).
    pub name: String,
    /// MAC address when the OS reports one.
    pub mac: Option<String>,
    /// IPv4 addresses assigned to the interface.
    pub ipv4: Vec<String>,
    /// IPv6 addresses assigned to the interface.
    pub ipv6: Vec<String>,
    /// Whether this is a loopback (or otherwise not remotely reachable) device.
    pub internal: bool,
    /// Canonical heading line shown by both frontends.
    pub heading: String,
    /// Comma-joined IPv4 addresses (empty when none).
    pub ipv4_summary: String,
    /// Comma-joined IPv6 addresses (empty when none).
    pub ipv6_summary: String,
}

/// Everything the "network details" views show.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDetails {
    /// OS interfaces with MAC/IPv4/IPv6.
    pub interfaces: Vec<NetworkInterfaceInfo>,
    /// Addresses the swarm is listening on.
    pub listen_addrs: Vec<String>,
    /// Addresses confirmed reachable from outside (`AutoNAT`/identify).
    pub external_addrs: Vec<String>,
    /// Addresses observed but not yet confirmed.
    pub external_candidates: Vec<String>,
    /// Human-readable reachability class (public / relayed / private / unknown).
    pub reachability: String,
    /// `AutoNAT`'s verdict (`Public`, `Private`, `Unknown`).
    pub nat_status: String,
    /// Address `AutoNAT` confirmed as publicly reachable, when public.
    pub nat_public_addr: Option<String>,
    /// Successful `AutoNAT` dial-back probes this session.
    pub nat_probe_successes: u32,
    /// Failed `AutoNAT` dial-back probes this session.
    pub nat_probe_failures: u32,
    /// Hole-punch (`DCUtR`) attempts this session.
    pub hole_punch_attempts: u32,
    /// Successful hole punches this session.
    pub hole_punch_successes: u32,
    /// Relay peers we hold a reservation with.
    pub relay_reservations: Vec<String>,
    /// Last relay reservation status line.
    pub relay_status: String,
    /// Kademlia mode (`Client` / `Server`) — `Server` means routable.
    pub dht_mode: String,
    /// Whether the DHT routing table has at least one peer.
    pub dht_connected: bool,
    /// Number of peers in the DHT routing table.
    pub dht_routing_peers: u32,
    /// Successful bootstrap queries this session.
    pub dht_bootstrap_successes: u32,
    /// Failed bootstrap queries this session.
    pub dht_bootstrap_failures: u32,
    /// Cached public-DHT routing hints stored locally for startup warmup.
    pub dht_routing_cache_hints: u32,
    /// Canonical DHT status summary shown by frontends.
    pub dht_status: String,
    /// Canonical `AutoNAT` status summary shown by frontends.
    pub autonat_status: String,
    /// Canonical hole-punch status summary shown by frontends.
    pub hole_punch_status: String,
    /// Canonical relay status summary shown by frontends.
    pub relay_summary: String,
    /// Canonical DHT announcement summary shown by frontends.
    pub dht_announcement_summary: String,
    /// Canonical `UPnP` port-mapping summary shown by frontends.
    pub upnp_summary: String,
    /// Last `UPnP` status line.
    pub upnp_status: String,
    /// Active `UPnP` mappings (`local -> external`).
    pub upnp_mappings: Vec<String>,
    /// Whether our peer record was published to the DHT.
    pub dht_announced: bool,
    /// Last DHT announcement status line.
    pub dht_announce_status: String,
    /// Unix seconds of the last successful announcement.
    pub dht_announce_at: Option<f64>,
    /// Non-loopback interface IPs offered as published-DHT address choices.
    pub candidate_public_dht_ips: Vec<String>,
}

impl Default for NetworkDetails {
    fn default() -> Self {
        let mut value = Self {
            interfaces: Vec::new(),
            listen_addrs: Vec::new(),
            external_addrs: Vec::new(),
            external_candidates: Vec::new(),
            reachability: "Unknown".to_string(),
            nat_status: "Unknown".to_string(),
            nat_public_addr: None,
            nat_probe_successes: 0,
            nat_probe_failures: 0,
            hole_punch_attempts: 0,
            hole_punch_successes: 0,
            relay_reservations: Vec::new(),
            relay_status: "No relay reservation".to_string(),
            dht_mode: "Unknown".to_string(),
            dht_connected: false,
            dht_routing_peers: 0,
            dht_bootstrap_successes: 0,
            dht_bootstrap_failures: 0,
            dht_routing_cache_hints: 0,
            dht_status: String::new(),
            autonat_status: String::new(),
            hole_punch_status: String::new(),
            relay_summary: String::new(),
            dht_announcement_summary: String::new(),
            upnp_summary: String::new(),
            upnp_status: "No UPnP activity".to_string(),
            upnp_mappings: Vec::new(),
            dht_announced: false,
            dht_announce_status: "Not announced yet".to_string(),
            dht_announce_at: None,
            candidate_public_dht_ips: Vec::new(),
        };
        value.refresh_summaries();
        value
    }
}

mod details;
pub use details::circuit_listen_addrs;

mod snapshot;
pub use snapshot::{reset, snapshot};

#[derive(Debug)]
pub(super) struct LiveState {
    pub(super) listen_addrs: Vec<String>,
    pub(super) external_addrs: Vec<String>,
    pub(super) external_candidates: Vec<String>,
    pub(super) nat_status: String,
    pub(super) nat_public_addr: Option<String>,
    pub(super) nat_probe_successes: u32,
    pub(super) nat_probe_failures: u32,
    pub(super) hole_punch_attempts: u32,
    pub(super) hole_punch_successes: u32,
    relay_reservations: Vec<String>,
    relay_status: String,
    pub(super) dht_mode: String,
    pub(super) dht_connected: bool,
    pub(super) dht_routing_peers: u32,
    pub(super) dht_bootstrap_successes: u32,
    pub(super) dht_bootstrap_failures: u32,
    pub(super) dht_routing_cache_hints: u32,
    pub(super) dht_announced: bool,
    pub(super) dht_announce_status: String,
    pub(super) dht_announce_at: Option<f64>,
    pub(super) last_announce_attempt: Option<f64>,
    pub(super) upnp_status: String,
    pub(super) upnp_mappings: Vec<String>,
    /// Per-peer ping samples, keyed by peer id.
    pub(super) peer_quality: HashMap<String, PeerQualityEntry>,
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            listen_addrs: Vec::new(),
            external_addrs: Vec::new(),
            external_candidates: Vec::new(),
            nat_status: "Unknown".to_string(),
            nat_public_addr: None,
            nat_probe_successes: 0,
            nat_probe_failures: 0,
            hole_punch_attempts: 0,
            hole_punch_successes: 0,
            relay_reservations: Vec::new(),
            relay_status: "No relay reservation".to_string(),
            dht_mode: "Unknown".to_string(),
            dht_connected: false,
            dht_routing_peers: 0,
            dht_bootstrap_successes: 0,
            dht_bootstrap_failures: 0,
            dht_routing_cache_hints: 0,
            dht_announced: false,
            dht_announce_status: "Not announced yet".to_string(),
            dht_announce_at: None,
            last_announce_attempt: None,
            upnp_status: "No UPnP activity".to_string(),
            upnp_mappings: Vec::new(),
            peer_quality: HashMap::new(),
        }
    }
}

pub(super) fn live_state() -> &'static Mutex<LiveState> {
    static LIVE: OnceLock<Mutex<LiveState>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(LiveState::default()))
}

pub(super) fn with_live(mutate: impl FnOnce(&mut LiveState)) {
    mutate(&mut live_state().lock().unwrap_or_else(PoisonError::into_inner));
}

pub(crate) mod quality;
use quality::PeerQualityEntry;
pub use quality::{
    PeerQuality, clear_peer_quality, peer_quality, record_ping_failure, record_ping_rtt,
};

mod reachability;
pub use reachability::{
    expire_external_addr, record_external_addr, record_external_candidate, record_hole_punch,
    record_listen_addr, record_nat_probe, record_nat_status, record_upnp_mapped,
    record_upnp_mapping_expired, record_upnp_status,
};

mod relay;
pub use relay::{
    expire_relay_reservation, is_loopback_addr, record_relay_reservation, record_relay_status,
};

mod dht;
pub use dht::{
    announce_due, announce_record_json, record_dht_announce_attempt, record_dht_announce_result,
    record_dht_bootstrap, record_dht_mode, record_dht_routing_cache_hints,
    record_dht_routing_peers,
};

pub(super) fn push_unique(list: &mut Vec<String>, value: &str) {
    if !list.iter().any(|entry| entry == value) {
        list.push(value.to_string());
    }
}

mod interfaces;
pub use interfaces::{group_interfaces, interfaces};

#[cfg(test)]
#[path = "../../tests/unit/unit_net_diag.rs"]
mod tests;
