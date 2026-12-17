//! JSON method dispatch for the web frontend (`docs/web_frontend.md`).
//!
//! One arm per FRB-exposed function; method names mirror the Dart-side FRB
//! names so `HttpNodeApi` is a mechanical mapping. Every arm runs on a
//! `spawn_blocking` worker (see `super::answer_frame`), so the sync DB calls
//! behave exactly like they do under FRB's thread pool.
//!
//! [`dispatch`] routes by method name to a domain sub-dispatcher; a method
//! reaching a domain that doesn't own it is a routing bug and yields an
//! explicit error rather than a panic (panics are denied crate-wide).

use crate::api;
use crate::mobile_api;
use crate::mobile_node;
use serde::Serialize;
use serde_json::Value;

use super::params::{
    AcceptDirectInviteParams, AcceptShareOfferParams, AddFilesToShareParams,
    AddUploadedFileToShareParams, CallMediaMuteParams, CallSignalParams, ContactNicknameParams,
    DbEncryptionModeParams, DeleteMessageParams, DeviceBindingParams, DhtModeParams, DialParams,
    EditMessageParams, EmojiParams, FilterContactsParams, FormatClipboardMessageParams,
    FormatLogsForCopyParams, FormatTimeParams, FriendRequestDecisionParams,
    GenerateDirectInviteParams, GroupIdParams, GroupLimitParams, IdParams, IsAtBottomParams,
    LanOnlyParams, LimitParams, MergeDiscoveredShareRowsParams, MessageSenderLabelParams,
    MsgIdParams, NameOriginParams, NameParams, NetworkPeerParams, NotificationSettingsParams,
    PeerCountParams, PeerIdParams, PeerLimitParams, PeerNickParams, PreviewLineParams,
    PublicDhtAddressesParams, PublicDhtEnabledParams, PublishShareSnapshotParams,
    QuotedHeaderParams, ReactionParams, ReplyDraftParams, RequestShareManifestParams,
    SaveIncomingParams, SaveShareManifestParams, SendCallMediaParams, SendDmParams,
    SendGroupParams, SendParams, ShareGrantParams, ShareIdParams, ShareVisibilityParams,
    ShortIdTailParams, SnapshotShareParams, SortContactsParams, SortDevicesParams,
    SortPeerIdsParams, StartCallMediaParams, StartNodeParams, ThemeParams, TypingParams,
    UserIdParams, WebCreateShareParams, WebRenameShareManifestEntryParams,
    WebReviseShareManifestForDeletionParams, parse,
};

mod location;

fn is_ui_helper(method: &str) -> bool {
    matches!(
        method,
        "formatTimeHhmm"
            | "isAtBottom"
            | "messageSenderLabel"
            | "nameOrigin"
            | "quotedHeader"
            | "formatClipboardMessage"
            | "formatLogsForCopy"
            | "editedMarker"
            | "replyDraft"
            | "setTheme"
            | "setNotificationSettings"
    )
}

/// Run one method. `params` is the frame's `params` payload (`Null` when
/// absent).
///
/// # Errors
/// Returns the method's error string (mirrors the `Result<_, String>` shape
/// of the FRB surface), a parameter-parse error, or "unknown method".
pub fn dispatch(method: &str, params: Value) -> Result<Value, String> {
    if let Some(result) = no_param_helpers(method) {
        return result;
    }
    dispatch_routed(method, params)
}

fn dispatch_routed(method: &str, params: Value) -> Result<Value, String> {
    match method {
        m @ ("getMobilePeerStatus"
        | "startNode"
        | "startNodeAuto"
        | "stopNode"
        | "getLogs"
        | "clearLogs"
        | "getKnownPeers"
        | "getPeersWithStats"
        | "getNetworkDetails"
        | "getDhtRoutingCacheCount"
        | "getPeerQuality"
        | "getLastConnection"
        | "dialPeer"
        | "lookupPeer"
        | "directInviteCandidates"
        | "generateDirectInvite"
        | "acceptDirectInvite") => node_state(m, params),
        m @ ("loadBroadcastMessages"
        | "previewLine"
        | "shortIdTail"
        | "loadDmMessages"
        | "deleteMessage"
        | "editMessage"
        | "sendTyping"
        | "toggleReaction"
        | "getReactions"
        | "validateEmoji"
        | "saveOutgoingBroadcast"
        | "saveOutgoingDm"
        | "saveIncomingMessage") => messages(m, params),
        m @ ("createGroup" | "listGroups" | "loadGroupMessages" | "saveOutgoingGroup"
        | "acceptGroupInvite" | "deleteGroup") => groups(m, params),
        m @ ("setSelfNickname"
        | "setPeerLocalNickname"
        | "setContactNickname"
        | "validateNickname"
        | "networkSizeLabel"
        | "getMyUserId"
        | "sendDeviceBindingIntro"
        | "acceptDeviceBinding"
        | "getUserDevices"
        | "sendFriendRequest"
        | "respondFriendRequest") => identity(m, params),
        m if is_notice_method(m) => notices(m, params),
        m @ ("getContactsWithStats"
        | "sortContacts"
        | "sortPeerIds"
        | "sortDevices"
        | "filterContacts"
        | "startCall"
        | "sendCallSignal"
        | "startCallMedia"
        | "stopCallMedia"
        | "sendCallMedia"
        | "setCallMediaMute") => contacts_calls(m, params),
        _ => dispatch_routed_tail(method, params),
    }
}

fn dispatch_routed_tail(method: &str, params: Value) -> Result<Value, String> {
    match method {
        m @ ("listNetworkPeers"
        | "addNetworkPeer"
        | "removeNetworkPeer"
        | "setLanOnly"
        | "setDhtMode"
        | "setPublicDhtEnabled"
        | "setPublicDhtAddresses"
        | "setDbEncryptionMode") => network_config(m, params),
        m @ ("isPeerBlocked" | "blockPeer" | "unblockPeer" | "listBlockedPeers") => {
            blocklist(m, params)
        }
        m @ ("createShare"
        | "listShares"
        | "getShare"
        | "bindShare"
        | "deleteShare"
        | "setShareVisibility"
        | "listShareGrants"
        | "setShareGrant"
        | "removeShareGrant"
        | "loadShareManifest"
        | "reviseShareManifestForDeletion"
        | "reviseShareManifestForRename"
        | "saveShareManifest"
        | "acceptShareOffer"
        | "mergeDiscoveredShareRows"
        | "snapshotShare"
        | "addFilesToShare"
        | "addUploadedFileToShare"
        | "requestPeerShares"
        | "requestShareManifest"
        | "readvertiseShare"
        | "publishShareSnapshot") => shares(m, params),
        m @ ("buildLocationMessage"
        | "parseLocationInterval"
        | "locationMessageUrl"
        | "locationSessionActive"
        | "locationSendDue"
        | "locationQueryDue"
        | "loadLocationTrack"
        | "locationGpx"
        | "locationTrackUrl"
        | "locationTrackPointRows"
        | "sendLocationToDevices"
        | "setLocationDefaults") => location::dispatch(m, params),
        "unreadCountLabel" => {
            #[derive(serde::Deserialize)]
            struct P {
                count: u32,
            }
            let p: P = parse(params)?;
            ok(api::unread_count_label(p.count))
        }
        "emptySharesHintNeutral" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                has_discovered_offers: bool,
            }
            let p: P = parse(params)?;
            ok(api::empty_shares_hint_neutral(p.has_discovered_offers))
        }
        "shareLastEventLabel" => {
            #[derive(serde::Deserialize)]
            struct P {
                notice: String,
            }
            let p: P = parse(params)?;
            ok(api::share_last_event_label(&p.notice))
        }
        m if is_ui_helper(m) => ui_helpers(m, params),
        other => Err(format!("unknown method: {other}")),
    }
}

