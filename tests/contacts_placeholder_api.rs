use p2p_app::api::notices;

#[test]
fn contacts_placeholder_strings_are_canonical() {
    assert_eq!(notices::no_contacts_yet_placeholder(), "No contacts yet.");
    assert_eq!(
        notices::no_contacts_match_placeholder(),
        "No contacts match."
    );
}
