use p2p_app::fmt::{
    share_bind_folder_failed_notice, share_clear_folder_failed_notice,
    share_grant_revoke_failed_notice, share_grant_set_failed_notice,
    share_visibility_change_failed_notice,
};

#[test]
fn share_folder_failure_notices_distinguish_bind_and_clear() {
    assert_eq!(
        share_bind_folder_failed_notice("bad path"),
        "Could not bind share folder: bad path"
    );
    assert_eq!(
        share_clear_folder_failed_notice("db locked"),
        "Could not clear share folder: db locked"
    );
}

#[test]
fn share_grant_and_visibility_failure_notices_are_canonical() {
    assert_eq!(
        share_visibility_change_failed_notice("denied"),
        "Could not change share visibility: denied"
    );
    assert_eq!(
        share_grant_set_failed_notice("unknown user"),
        "Could not set grant: unknown user"
    );
    assert_eq!(
        share_grant_revoke_failed_notice("user-2", "nope"),
        "Could not revoke user-2: nope"
    );
}