/// Small no-parameter helpers, split out to keep [`dispatch`] readable.
fn no_param_helpers(method: &str) -> Option<Result<Value, String>> {
    let result = match method {
        "getLanOnly" => ok(api::get_lan_only()),
        "getDhtMode" => ok(api::get_dht_mode()),
        "getPublicDhtChoice" => ok(api::get_public_dht_choice()),
        "getPublicDhtAddresses" => json(Ok(api::get_public_dht_addresses())),
        "quickReactions" => ok(api::quick_reactions()),
        "getBroadcastUnreadCount" => ok(api::get_broadcast_unread_count()),
        "markBroadcastViewed" => json(api::mark_broadcast_viewed()),
        "getTheme" => ok(api::get_theme()),
        "getNotificationSettings" => ok(api::get_notification_settings()),
        "getLocationDefaults" => ok(api::get_location_defaults()),
        "getDbEncryptionMode" => ok(api::get_db_encryption_mode()),
        "listLocationRecipients" => json(api::list_location_recipients()),
        _ => return None,
    };
    Some(result)
}

// --- Domain sub-dispatchers ---

/// Node lifecycle, logs, and the peers table.
fn node_state(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "getMobilePeerStatus" => json(api::get_mobile_peer_status()),
        "startNode" => {
            // The shared Dart `NodeApi.startNode({required String dbPath})` —
            // and FRB's named argument — send an object, not a bare string.
            let p: StartNodeParams = parse(params)?;
            json(api::start_node(p.db_path))
        }
        "startNodeAuto" => json(api::start_node_auto()),
        "stopNode" => json(api::stop_node()),
        "getLogs" => ok(api::get_logs()),
        "clearLogs" => {
            api::clear_logs();
            ok(())
        }
        "getKnownPeers" => json(api::get_known_peers()),
        "getPeersWithStats" => json(mobile_api::get_peers_with_stats()),
        "getNetworkDetails" => ok(api::get_network_details()),
        "chatTopic" => ok(api::chat_topic()),
        "peerDisplayNameOrShort" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::peer_display_name_or_short(&p.peer_id))
        }
        "getDhtRoutingCacheCount" => ok(api::get_dht_routing_cache_count()),
        "getLastConnection" => ok(api::get_last_connection()),
        "getPeerQuality" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::get_peer_quality(&p.peer_id))
        }
        "dialPeer" => {
            let p: DialParams = parse(params)?;
            ok(api::dial_peer(p.address))
        }
        "lookupPeer" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::lookup_peer(p.peer_id))
        }
        "directInviteCandidates" => ok(api::direct_invite_candidates()),
        "generateDirectInvite" => {
            let p: GenerateDirectInviteParams = parse(params)?;
            json(api::generate_direct_invite(&p.addresses, p.validity_secs))
        }
        "acceptDirectInvite" => {
            let p: AcceptDirectInviteParams = parse(params)?;
            json(api::accept_direct_invite(&p.invite))
        }
        other => Err(format!("method not routed to node_state: {other}")),
    }
}

/// Persisted network configuration (bootstrap + relay multiaddrs).
fn network_config(method: &str, params: Value) -> Result<Value, String> {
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

/// Peer blocklist / mute (US-054): the swarm boundary drops blocked peers'
/// traffic; these methods only read and edit the persisted list.
fn blocklist(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "isPeerBlocked" => {
            let p: PeerIdParams = parse(params)?;
            ok(api::is_peer_blocked(&p.peer_id))
        }
        "blockPeer" => {
            let p: PeerIdParams = parse(params)?;
            json(api::block_peer(&p.peer_id))
        }
        "unblockPeer" => {
            let p: PeerIdParams = parse(params)?;
            json(api::unblock_peer(&p.peer_id))
        }
        "listBlockedPeers" => json(api::list_blocked_peers()),
        other => Err(format!("method not routed to blocklist: {other}")),
    }
}

/// Versioned file shares / folder sync. Local folder paths are a native-only
/// capability: the browser transport can list, grant and negotiate shares but
/// must never let a client pick a directory on the server.
fn add_uploaded_file_to_share_arm(params: Value) -> Result<Value, String> {
    let p: AddUploadedFileToShareParams = parse(params)?;
    json(api::add_uploaded_file_to_share(
        &p.share_id,
        &p.file_id,
        &p.path,
        p.mime,
    ))
}

fn merge_discovered_share_rows(params: Value) -> Result<Value, String> {
    let p: MergeDiscoveredShareRowsParams = parse(params)?;
    let rows = p
        .rows
        .into_iter()
        .map(|row| api::MobileDiscoveredShare {
            peer_id: row.peer_id,
            offer: crate::shares::ShareOffer::from(row.offer),
        })
        .collect();
    let merged =
        api::merge_discovered_share_rows(rows, p.peer_id, crate::shares::ShareOffer::from(p.offer));
    let out: Vec<crate::shares_json::DiscoveredShareJson> = merged
        .into_iter()
        .map(|row| {
            crate::shares_json::DiscoveredShareJson::from(&crate::shares::DiscoveredShare::from(
                row,
            ))
        })
        .collect();
    json(Ok(out))
}

