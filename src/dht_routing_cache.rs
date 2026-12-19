//! Public-DHT routing cache (startup dial hints).
//!
//! Stores peer addresses discovered from the public Kademlia DHT in a separate
//! table from `peers`/contacts. Rows are routing hints only: never surfaced in
//! Contacts/DM/group pickers and never treated as `p2p_app` contacts.

use crate::generated::{
    models_insertable::NewDhtRoutingCacheEntry, models_queryable::DhtRoutingCacheRow,
    schema::dht_routing_cache::dsl as t,
};
use chrono::{Duration, NaiveDateTime, Utc};
use diesel::prelude::*;
use libp2p::PeerId;
use libp2p::multiaddr::Multiaddr;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

pub const DEFAULT_MAX_ROWS: i64 = 500;
pub const DEFAULT_MAX_AGE_DAYS: i64 = 30;
pub const DEFAULT_HINT_LIMIT: i64 = 64;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DhtRoutingHint {
    pub peer_id: String,
    pub addresses: Vec<String>,
    pub last_seen: String,
    pub last_success: Option<String>,
    pub source: String,
}

fn now_naive() -> NaiveDateTime {
    Utc::now().naive_utc()
}

fn cutoff_for_days(days: i64) -> NaiveDateTime {
    let now = now_naive();
    now.checked_sub_signed(Duration::days(days.max(0)))
        .unwrap_or(now)
}

fn parse_addresses_json(value: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(value).unwrap_or_default()
}

fn encode_addresses(addrs: &[Multiaddr]) -> String {
    let mut out: Vec<String> = addrs.iter().map(ToString::to_string).collect();
    out.sort();
    out.dedup();
    serde_json::to_string(&out).unwrap_or_else(|_| "[]".to_string())
}

fn row_to_hint(row: DhtRoutingCacheRow) -> DhtRoutingHint {
    DhtRoutingHint {
        peer_id: row.peer_id,
        addresses: parse_addresses_json(&row.addresses_json),
        last_seen: row.last_seen.to_string(),
        last_success: row.last_success.map(|v| v.to_string()),
        source: row.source,
    }
}

fn valid_peer_id(peer_id: &str) -> Option<PeerId> {
    PeerId::from_str(peer_id).ok()
}

/// Insert or update a public-DHT routing hint for `peer_id`.
///
/// Empty address lists are ignored (they add no routing value).
///
/// # Errors
///
/// Returns an error if the database write fails.
pub fn upsert_peer(
    conn: &mut SqliteConnection,
    peer_id: &PeerId,
    addresses: &[Multiaddr],
    source: &str,
    dial_succeeded: bool,
) -> color_eyre::Result<()> {
    upsert_one(conn, peer_id, addresses, source, dial_succeeded)?;
    prune(conn, DEFAULT_MAX_ROWS, DEFAULT_MAX_AGE_DAYS)?;
    refresh_net_diag_count(conn);
    Ok(())
}

/// Batch-insert routing hints (e.g. every live Kademlia k-bucket entry on a
/// routing update), pruning + refreshing diagnostics only once.
///
/// # Errors
///
/// Returns an error if a database write fails.
pub fn upsert_peers(
    conn: &mut SqliteConnection,
    entries: &[(PeerId, Vec<Multiaddr>)],
    source: &str,
) -> color_eyre::Result<()> {
    for (peer_id, addresses) in entries {
        upsert_one(conn, peer_id, addresses, source, false)?;
    }
    prune(conn, DEFAULT_MAX_ROWS, DEFAULT_MAX_AGE_DAYS)?;
    refresh_net_diag_count(conn);
    Ok(())
}

fn upsert_one(
    conn: &mut SqliteConnection,
    peer_id: &PeerId,
    addresses: &[Multiaddr],
    source: &str,
    dial_succeeded: bool,
) -> color_eyre::Result<()> {
    let addrs: Vec<Multiaddr> = addresses.to_vec();
    if addrs.is_empty() {
        return Ok(());
    }
    let peer = peer_id.to_string();
    let now = now_naive();
    let addresses_json = encode_addresses(&addrs);
    let last_success = if dial_succeeded { Some(now) } else { None };
    let row = NewDhtRoutingCacheEntry {
        peer_id: &peer,
        addresses_json: &addresses_json,
        last_seen: now,
        last_success,
        source,
    };

    // Preserve an existing last_success when this sighting did not include a
    // successful dial (e.g. DHT rediscovery).
    if let Some(ts) = last_success {
        diesel::insert_into(t::dht_routing_cache)
            .values(&row)
            .on_conflict(t::peer_id)
            .do_update()
            .set((
                t::addresses_json.eq(&addresses_json),
                t::last_seen.eq(now),
                t::last_success.eq(Some(ts)),
                t::source.eq(source),
            ))
            .execute(conn)?;
    } else {
        diesel::insert_into(t::dht_routing_cache)
            .values(&row)
            .on_conflict(t::peer_id)
            .do_update()
            .set((
                t::addresses_json.eq(&addresses_json),
                t::last_seen.eq(now),
                t::source.eq(source),
            ))
            .execute(conn)?;
    }

    Ok(())
}

