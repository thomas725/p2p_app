//! Pure UI/helper and small settings web method dispatch.

use super::{json, ok, parse};
use crate::{api, mobile_api};
use serde_json::Value;

use super::super::params::{
    FormatClipboardMessageParams, FormatLogsForCopyParams, FormatTimeParams, IsAtBottomParams,
    MessageSenderLabelParams, NameOriginParams, NotificationSettingsParams, QuotedHeaderParams,
    ReplyDraftParams, ThemeParams,
};

pub(super) fn ui_helpers(method: &str, params: Value) -> Result<Value, String> {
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