fn shares(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "createShare" => {
            let p: WebCreateShareParams = parse(params)?;
            reject_web_share_root(p.local_root.as_deref())?;
            json(api::create_share(api::CreateShareParams {
                name: p.name,
                kind: p.kind,
                public_write: p.public_write,
                local_root: None,
            }))
        }
        "listShares" => json(api::list_shares()),
        m @ ("getShare" | "deleteShare" | "listShareGrants" | "loadShareManifest") => {
            share_id_methods(m, params)
        }
        "bindShare" => {
            // A browser has no server-local folder to bind: a non-null root is
            // a path escape attempt and a null root is a meaningless no-op that
            // would silently clear a native binding. Validate the share id
            // first (so malformed params still report `invalid params:`) then
            // reject the operation outright.
            let _: ShareIdParams = parse(params)?;
            Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into())
        }
        "setShareVisibility" => {
            let p: ShareVisibilityParams = parse(params)?;
            json(api::set_share_visibility(
                &p.share_id,
                &p.kind,
                p.public_write,
            ))
        }
        "setShareGrant" => {
            let p: ShareGrantParams = parse(params)?;
            let mode = p
                .mode
                .ok_or_else(|| "invalid params: missing mode".to_string())?;
            json(api::set_share_grant(&p.share_id, &p.user_id, &mode))
        }
        "removeShareGrant" => {
            let p: ShareGrantParams = parse(params)?;
            json(api::remove_share_grant(&p.share_id, &p.user_id))
        }
        m @ ("reviseShareManifestForDeletion" | "reviseShareManifestForRename") => {
            revise_share_manifest(m, params)
        }
        "saveShareManifest" => {
            // The raw store write bypasses ACLs and base_revision checks. Web
            // clients must use publishShareSnapshot, which goes through the
            // owner's swarm handler and rejects stale submissions. Parse first
            // so a malformed payload still reports `invalid params:`.
            let SaveShareManifestParams { share_id, manifest } = parse(params)?;
            let _ = (share_id, crate::shares::ShareManifest::from(manifest));
            Err("direct share manifest writes are not supported over the web transport; use publishShareSnapshot".into())
        }
        "acceptShareOffer" => {
            let p: AcceptShareOfferParams = parse(params)?;
            json(api::accept_share_offer(crate::shares::ShareOffer::from(
                p.offer,
            )))
        }
        "mergeDiscoveredShareRows" => merge_discovered_share_rows(params),
        "snapshotShare" => {
            let _root = parse::<SnapshotShareParams>(params)?.root;
            Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into())
        }
        "addFilesToShare" => {
            let AddFilesToShareParams {
                share_id,
                paths,
                allow_symlinks,
            } = parse(params)?;
            let _ = (share_id, paths, allow_symlinks);
            Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into())
        }
        "addUploadedFileToShare" => add_uploaded_file_to_share_arm(params),
        "requestPeerShares" => {
            let p: PeerIdParams = parse(params)?;
            json(api::request_peer_shares(&p.peer_id))
        }
        "requestShareManifest" => {
            let p: RequestShareManifestParams = parse(params)?;
            json(api::request_share_manifest(&p.peer_id, &p.share_id))
        }
        "readvertiseShare" => {
            let p: RequestShareManifestParams = parse(params)?;
            json(api::readvertise_share(&p.share_id, &p.peer_id))
        }
        "publishShareSnapshot" => {
            let p: PublishShareSnapshotParams = parse(params)?;
            json(api::publish_share_snapshot(
                &p.peer_id,
                p.base_revision,
                crate::shares::ShareManifest::from(p.manifest),
            ))
        }
        other => Err(format!("method not routed to shares: {other}")),
    }
}

/// Share methods whose only input is a share id.
fn share_id_methods(method: &str, params: Value) -> Result<Value, String> {
    let p: ShareIdParams = parse(params)?;
    match method {
        "getShare" => json(api::get_share(&p.share_id)),
        "deleteShare" => json(api::delete_share(&p.share_id)),
        "listShareGrants" => json(api::list_share_grants(&p.share_id)),
        "loadShareManifest" => {
            let manifest = api::load_share_manifest(&p.share_id)?
                .as_ref()
                .map(crate::shares_json::ShareManifestJson::from);
            ok(manifest)
        }
        other => Err(format!("method not routed to share-id methods: {other}")),
    }
}

const WEB_LOCAL_SHARE_ROOT_UNSUPPORTED: &str =
    "server-local share roots are not supported over the web transport";

fn reject_web_share_root(root: Option<&str>) -> Result<(), String> {
    if root.is_some() {
        return Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into());
    }
    Ok(())
}

/// Broadcast + DM message history and sends.
fn messages(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "loadBroadcastMessages" => {
            let p: LimitParams = parse(params)?;
            json(api::load_broadcast_messages(p.limit))
        }
        "previewLine" => {
            let p: PreviewLineParams = parse(params)?;
            ok(crate::mobile_api::preview_line(&p.value))
        }
        "shortIdTail" => {
            let p: ShortIdTailParams = parse(params)?;
            ok(crate::mobile_api::short_id_tail(&p.id, p.max))
        }
        "loadDmMessages" => {
            let p: PeerLimitParams = parse(params)?;
            json(api::load_dm_messages(p.peer_id, p.limit))
        }
        "deleteMessage" => {
            let p: DeleteMessageParams = parse(params)?;
            json(api::delete_message(p.message_id, p.is_group))
        }
        "editMessage" => {
            let p: EditMessageParams = parse(params)?;
            json(api::edit_message(p.message_id, p.is_group, &p.content))
        }
        "sendTyping" => {
            let p: TypingParams = parse(params)?;
            json(api::send_typing(p.peer_id, p.is_typing))
        }
        "toggleReaction" => {
            let p: ReactionParams = parse(params)?;
            json(api::toggle_reaction(p.msg_id, p.emoji))
        }
        "getReactions" => {
            let p: MsgIdParams = parse(params)?;
            ok(api::get_reactions(&p.msg_id))
        }
        "validateEmoji" => {
            let p: EmojiParams = parse(params)?;
            ok(api::validate_emoji(&p.emoji))
        }
        "saveOutgoingBroadcast" => {
            let p: SendParams = parse(params)?;
            json(mobile_node::save_outgoing_broadcast_attached(
                p.content,
                p.attachment,
                p.reply_to,
            ))
        }
        "saveOutgoingDm" => {
            let p: SendDmParams = parse(params)?;
            json(mobile_node::save_outgoing_dm_attached(
                p.peer_id,
                p.content,
                p.attachment,
                p.reply_to,
            ))
        }
        "saveIncomingMessage" => {
            let p: SaveIncomingParams = parse(params)?;
            json(api::save_incoming_message(api::SaveIncomingMessageParams {
                content: p.content,
                peer_id: p.peer_id,
                is_direct: p.is_direct,
                nickname: p.nickname,
                latency: p.latency,
                msg_id: p.msg_id,
                reply_to: p.reply_to,
                attachment: p.attachment,
                encrypted: p.encrypted,
            }))
        }
        other => Err(format!("method not routed to messages: {other}")),
    }
}

/// Group lifecycle and group chat.
fn groups(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "createGroup" => {
            let p: NameParams = parse(params)?;
            json(api::create_group(&p.name))
        }
        "listGroups" => json(api::list_groups()),
        "loadGroupMessages" => {
            let p: GroupLimitParams = parse(params)?;
            json(api::load_group_messages(p.group_id, p.limit))
        }
        "saveOutgoingGroup" => {
            let p: SendGroupParams = parse(params)?;
            json(mobile_node::save_outgoing_group_attached(
                p.group_id,
                p.content,
                p.attachment,
                p.reply_to,
            ))
        }
        "acceptGroupInvite" => {
            let p: GroupIdParams = parse(params)?;
            json(api::accept_group_invite(p.group_id))
        }
        "deleteGroup" => {
            let p: GroupIdParams = parse(params)?;
            json(api::delete_group(p.group_id))
        }
        other => Err(format!("method not routed to groups: {other}")),
    }
}

/// Shared user-facing notice strings.
fn error_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        error: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.error))
}

fn name_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        name: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.name))
}

fn display_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        display_name: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.display_name))
}

