//! Network-config web method dispatch.

use super::{json, ok, parse};
use crate::api;
use serde_json::Value;

use super::super::params::{
    DbEncryptionModeParams, DhtModeParams, IdParams, LanOnlyParams, NetworkPeerParams,
    PublicDhtAddressesParams, PublicDhtEnabledParams, ReadReceiptsParams,
};

pub(super) fn network_config(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "listNetworkPeers" => json(api::list_network_peers()),
        "addNetworkPeer" => {
            let p: NetworkPeerParams = parse(params)?;
            json(api::add_network_peer(&p.kind, &p.multiaddr))
        }
        "removeNetworkPeer" => {
            let p: IdParams = parse(params)?;
            json(api::remove_network_peer(p.id))
        }
        "setLanOnly" => {
            let p: LanOnlyParams = parse(params)?;
            json(api::set_lan_only(p.enabled))
        }
        "setReadReceipts" => {
            let p: ReadReceiptsParams = parse(params)?;
            json(api::set_read_receipts(p.enabled))
        }
        "dhtModeLabel" => {
            let p: DhtModeParams = parse(params)?;
            ok(api::dht_mode_label(&p.mode))
        }
        "dhtModeSubtitle" => {
            let p: DhtModeParams = parse(params)?;
            ok(api::dht_mode_subtitle(&p.mode))
        }
        "setDhtMode" => {
            let p: DhtModeParams = parse(params)?;
            json(api::set_dht_mode(&p.mode))
        }
        "setPublicDhtEnabled" => {
            let p: PublicDhtEnabledParams = parse(params)?;
            json(api::set_public_dht_enabled(p.enabled))
        }
        "setPublicDhtAddresses" => {
            let p: PublicDhtAddressesParams = parse(params)?;
            json(api::set_public_dht_addresses(p.addresses))
        }
        "setDbEncryptionMode" => {
            let p: DbEncryptionModeParams = parse(params)?;
            json(api::set_db_encryption_mode(
                &p.mode,
                p.passphrase.as_deref(),
            ))
        }
        other => Err(format!("method not routed to network_config: {other}")),
    }
}