/// Record a successful dial/connect for a cached peer.
///
/// # Errors
///
/// Returns an error if the database write fails.
pub fn mark_success(conn: &mut SqliteConnection, peer_id: &PeerId) -> color_eyre::Result<()> {
    let peer = peer_id.to_string();
    let now = now_naive();
    diesel::update(t::dht_routing_cache.filter(t::peer_id.eq(peer)))
        .set((t::last_success.eq(Some(now)), t::last_seen.eq(now)))
        .execute(conn)?;
    Ok(())
}

/// Load non-expired routing hints for startup dialing.
///
/// # Errors
///
/// Returns an error if the database read fails.
pub fn load_startup_hints(
    conn: &mut SqliteConnection,
    limit: i64,
) -> color_eyre::Result<Vec<DhtRoutingHint>> {
    let cutoff = cutoff_for_days(DEFAULT_MAX_AGE_DAYS);
    let rows = t::dht_routing_cache
        .filter(t::last_seen.ge(cutoff))
        .order((t::last_success.desc(), t::last_seen.desc()))
        .limit(limit.max(0))
        .load::<DhtRoutingCacheRow>(conn)?;

    let mut out = Vec::new();
    for row in rows {
        if valid_peer_id(&row.peer_id).is_none() {
            continue;
        }
        let hint = row_to_hint(row);
        if hint.addresses.is_empty() {
            continue;
        }
        let addrs: Vec<String> = hint
            .addresses
            .iter()
            .filter(|a| Multiaddr::from_str(a).is_ok())
            .cloned()
            .collect();
        if addrs.is_empty() {
            continue;
        }
        out.push(DhtRoutingHint {
            addresses: addrs,
            ..hint
        });
    }
    Ok(out)
}

/// Remove expired rows and cap the table size.
///
/// # Errors
///
/// Returns an error if the database write fails.
pub fn prune(
    conn: &mut SqliteConnection,
    max_rows: i64,
    max_age_days: i64,
) -> color_eyre::Result<usize> {
    let cutoff = cutoff_for_days(max_age_days);
    let expired =
        diesel::delete(t::dht_routing_cache.filter(t::last_seen.lt(cutoff))).execute(conn)?;

    let total: i64 = t::dht_routing_cache.count().get_result(conn)?;
    let mut removed = expired;
    if total > max_rows {
        let overflow = total.saturating_sub(max_rows);
        let old_ids: Vec<String> = t::dht_routing_cache
            .order((t::last_success.asc(), t::last_seen.asc()))
            .limit(overflow)
            .select(t::peer_id)
            .load(conn)?;
        if !old_ids.is_empty() {
            let deleted = diesel::delete(t::dht_routing_cache.filter(t::peer_id.eq_any(old_ids)))
                .execute(conn)?;
            removed = removed.saturating_add(deleted);
        }
    }
    Ok(removed)
}

/// Count cached routing hints.
///
/// # Errors
///
/// Returns an error if the database read fails.
pub fn count(conn: &mut SqliteConnection) -> color_eyre::Result<i64> {
    Ok(t::dht_routing_cache.count().get_result(conn)?)
}

pub(crate) fn count_u32(conn: &mut SqliteConnection) -> Option<u32> {
    count(conn).ok().and_then(|n| u32::try_from(n).ok())
}

/// Refresh the live network-diagnostics routing-hint count from the DB.
///
/// Best-effort: a DB read failure leaves the previous live value.
pub fn refresh_net_diag_count(conn: &mut SqliteConnection) {
    if let Some(total) = count_u32(conn) {
        crate::net_diag::record_dht_routing_cache_hints(total);
    }
}

/// Delete all cached routing hints.
///
/// # Errors
///
/// Returns an error if the database write fails.
pub fn clear(conn: &mut SqliteConnection) -> color_eyre::Result<usize> {
    let removed = diesel::delete(t::dht_routing_cache).execute(conn)?;
    crate::net_diag::record_dht_routing_cache_hints(0);
    Ok(removed)
}