fn is_notice_method(method: &str) -> bool {
    matches!(
        method,
        "groupCreateFailedNotice"
            | "groupJoinedNotice"
            | "groupInviteFailedNotice"
            | "directInviteGenerateFailedNotice"
            | "directInviteCopiedNotice"
            | "directInviteNotAcceptedNotice"
            | "locationTrackLoadFailedNotice"
            | "locationTrackExportFailedNotice"
            | "settingsNotificationNotSavedNotice"
            | "settingsDhtModeNotSavedNotice"
            | "settingsDhtAddressesNotSavedNotice"
            | "settingsThemeNotSavedNotice"
            | "networkPeerSavedNotice"
            | "networkPeerNotSavedNotice"
            | "networkPeerNotRemovedNotice"
            | "dialingPeerNotice"
            | "dialPeerFailedNotice"
            | "peerLookupStartedNotice"
            | "peerLookupFailedNotice"
            | "enterPeerIdToLookupNotice"
            | "locationSettingsLoadFailedNotice"
            | "locationShareFailedNotice"
            | "locationShareStopFailedNotice"
            | "friendRequestSentNotice"
            | "friendRequestSendFailedNotice"
            | "groupLeftNotice"
            | "groupLeaveFailedNotice"
            | "messageBodyEmptyNotice"
            | "noMessagesYetPlaceholder"
            | "serviceNotRunningPlaceholder"
            | "offlineLabel"
            | "noSharesYetPlaceholder"
            | "noShareManifestPlaceholder"
            | "shareManifestEmptyPlaceholder"
            | "noShareGrantsPlaceholder"
            | "shareNetworkNoPeersPlaceholder"
            | "shareDiscoveryNoPeersPlaceholder"
            | "shareDiscoveryNoOffersPlaceholder"
            | "shareLocalRootNotBound"
            | "noDmMessagesPlaceholder"
            | "noGroupMessagesPlaceholder"
            | "logsCopiedNotice"
            | "logsNothingToCopyNotice"
            | "logsCopyFailedNotice"
            | "messagesCopiedNotice"
            | "logsClearFailedNotice"
            | "messagesCopyFailedNotice"
            | "dmSendFailedNotice"
            | "groupSendFailedNotice"
            | "groupAttachmentSendFailedNotice"
            | "dmAttachmentSendFailedNotice"
            | "broadcastSendFailedNotice"
            | "broadcastAttachmentSendFailedNotice"
            | "callStartFailedNotice"
            | "deviceIntroSendFailedNotice"
            | "messageEditFailedNotice"
            | "messageDeleteFailedNotice"
            | "messageDeleteSummaryNotice"
            | "shareDeleteFailedNotice"
            | "shareDeletedNotice"
            | "shareCreateFailedNotice"
            | "shareCreatedNotice"
            | "shareBindFolderFailedNotice"
            | "shareClearFolderFailedNotice"
            | "shareSnapshotFailedNotice"
            | "shareAddFilesFailedNotice"
            | "shareBindFolderRequiredNotice"
            | "shareUploadNoBytesNotice"
            | "sharePickFolderFailedNotice"
            | "sharePickFilesFailedNotice"
            | "shareUploadFileFailedNotice"
            | "sharePublishFailedNotice"
            | "shareInitialRevisionNoPreviousNotice"
            | "shareManifestRefreshRequiredNotice"
            | "sharePublishPeerRequiredNotice"
            | "shareRenamePeerRequiredNotice"
            | "shareManifestStaleForPublishNotice"
            | "shareManifestEmptyNotice"
            | "shareRevisionSubmittedNotice"
            | "sharePublishSelectFilesHint"
            | "shareVisibilityNotice"
            | "shareRenameSubmittedNotice"
            | "shareSnapshotSubmittedNotice"
            | "shareDeletionSubmittedNotice"
            | "shareManifestRequestedNotice"
            | "shareManifestRequestFailedNotice"
            | "shareReadvertisedNotice"
            | "shareReadvertiseFailedNotice"
            | "shareOfferBuildFailedNotice"
            | "shareDiscoveryRequestedNotice"
            | "shareDiscoveryRequestFailedNotice"
            | "shareDiscoveredAddedNotice"
            | "shareDiscoveredAddFailedNotice"
            | "shareVisibilityChangeFailedNotice"
            | "shareGrantSetFailedNotice"
            | "shareGrantRevokeFailedNotice"
    )
}
fn peer_action_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "dialingPeerNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                address: String,
            }
            let p: P = parse(params)?;
            ok(api::dialing_peer_notice(&p.address))
        }
        "dialPeerFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                address: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::dial_peer_failed_notice(&p.address, &p.error))
        }
        "peerLookupStartedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::peer_lookup_started_notice(&p.peer_id))
        }
        "peerLookupFailedNotice" => error_notice(params, api::peer_lookup_failed_notice),
        "enterPeerIdToLookupNotice" => ok(api::enter_peer_id_to_lookup_notice()),
        "locationSettingsLoadFailedNotice" => {
            error_notice(params, api::location_settings_load_failed_notice)
        }
        "locationShareFailedNotice" => error_notice(params, api::location_share_failed_notice),
        "locationShareStopFailedNotice" => {
            error_notice(params, api::location_share_stop_failed_notice)
        }
        "friendRequestSentNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::friend_request_sent_notice(&p.peer_id))
        }
        "friendRequestSendFailedNotice" => {
            error_notice(params, api::friend_request_send_failed_notice)
        }
        _ => Err(format!("unknown method: {method}")),
    }
}

fn settings_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "networkPeerSavedNotice" => ok(api::network_peer_saved_notice()),
        "settingsNotificationNotSavedNotice" => {
            error_notice(params, api::settings_notification_not_saved_notice)
        }
        "settingsDhtModeNotSavedNotice" => {
            error_notice(params, api::settings_dht_mode_not_saved_notice)
        }
        "settingsDhtAddressesNotSavedNotice" => {
            error_notice(params, api::settings_dht_addresses_not_saved_notice)
        }
        "settingsThemeNotSavedNotice" => error_notice(params, api::settings_theme_not_saved_notice),
        "networkPeerNotSavedNotice" => error_notice(params, api::network_peer_not_saved_notice),
        "networkPeerNotRemovedNotice" => error_notice(params, api::network_peer_not_removed_notice),
        _ => Err(format!("unknown method: {method}")),
    }
}

fn location_track_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "locationTrackLoadFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::location_track_load_failed_notice(&p.peer_id, &p.error))
        }
        "locationTrackExportFailedNotice" => {
            error_notice(params, api::location_track_export_failed_notice)
        }
        _ => Err(format!("unknown method: {method}")),
    }
}

fn is_placeholder_notice(method: &str) -> bool {
    matches!(
        method,
        |"messageBodyEmptyNotice"| "noMessagesYetPlaceholder"
            | "serviceNotRunningPlaceholder"
            | "offlineLabel"
            | "noSharesYetPlaceholder"
            | "noShareManifestPlaceholder"
            | "shareManifestEmptyPlaceholder"
            | "noShareGrantsPlaceholder"
            | "shareNetworkNoPeersPlaceholder"
            | "shareDiscoveryNoPeersPlaceholder"
            | "shareDiscoveryNoOffersPlaceholder"
            | "shareLocalRootNotBound"
            | "noDmMessagesPlaceholder"
            | "noGroupMessagesPlaceholder"
            | "logsCopiedNotice"
            | "logsNothingToCopyNotice"
            | "logsCopyFailedNotice"
            | "logsClearFailedNotice"
            | "messagesCopyFailedNotice"
    )
}

