//! Contacts roster and deterministic contact/device sorting.

use super::{json, ok, parse};
use crate::{api, mobile_api};
use serde_json::Value;

use super::super::params::{
    CircuitListenAddrsParams, FilterContactsParams, SelectConnectedPeerParams, SortContactsParams,
    SortDevicesParams, SortPeerIdsParams,
};

pub(super) fn contacts(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "getContactsWithStats" => json(api::get_contacts_with_stats()),
        "sortContacts" => {
            let p: SortContactsParams = parse(params)?;
            ok(mobile_api::sort_contacts(
                p.contacts,
                p.sort_column,
                p.ascending,
            ))
        }
        "sortPeerIds" => {
            let p: SortPeerIdsParams = parse(params)?;
            ok(mobile_api::sort_peer_ids(p.peer_ids))
        }
        "canonicalPeerIds" => {
            let p: SortPeerIdsParams = parse(params)?;
            ok(mobile_api::canonical_peer_ids(p.peer_ids))
        }
        "selectConnectedPeer" => {
            let p: SelectConnectedPeerParams = parse(params)?;
            ok(mobile_api::select_connected_peer(p.peer_ids, p.preferred))
        }
        "sortDevices" => {
            let p: SortDevicesParams = parse(params)?;
            ok(mobile_api::sort_devices(p.devices))
        }
        "filterContacts" => {
            let p: FilterContactsParams = parse(params)?;
            ok(mobile_api::filter_contacts(p.contacts, p.query))
        }
        "circuitListenAddrs" => {
            let p: CircuitListenAddrsParams = parse(params)?;
            ok(crate::net_diag::circuit_listen_addrs(&p.listen_addrs))
        }
        other => Err(format!("method not routed to contacts: {other}")),
    }
}
