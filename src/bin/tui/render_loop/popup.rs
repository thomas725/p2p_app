use super::super::state::AppState;

const PROMPT_CONFIRM_HINT: &str = "Confirm with y/Enter \u{b7} cancel with n/Esc";

pub(super) fn render_popup_text(state: &AppState) -> Option<String> {
    state
        .device_binding_prompt
        .as_ref()
        .map(|p| {
            let display = p2p_app::get_peer_display_name_or_short(&p.peer_id);
            format!(
                "Link device to my account?\n\
                 \nAllow {display} to join your account as a device?\n\
                 \nAccept with 'a' \u{b7} decline with 'd' or Esc"
            )
        })
        .or_else(|| {
            state.friend_request_prompt.as_ref().map(|p| {
                format!(
                    "{}\n\
                     \nAccept with 'a' \u{b7} decline with 'd' or Esc.",
                    p.notice
                )
            })
        })
        .or_else(|| {
            state.group_leave_prompt.as_ref().map(|p| {
                format!(
                    "Leave group \"{}\"?\n\
                     \nThis deletes the group and its history from this device. \
                     Other members keep their copy.\n\
                     \n{hint}",
                    p.display_name,
                    hint = PROMPT_CONFIRM_HINT,
                )
            })
        })
        .or_else(|| {
            state.delete_message_prompt.as_ref().map(|p| {
                format!(
                    "{}\n\
                     \n{}\n\
                     \n{}\n\
                     \n{hint}",
                    p2p_app::fmt::delete_message_confirm_title(1),
                    p.preview,
                    p2p_app::fmt::delete_message_confirm_body(),
                    hint = PROMPT_CONFIRM_HINT,
                )
            })
        })
        .or_else(|| {
            state.share_delete_prompt.as_ref().map(|p| {
                format!(
                    "Delete share \"{}\"?\n\
                     \nThis removes the share, its entries and grants from this device. \
                     Files in the bound folder and stored blobs are kept; peers that \
                     already accepted the share keep their copy.\n\
                     \n{hint}",
                    p.name,
                    hint = PROMPT_CONFIRM_HINT,
                )
            })
        })
        .or_else(|| {
            state.share_symlink_override_prompt.as_ref().map(|p| {
                format!(
                    "Allow symlinks for this file?\n\
                     \n{}\n\
                     \nThe selected path may read bytes from outside the apparent folder. \
                     Only continue if you trust this path.\n\
                     \n{hint}",
                    p.source,
                    hint = PROMPT_CONFIRM_HINT,
                )
            })
        })
        .or_else(|| call_overlay_text(state))
        .or_else(|| state.popup.clone())
}

pub(super) fn call_overlay_text(state: &AppState) -> Option<String> {
    let session = state.call_session.as_ref()?;
    if !session.is_active() {
        return None;
    }
    let peer = p2p_app::get_peer_display_name_or_short(&session.peer_id);
    match session.state {
        p2p_app::CallState::Ringing => Some(format!(
            "Incoming call from {peer}\n\
             \nAccept with 'a' \u{b7} decline with any other key"
        )),
        p2p_app::CallState::Calling => Some(format!(
            "Calling {peer} \u{2026}\n\
             \nCancel with 'c' or Esc"
        )),
        p2p_app::CallState::InCall => Some(state.call_media.audio_error.as_deref().map_or_else(
            || {
                format!(
                    "In call with {peer}\n\
                     \nMic: {} \u{b7} peer frames: {}\n\
                     'm' toggles mute \u{b7} Esc hangs up",
                    if state.call_media.muted {
                        "muted"
                    } else {
                        "on"
                    },
                    state.call_media.frames_received
                )
            },
            |error| {
                format!(
                    "In call with {peer}\n\
                     \nAudio unavailable: {error}\n\
                     Esc hangs up"
                )
            },
        )),
        p2p_app::CallState::Ended => None,
    }
}