fn placeholder_notices(method: &str) -> Result<Value, String> {
    match method {
        "messageBodyEmptyNotice" => ok(crate::fmt::message_body_empty_notice().to_owned()),
        "noMessagesYetPlaceholder" => ok(crate::fmt::no_messages_yet_placeholder().to_owned()),
        "serviceNotRunningPlaceholder" => {
            ok(crate::fmt::service_not_running_placeholder().to_owned())
        }
        "offlineLabel" => ok(crate::fmt::offline_label().to_owned()),
        "noSharesYetPlaceholder" => ok(crate::fmt::no_shares_yet_placeholder().to_owned()),
        "noShareManifestPlaceholder" => ok(crate::fmt::no_share_manifest_placeholder().to_owned()),
        "shareManifestEmptyPlaceholder" => {
            ok(crate::fmt::share_manifest_empty_placeholder().to_owned())
        }
        "noShareGrantsPlaceholder" => ok(crate::fmt::no_share_grants_placeholder().to_owned()),
        "shareNetworkNoPeersPlaceholder" => {
            ok(crate::fmt::share_network_no_peers_placeholder().to_owned())
        }
        "shareDiscoveryNoPeersPlaceholder" => {
            ok(crate::fmt::share_discovery_no_peers_placeholder().to_owned())
        }
        "shareDiscoveryNoOffersPlaceholder" => {
            ok(crate::fmt::share_discovery_no_offers_placeholder().to_owned())
        }
        "shareLocalRootNotBound" => ok(crate::fmt::share_local_root_not_bound().to_owned()),
        "noDmMessagesPlaceholder" => ok(crate::fmt::no_dm_messages_placeholder().to_owned()),
        "noGroupMessagesPlaceholder" => ok(crate::fmt::no_group_messages_placeholder().to_owned()),
        "logsCopiedNotice" => ok(crate::fmt::logs_copied_notice().to_owned()),
        "logsNothingToCopyNotice" => ok(crate::fmt::logs_nothing_to_copy_notice().to_owned()),
        "logsCopyFailedNotice" => ok(crate::fmt::logs_copy_failed_notice().to_owned()),
        "logsClearFailedNotice" => ok(crate::fmt::logs_clear_failed_notice().to_owned()),
        "messagesCopyFailedNotice" => ok(crate::fmt::messages_copy_failed_notice().to_owned()),
        _ => Err(format!("unknown method: {method}")),
    }
}

fn notices(method: &str, params: Value) -> Result<Value, String> {
    if is_placeholder_notice(method) {
        return placeholder_notices(method);
    }
    match method {
        "messagesCopiedNotice" => {
            #[derive(serde::Deserialize)]
            struct P {
                count: u32,
            }
            let p: P = parse(params)?;
            ok(api::messages_copied_notice(p.count))
        }
        "dmSendFailedNotice" => error_notice(params, crate::fmt::dm_send_failed_notice),
        "groupSendFailedNotice" => error_notice(params, crate::fmt::group_send_failed_notice),
        "groupAttachmentSendFailedNotice" => {
            error_notice(params, crate::fmt::group_attachment_send_failed_notice)
        }
        "dmAttachmentSendFailedNotice" => {
            error_notice(params, crate::fmt::dm_attachment_send_failed_notice)
        }
        "broadcastSendFailedNotice" => {
            error_notice(params, crate::fmt::broadcast_send_failed_notice)
        }
        "broadcastAttachmentSendFailedNotice" => {
            error_notice(params, crate::fmt::broadcast_attachment_send_failed_notice)
        }
        "callStartFailedNotice" => error_notice(params, crate::fmt::call_start_failed_notice),
        "deviceIntroSendFailedNotice" => {
            error_notice(params, crate::fmt::device_intro_send_failed_notice)
        }
        "deviceIntroSentNotice" => {
            #[derive(serde::Deserialize)]
            struct P {
                label: String,
            }
            let p: P = parse(params)?;
            ok(crate::fmt::device_intro_sent_notice(&p.label))
        }
        "messageEditFailedNotice" => error_notice(params, crate::fmt::message_edit_failed_notice),
        "messageDeleteFailedNotice" => {
            error_notice(params, crate::fmt::message_delete_failed_notice)
        }
        "messageDeleteSummaryNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                deleted: u32,
                failed: u32,
            }
            let p: P = parse(params)?;
            ok(api::message_delete_summary_notice(p.deleted, p.failed))
        }
        "groupCreateFailedNotice" => error_notice(params, crate::fmt::group_create_failed_notice),
        "groupJoinedNotice" => display_notice(params, crate::fmt::group_joined_notice),
        "groupInviteFailedNotice" => error_notice(params, crate::fmt::group_invite_failed_notice),
        "directInviteGenerateFailedNotice" => {
            error_notice(params, api::direct_invite_generate_failed_notice)
        }
        "directInviteCopiedNotice" => ok(api::direct_invite_copied_notice()),
        "directInviteNotAcceptedNotice" => {
            error_notice(params, api::direct_invite_not_accepted_notice)
        }
        "locationTrackLoadFailedNotice" | "locationTrackExportFailedNotice" => {
            location_track_notices(method, params)
        }
        "settingsNotificationNotSavedNotice"
        | "settingsDhtModeNotSavedNotice"
        | "settingsDhtAddressesNotSavedNotice"
        | "settingsThemeNotSavedNotice"
        | "networkPeerNotSavedNotice"
        | "networkPeerNotRemovedNotice"
        | "networkPeerSavedNotice" => settings_notices(method, params),
        "dialingPeerNotice"
        | "dialPeerFailedNotice"
        | "peerLookupStartedNotice"
        | "peerLookupFailedNotice"
        | "enterPeerIdToLookupNotice"
        | "locationSettingsLoadFailedNotice"
        | "locationShareFailedNotice"
        | "locationShareStopFailedNotice"
        | "friendRequestSentNotice"
        | "friendRequestSendFailedNotice" => peer_action_notices(method, params),
        "groupLeftNotice" => display_notice(params, crate::fmt::group_left_notice),
        "groupLeaveFailedNotice" => error_notice(params, crate::fmt::group_leave_failed_notice),
        other => share_notices(other, params),
    }
}

fn share_submission_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "shareSnapshotSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                revision: u64,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_snapshot_submitted_notice(p.revision, &p.peer_id))
        }
        "shareDeletionSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                count: u64,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_deletion_submitted_notice(p.count, &p.peer_id))
        }
        "shareManifestRequestedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_manifest_requested_notice(&p.peer_id))
        }
        "shareManifestRequestFailedNotice" => ok(error_notice(
            params,
            api::share_manifest_request_failed_notice,
        )?),
        "shareReadvertisedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_readvertised_notice(&p.peer_id))
        }
        "shareReadvertiseFailedNotice" => {
            ok(error_notice(params, api::share_readvertise_failed_notice)?)
        }
        "shareOfferBuildFailedNotice" => {
            ok(error_notice(params, api::share_offer_build_failed_notice)?)
        }
        "shareDiscoveryRequestedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_discovery_requested_notice(&p.peer_id))
        }
        "shareDiscoveryRequestFailedNotice" => ok(error_notice(
            params,
            api::share_discovery_request_failed_notice,
        )?),
        "shareDiscoveredAddedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                name: String,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_discovered_added_notice(&p.name, &p.peer_id))
        }
        "shareDiscoveredAddFailedNotice" => ok(error_notice(
            params,
            api::share_discovered_add_failed_notice,
        )?),
        _ => Err(format!("unknown method: {method}")),
    }
}

