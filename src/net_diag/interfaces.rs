//! OS network interface enumeration and caching.

use super::{INTERFACE_CACHE_TTL_SECS, NetworkInterfaceInfo, push_unique};
use network_interface::{NetworkInterface, NetworkInterfaceConfig};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Cache for the OS interface list: `(fetched_at, interfaces)`.
fn interface_cache() -> &'static Mutex<(f64, Vec<NetworkInterfaceInfo>)> {
    static CACHE: OnceLock<Mutex<(f64, Vec<NetworkInterfaceInfo>)>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new((f64::NEG_INFINITY, Vec::new())))
}

pub(super) fn cached_interfaces() -> Vec<NetworkInterfaceInfo> {
    {
        let cache = interface_cache()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if crate::current_timestamp() < cache.0 + INTERFACE_CACHE_TTL_SECS {
            return cache.1.clone();
        }
    }
    let fresh = interfaces();
    let mut cache = interface_cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    *cache = (crate::current_timestamp(), fresh.clone());
    fresh
}

/// Enumerate the OS network interfaces (uncached).
#[must_use]
pub fn interfaces() -> Vec<NetworkInterfaceInfo> {
    match NetworkInterface::show() {
        Ok(list) => group_interfaces(list),
        Err(e) => {
            crate::p2plog_debug(format!("Failed to enumerate network interfaces: {e}"));
            Vec::new()
        }
    }
}

/// Fold the crate's per-address interface entries into one row per interface.
#[must_use]
pub fn group_interfaces(list: Vec<NetworkInterface>) -> Vec<NetworkInterfaceInfo> {
    let mut rows: Vec<NetworkInterfaceInfo> = Vec::new();
    for iface in list {
        let index = if let Some(index) = rows.iter().position(|row| row.name == iface.name) {
            index
        } else {
            rows.push(NetworkInterfaceInfo {
                name: iface.name.clone(),
                mac: iface.mac_addr.clone().filter(|mac| !mac.is_empty()),
                internal: iface.internal,
                ..NetworkInterfaceInfo::default()
            });
            rows.len().saturating_sub(1)
        };
        let Some(row) = rows.get_mut(index) else {
            continue;
        };
        if row.mac.is_none() {
            row.mac = iface.mac_addr.filter(|mac| !mac.is_empty());
        }
        for addr in &iface.addr {
            match addr {
                network_interface::Addr::V4(v4) => push_unique(&mut row.ipv4, &v4.ip.to_string()),
                network_interface::Addr::V6(v6) => push_unique(&mut row.ipv6, &v6.ip.to_string()),
            }
        }
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    for row in &mut rows {
        row.refresh_display_fields();
    }
    rows
}
