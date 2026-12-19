use super::ok;
use serde_json::Value;

pub(super) fn is_placeholder_notice(method: &str) -> bool {
    matches!(
        method,
        |"messageBodyEmptyNotice"| "noMessagesYetPlaceholder"
            | "serviceNotRunningPlaceholder"
            | "offlineLabel"
            | "noSharesYetPlaceholder"
            | "emptyGroupListPlaceholder"
            | "noContactsYetPlaceholder"
            | "noContactsMatchPlaceholder"
            | "noFriendsYetPlaceholder"
            | "noPendingFriendRequestsPlaceholder"
            | "noDiscoveredPeersPlaceholder"
            | "noShareManifestPlaceholder"
            | "shareManifestEmptyPlaceholder"
            | "noShareGrantsPlaceholder"
            | "shareNetworkNoPeersPlaceholder"
            | "shareDiscoveryNoPeersPlaceholder"
            | "shareDiscoveryNoOffersPlaceholder"
            | "shareLocalRootNotBound"
            | "noDmMessagesPlaceholder"
            | "noGroupMessagesPlaceholder"
            | "logsEmptyNotice"
            | "logsCopiedNotice"
            | "logsNothingToCopyNotice"
            | "logsCopyFailedNotice"
            | "logsClearFailedNotice"
            | "messagesCopyFailedNotice"
    )
}

pub(super) fn placeholder_notices(method: &str) -> Result<Value, String> {
    match method {
        "messageBodyEmptyNotice" => ok(crate::fmt::message_body_empty_notice().to_owned()),
        "noMessagesYetPlaceholder" => ok(crate::fmt::no_messages_yet_placeholder().to_owned()),
        "serviceNotRunningPlaceholder" => {
            ok(crate::fmt::service_not_running_placeholder().to_owned())
        }
        "offlineLabel" => ok(crate::fmt::offline_label().to_owned()),
        "noSharesYetPlaceholder" => ok(crate::fmt::no_shares_yet_placeholder().to_owned()),
        "emptyGroupListPlaceholder" => ok(crate::fmt::empty_group_list_placeholder().to_owned()),
        "noContactsYetPlaceholder" => ok(crate::fmt::no_contacts_yet_placeholder().to_owned()),
        "noContactsMatchPlaceholder" => ok(crate::fmt::no_contacts_match_placeholder().to_owned()),
        "noFriendsYetPlaceholder" => ok(crate::fmt::no_friends_yet_placeholder().to_owned()),
        "noPendingFriendRequestsPlaceholder" => {
            ok(crate::fmt::no_pending_friend_requests_placeholder().to_owned())
        }
        "noDiscoveredPeersPlaceholder" => {
            ok(crate::fmt::no_discovered_peers_placeholder().to_owned())
        }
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
        "logsEmptyNotice" => ok(crate::fmt::logs_empty_notice().to_owned()),
        "logsCopiedNotice" => ok(crate::fmt::logs_copied_notice().to_owned()),
        "logsNothingToCopyNotice" => ok(crate::fmt::logs_nothing_to_copy_notice().to_owned()),
        "logsCopyFailedNotice" => ok(crate::fmt::logs_copy_failed_notice().to_owned()),
        "logsClearFailedNotice" => ok(crate::fmt::logs_clear_failed_notice().to_owned()),
        "messagesCopyFailedNotice" => ok(crate::fmt::messages_copy_failed_notice().to_owned()),
        _ => Err(format!("unknown method: {method}")),
    }
}