fn share_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "shareSnapshotSubmittedNotice"
        | "shareDeletionSubmittedNotice"
        | "shareManifestRequestedNotice"
        | "shareManifestRequestFailedNotice"
        | "shareReadvertisedNotice"
        | "shareReadvertiseFailedNotice"
        | "shareOfferBuildFailedNotice"
        | "shareDiscoveryRequestedNotice"
        | "shareDiscoveryRequestFailedNotice"
        | "shareDiscoveredAddedNotice"
        | "shareDiscoveredAddFailedNotice" => share_submission_notices(method, params),
        "shareDeleteFailedNotice" => error_notice(params, api::share_delete_failed_notice),
        "shareDeletedNotice" => name_notice(params, api::share_deleted_notice),
        "shareCreateFailedNotice" => error_notice(params, api::share_create_failed_notice),
        "shareCreatedNotice" => name_notice(params, api::share_created_notice),
        "shareBindFolderFailedNotice" => error_notice(params, api::share_bind_folder_failed_notice),
        "shareClearFolderFailedNotice" => {
            error_notice(params, api::share_clear_folder_failed_notice)
        }
        "shareSnapshotFailedNotice" => error_notice(params, api::share_snapshot_failed_notice),
        "shareAddFilesFailedNotice" => error_notice(params, api::share_add_files_failed_notice),
        "shareBindFolderRequiredNotice" => ok(api::share_bind_folder_required_notice()),
        "shareUploadNoBytesNotice" => ok(api::share_upload_no_bytes_notice()),
        "sharePickFolderFailedNotice" => error_notice(params, api::share_pick_folder_failed_notice),
        "sharePickFilesFailedNotice" => error_notice(params, api::share_pick_files_failed_notice),
        "shareUploadFileFailedNotice" => error_notice(params, api::share_upload_file_failed_notice),
        "sharePublishFailedNotice" => error_notice(params, api::share_publish_failed_notice),
        "shareInitialRevisionNoPreviousNotice" => {
            ok(api::share_initial_revision_no_previous_notice())
        }
        "shareManifestRefreshRequiredNotice" => ok(api::share_manifest_refresh_required_notice()),
        "sharePublishPeerRequiredNotice" => ok(api::share_publish_peer_required_notice()),
        "shareRenamePeerRequiredNotice" => ok(api::share_rename_peer_required_notice()),
        "shareManifestStaleForPublishNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                share_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_manifest_stale_for_publish_notice(&p.share_id))
        }
        "shareManifestEmptyNotice" => ok(api::share_manifest_empty_notice()),
        "shareRevisionSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                revision: u64,
            }
            let p: P = parse(params)?;
            ok(api::share_revision_submitted_notice(p.revision))
        }
        "shareVisibilityNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                kind: String,
                public_write: bool,
            }
            let p: P = parse(params)?;
            ok(api::share_visibility_notice(&p.kind, p.public_write))
        }
        "shareRenameSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                old_path: String,
                new_path: String,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_rename_submitted_notice(
                &p.old_path,
                &p.new_path,
                &p.peer_id,
            ))
        }
        "shareVisibilityChangeFailedNotice" => {
            error_notice(params, api::share_visibility_change_failed_notice)
        }
        "shareGrantSetFailedNotice" => error_notice(params, api::share_grant_set_failed_notice),
        "shareGrantRevokeFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                user_id: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::share_grant_revoke_failed_notice(&p.user_id, &p.error))
        }
        other => Err(format!("method not routed to notices: {other}")),
    }
}
/// Nicknames, user identity, and the device-binding exchange (lane §11).
fn identity(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "setSelfNickname" => {
            let p: NameParams = parse(params)?;
            json(api::set_self_nickname(&p.name))
        }
        "setPeerLocalNickname" => {
            let p: PeerNickParams = parse(params)?;
            json(api::set_peer_local_nickname(&p.peer_id, &p.nickname))
        }
        "setContactNickname" => {
            let p: ContactNicknameParams = parse(params)?;
            json(api::set_contact_nickname(p.contact_user_id, p.nickname))
        }
        "validateNickname" => {
            let p: NameParams = parse(params)?;
            ok(api::validate_nickname(&p.name))
        }
        "networkSizeLabel" => {
            let p: PeerCountParams = parse(params)?;
            ok(api::network_size_label(p.peer_count))
        }
        "getMyUserId" => json(api::get_my_user_id()),
        "sendDeviceBindingIntro" => {
            let p: PeerIdParams = parse(params)?;
            json(api::send_device_binding_intro(p.peer_id))
        }
        "acceptDeviceBinding" => {
            let p: DeviceBindingParams = parse(params)?;
            json(api::accept_device_binding(p.peer_id, p.device_pubkey))
        }
        "getUserDevices" => {
            let p: UserIdParams = parse(params)?;
            json(api::get_user_devices(p.user_id))
        }
        "sendFriendRequest" => {
            let p: PeerIdParams = parse(params)?;
            json(api::send_friend_request(p.peer_id))
        }
        "respondFriendRequest" => {
            let p: FriendRequestDecisionParams = parse(params)?;
            json(api::respond_friend_request(
                p.request_id,
                p.responder,
                p.accepted,
            ))
        }
        other => Err(format!("method not routed to identity: {other}")),
    }
}

/// Contacts roster, contacts sorting, and call signaling.
fn contacts_calls(method: &str, params: Value) -> Result<Value, String> {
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
        "sortDevices" => {
            let p: SortDevicesParams = parse(params)?;
            ok(mobile_api::sort_devices(p.devices))
        }
        "filterContacts" => {
            let p: FilterContactsParams = parse(params)?;
            ok(mobile_api::filter_contacts(p.contacts, p.query))
        }
        "startCall" => {
            let p: PeerIdParams = parse(params)?;
            json(api::start_call(p.peer_id))
        }
        "sendCallSignal" => {
            let p: CallSignalParams = parse(params)?;
            json(api::send_call_signal(p.peer_id, p.call_id, p.kind))
        }
        "startCallMedia" => {
            let p: StartCallMediaParams = parse(params)?;
            json(api::start_call_media(p.call_id, p.peer_id))
        }
        "stopCallMedia" => json(api::stop_call_media()),
        "sendCallMedia" => {
            let p: SendCallMediaParams = parse(params)?;
            json(api::send_call_media(p.call_id, p.pcm))
        }
        "setCallMediaMute" => {
            let p: CallMediaMuteParams = parse(params)?;
            json(api::set_call_media_mute(p.muted))
        }
        other => Err(format!("method not routed to contacts_calls: {other}")),
    }
}

