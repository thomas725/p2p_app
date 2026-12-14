//! Integration tests for group create/join/list/delete flow.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

use p2p_app::groups::{
    create_public_group, delete_group, ensure_group_for_invite, find_group, list_groups,
    list_groups_with_member_counts,
};
use p2p_app_test_support as test_utils;
use serial_test::serial;
use test_utils::with_test_db;

#[serial]
#[test]
fn create_public_group_is_idempotent_for_canonical_name() {
    with_test_db(|| {
        let first = create_public_group("Rust Room").unwrap();
        let second = create_public_group(" rust   room ").unwrap();

        assert_eq!(first.group_id, second.group_id);
        assert_eq!(first.display_name, "Rust Room");
        assert_eq!(second.display_name, "Rust Room");

        let groups = list_groups().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].group_id, first.group_id);
    });
}

#[serial]
#[test]
fn ensure_group_for_invite_materializes_and_is_idempotent() {
    with_test_db(|| {
        let invited = ensure_group_for_invite("invite-group-id").unwrap();
        let again = ensure_group_for_invite("invite-group-id").unwrap();

        assert_eq!(invited.group_id, "invite-group-id");
        assert_eq!(invited.display_name, "invite-group-id");
        assert_eq!(again.id, invited.id);

        let found = find_group("invite-group-id").unwrap().unwrap();
        assert_eq!(found.id, invited.id);
    });
}

#[serial]
#[test]
fn delete_group_removes_group_from_list() {
    with_test_db(|| {
        let group = create_public_group("Delete Me").unwrap();
        assert!(find_group(&group.group_id).unwrap().is_some());

        delete_group(&group.group_id).unwrap();

        assert!(find_group(&group.group_id).unwrap().is_none());
        assert_eq!(list_groups().unwrap().len(), 0);
        assert_eq!(list_groups_with_member_counts().unwrap().len(), 0);
    });
}