/// Pure UI helpers — Rust is the single source of these rules (parity with
/// the TUI and the in-process FRB callers).
fn ui_helpers(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "formatTimeHhmm" => {
            let p: FormatTimeParams = parse(params)?;
            ok(mobile_api::format_time_hhmm(&p.dt))
        }
        "isAtBottom" => {
            let p: IsAtBottomParams = parse(params)?;
            ok(mobile_api::is_at_bottom(
                p.scroll_offset,
                p.total,
                p.visible,
            ))
        }
        "nameOrigin" => {
            let p: NameOriginParams = parse(params)?;
            ok(mobile_api::name_origin(
                p.local_nickname,
                p.received_nickname,
            ))
        }
        "messageSenderLabel" => {
            let p: MessageSenderLabelParams = parse(params)?;
            ok(mobile_api::message_sender_label(
                p.sender_nickname,
                p.peer_id,
                p.is_own,
            ))
        }
        "quotedHeader" => {
            let p: QuotedHeaderParams = parse(params)?;
            ok(mobile_api::quoted_header(p.reply))
        }
        "formatClipboardMessage" => {
            let p: FormatClipboardMessageParams = parse(params)?;
            ok(mobile_api::format_clipboard_message(
                mobile_api::FormatClipboardMessageParams {
                    sender_nickname: p.sender_nickname,
                    peer_id: p.peer_id,
                    is_own: p.is_own,
                    content: p.content,
                    edited: p.edited,
                    timestamp: p.timestamp,
                    reply: p.reply,
                    attachment_name: p.attachment_name,
                    attachment_size: p.attachment_size,
                },
            ))
        }
        "formatLogsForCopy" => {
            let p: FormatLogsForCopyParams = parse(params)?;
            ok(mobile_api::format_logs_for_copy(p.logs))
        }
        "editedMarker" => ok(mobile_api::edited_marker()),
        "replyDraft" => {
            let p: ReplyDraftParams = parse(params)?;
            ok(mobile_api::reply_draft(
                p.msg_id,
                p.sender_nickname,
                p.peer_id,
                p.content,
                p.attachment,
            ))
        }
        "setTheme" => {
            let p: ThemeParams = parse(params)?;
            json(api::set_theme(p.dark, &p.accent_name))
        }
        "setNotificationSettings" => {
            let p: NotificationSettingsParams = parse(params)?;
            json(api::set_notification_settings(p.sound, p.desktop))
        }
        other => Err(format!("method not routed to ui_helpers: {other}")),
    }
}

// --- Serialization + param helpers ---

/// Wrap a fallible FRB-surface result.
fn json<T: Serialize>(result: Result<T, String>) -> Result<Value, String> {
    serde_json::to_value(result?).map_err(|e| e.to_string())
}

/// Wrap an infallible value (pure helpers, void results).
fn ok<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

/// Build (but never persist) a revised manifest snapshot. Deletion and rename
/// share the same JSON response shape; Rust still owns the stored snapshot.
fn revise_share_manifest(method: &str, params: Value) -> Result<Value, String> {
    let manifest = if method == "reviseShareManifestForDeletion" {
        let p: WebReviseShareManifestForDeletionParams = parse(params)?;
        api::revise_share_manifest_for_deletion(api::ReviseShareManifestForDeletionParams {
            share_id: p.share_id,
            removed_paths: p.removed_paths,
        })?
    } else {
        let p: WebRenameShareManifestEntryParams = parse(params)?;
        api::revise_share_manifest_for_rename(api::RenameShareManifestEntryParams {
            share_id: p.share_id,
            old_path: p.old_path,
            new_path: p.new_path,
        })?
    };
    json(Ok(crate::shares_json::ShareManifestJson::from(&manifest)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn start_node_params_accept_dart_object_shape() {
        // HttpNodeApi sends `{'dbPath': dbPath}`, matching FRB's named arg.
        let p: StartNodeParams = parse(json!({"dbPath": "/tmp/p2p-test.db"})).expect("object");
        assert_eq!(p.db_path, "/tmp/p2p-test.db");
    }

    #[test]
    fn start_node_params_reject_old_bare_string_shape() {
        // The previous web arm parsed a bare String, which is not what any
        // frontend sends — keep the mismatch documented so it cannot regress.
        assert!(parse::<StartNodeParams>(json!("/tmp/p2p-test.db")).is_err());
    }

    #[test]
    fn location_methods_are_routed_and_validate_params() {
        // Every method here takes parameters, so Null is a safe probe that each
        // is reachable through the shared dispatcher (the no-arg methods are
        // covered by the drift list in `web::mod`).
        for method in [
            "buildLocationMessage",
            "locationMessageUrl",
            "locationSessionActive",
            "locationSendDue",
            "locationQueryDue",
            "loadLocationTrack",
            "locationGpx",
            "locationTrackUrl",
            "locationTrackPointRows",
            "sendLocationToDevices",
            "setLocationDefaults",
        ] {
            let err = dispatch(method, Value::Null).expect_err("missing params must fail");
            assert!(
                err.starts_with("invalid params:"),
                "{method}: unexpected error: {err}"
            );
        }
        let body = dispatch(
            "buildLocationMessage",
            json!({
                "latitude": 52.52, "longitude": 13.405, "accuracy": 12.5,
                "mode": "once", "durationSecs": null, "sensorIntervalSecs": 10,
                "sendIntervalSecs": 60, "motionGate": true,
                "sessionId": "s-1", "sequence": 1, "isFinal": false
            }),
        )
        .expect("body");
        assert!(
            body.as_str().is_some_and(|b| b.starts_with("[Location]")),
            "{body}"
        );

        let rows = dispatch(
            "locationTrackPointRows",
            json!({
                "points": [{
                    "latitude": 48.137, "longitude": 11.575, "accuracy": 15.0,
                    "timestampSecs": 1.0, "sequence": 2, "isFinal": true
                }]
            }),
        )
        .expect("rows");
        assert_eq!(
            rows,
            json!([{
                "coordinate": "48.13700, 11.57500",
                "detail": "±15 m · #2 · final"
            }])
        );
    }

    #[test]
    fn location_methods_are_not_duplicated_in_ui_helpers() {
        // `dispatch` routes every location name to `location()`. A copy in
        // `ui_helpers` would give one method two owners and let a future edit
        // silently change which policy path a web client reaches.
        for method in [
            "buildLocationMessage",
            "locationMessageUrl",
            "locationSessionActive",
            "locationSendDue",
            "locationQueryDue",
            "loadLocationTrack",
            "locationGpx",
            "locationTrackUrl",
            "locationTrackPointRows",
            "sendLocationToDevices",
            "setLocationDefaults",
        ] {
            let err = ui_helpers(method, Value::Null)
                .expect_err("location methods must stay out of ui_helpers");
            assert!(
                err.contains("not routed to ui_helpers"),
                "{method}: unexpected error: {err}"
            );
        }
    }

    #[test]
    fn share_methods_are_routed_and_validate_params() {
        // Parsing happens before any DB/node work, so `Null` is a safe probe
        // that every with-params share method is actually reachable.
        for method in [
            "createShare",
            "getShare",
            "bindShare",
            "deleteShare",
            "setShareVisibility",
            "listShareGrants",
            "setShareGrant",
            "removeShareGrant",
            "loadShareManifest",
            "reviseShareManifestForDeletion",
            "reviseShareManifestForRename",
            "saveShareManifest",
            "acceptShareOffer",
            "snapshotShare",
            "addFilesToShare",
            "addUploadedFileToShare",
            "requestPeerShares",
            "requestShareManifest",
            "readvertiseShare",
            "publishShareSnapshot",
        ] {
            let err = dispatch(method, Value::Null).expect_err("missing params must fail");
            assert!(
                err.starts_with("invalid params:"),
                "{method}: unexpected error: {err}"
            );
        }
    }

    #[test]
    fn web_share_roots_are_rejected_before_any_db_access() {
        let err = dispatch(
            "createShare",
            json!({"name": "Docs", "kind": "public", "publicWrite": false, "localRoot": "/srv/private"}),
        )
        .expect_err("a client must not pick a server directory");
        assert!(err.contains("server-local share roots"), "{err}");

        let err = dispatch(
            "bindShare",
            json!({"shareId": "s", "localRoot": "/srv/private"}),
        )
        .expect_err("binding a server directory must fail");
        assert!(err.contains("server-local share roots"), "{err}");

        // A null root is equally meaningless over the web: there is no local
        // folder to bind, and accepting it would clear a native binding.
        let err = dispatch("bindShare", json!({"shareId": "s", "localRoot": null}))
            .expect_err("a null share root must not clear a native binding");
        assert!(err.contains("server-local share roots"), "{err}");

        let err = dispatch(
            "snapshotShare",
            json!({"shareId": "s", "root": "/srv/private"}),
        )
        .expect_err("snapshotting a server directory must fail");
        assert!(err.contains("server-local share roots"), "{err}");

        let err = dispatch(
            "addFilesToShare",
            json!({"shareId": "s", "paths": ["/srv/private/a.txt"]}),
        )
        .expect_err("adding server-local files must fail over web transport");
        assert!(err.contains("server-local share roots"), "{err}");
    }

    #[test]
    fn web_manifest_writes_must_go_through_the_revision_checked_lane() {
        // The browser sends camelCase (see `shares_json.dart`). The DTO must
        // accept that shape with real values, then the arm rejects the raw
        // write regardless — parsing proves the boundary contract still works.
        let manifest = json!({
            "shareId": "s-42",
            "name": "Docs",
            "revision": 3,
            "entries": [{
                "path": "docs/readme.md",
                "fileId": "abc123",
                "size": 12,
                "mime": "text/markdown"
            }]
        });
        let parsed: crate::shares_json::ShareManifestJson =
            parse(json!({"shareId": "s-42", "manifest": manifest})["manifest"].clone())
                .expect("camelCase manifest parses at the web boundary");
        let domain = crate::shares::ShareManifest::from(parsed);
        assert_eq!(domain.share_id, "s-42");
        assert_eq!(domain.revision, 3);
        assert_eq!(domain.entries[0].file_id, "abc123");
        assert_eq!(domain.entries[0].size, 12);

        let err = dispatch(
            "saveShareManifest",
            json!({"shareId": "s-42", "manifest": manifest}),
        )
        .expect_err("the raw store write bypasses ACLs and revisions");
        assert!(err.contains("publishShareSnapshot"), "{err}");
    }

    #[test]
    fn deletion_revision_params_use_the_camel_case_web_shape() {
        let parsed: WebReviseShareManifestForDeletionParams = parse(json!({
            "shareId": "s-42",
            "removedPaths": ["docs/a.md", "docs/b.md"],
        }))
        .expect("camelCase params");
        assert_eq!(parsed.share_id, "s-42");
        assert_eq!(parsed.removed_paths, ["docs/a.md", "docs/b.md"]);
    }

    #[test]
    fn validate_emoji_uses_the_canonical_reaction_rule() {
        // Same rule as the TUI reaction editor and `toggle_reaction` on write.
        assert_eq!(
            dispatch("validateEmoji", json!({"emoji": "👍"})),
            Ok(json!(true))
        );
        assert_eq!(
            dispatch("validateEmoji", json!({"emoji": "  🎉  "})),
            Ok(json!(true))
        );
        assert_eq!(
            dispatch("validateEmoji", json!({"emoji": ""})),
            Ok(json!(false))
        );
        assert_eq!(
            dispatch("validateEmoji", json!({"emoji": "x".repeat(33)})),
            Ok(json!(false))
        );
    }

    #[test]
    fn location_dispatch_arms_accept_valid_params() {
        // Pure location helpers must not report "unknown method"/"not routed".
        let cases = [
            (
                "locationMessageUrl",
                json!({"content": "[Location] 1.0,2.0 (±5 m) @1000 https://x (once)"}),
            ),
            (
                "locationSendDue",
                json!({"lastSentAt": 1.0, "now": 2.0, "intervalSecs": 5}),
            ),
            (
                "locationQueryDue",
                json!({"lastQueryAt": 1.0, "now": 2.0, "intervalSecs": 5}),
            ),
            (
                "locationSessionActive",
                json!({"startedAt": 1.0, "mode": "once", "durationSecs": null, "now": 2.0}),
            ),
            ("locationTrackUrl", json!({"points": []})),
            ("locationTrackPointRows", json!({"points": []})),
        ];
        for (method, params) in cases {
            let result = dispatch(method, params);
            // Must be routed (not "unknown method" / "not routed").
            if let Err(err) = &result {
                assert!(
                    !err.starts_with("unknown method") && !err.contains("not routed"),
                    "{method} not routed: {err}"
                );
            }
        }
    }

    #[test]
    fn dispatches_new_placeholder_and_label_methods() {
        let cases = [
            (
                "noMessagesYetPlaceholder",
                json!(null),
                json!(crate::fmt::no_messages_yet_placeholder()),
            ),
            (
                "serviceNotRunningPlaceholder",
                json!(null),
                json!(crate::fmt::service_not_running_placeholder()),
            ),
            (
                "offlineLabel",
                json!(null),
                json!(crate::fmt::offline_label()),
            ),
            (
                "noDmMessagesPlaceholder",
                json!(null),
                json!(crate::fmt::no_dm_messages_placeholder()),
            ),
            (
                "noGroupMessagesPlaceholder",
                json!(null),
                json!(crate::fmt::no_group_messages_placeholder()),
            ),
            (
                "noSharesYetPlaceholder",
                json!(null),
                json!(crate::fmt::no_shares_yet_placeholder()),
            ),
            (
                "noShareManifestPlaceholder",
                json!(null),
                json!(crate::fmt::no_share_manifest_placeholder()),
            ),
            (
                "shareManifestEmptyPlaceholder",
                json!(null),
                json!(crate::fmt::share_manifest_empty_placeholder()),
            ),
            (
                "noShareGrantsPlaceholder",
                json!(null),
                json!(crate::fmt::no_share_grants_placeholder()),
            ),
            (
                "shareNetworkNoPeersPlaceholder",
                json!(null),
                json!(crate::fmt::share_network_no_peers_placeholder()),
            ),
            (
                "shareDiscoveryNoPeersPlaceholder",
                json!(null),
                json!(crate::fmt::share_discovery_no_peers_placeholder()),
            ),
            (
                "shareDiscoveryNoOffersPlaceholder",
                json!(null),
                json!(crate::fmt::share_discovery_no_offers_placeholder()),
            ),
            (
                "shareLocalRootNotBound",
                json!(null),
                json!(crate::fmt::share_local_root_not_bound()),
            ),
            (
                "emptySharesHintNeutral",
                json!({"hasDiscoveredOffers": false}),
                json!(crate::fmt::empty_shares_hint_neutral(false)),
            ),
            (
                "emptySharesHintNeutral",
                json!({"hasDiscoveredOffers": true}),
                json!(crate::fmt::empty_shares_hint_neutral(true)),
            ),
            (
                "shareLastEventLabel",
                json!({"notice": "share updated"}),
                json!("Last event: share updated"),
            ),
            (
                "messagesCopiedNotice",
                json!({"count": 2}),
                json!("2 messages copied"),
            ),
            ("unreadCountLabel", json!({"count": 0}), json!(null)),
            (
                "unreadCountLabel",
                json!({"count": 3}),
                json!("3 new messages"),
            ),
        ];
        for (method, params, expected) in cases {
            let value = dispatch(method, params).expect(method);
            assert_eq!(value, expected, "{method}");
        }
    }
}
