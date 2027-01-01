//! Message/group-adjacent web method dispatch.

use super::{json, ok, parse};
use crate::{api, mobile_node};
use serde_json::Value;

use super::super::params::{
    AttachmentIsImageParams, DeleteMessageParams, DmSeenMessageIdsParams, EditMessageParams,
    EmojiParams, ExportChatTranscriptParams, LimitParams, MarkDmSeenParams, MsgIdParams,
    PeerLimitParams, PreviewLineParams, ReactionParams, SaveIncomingParams,
    SearchChatMessagesParams, SendDmParams, SendParams, ShortIdTailParams, TypingParams,
};

pub(super) fn messages(method: &str, params: Value) -> Result<Value, String> {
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
        "searchChatMessages" => {
            let p: SearchChatMessagesParams = parse(params)?;
            json(api::search_chat_messages(
                p.peer_id, p.group_id, p.query, p.limit,
            ))
        }
        "exportChatTranscript" => {
            let p: ExportChatTranscriptParams = parse(params)?;
            json(api::export_chat_transcript(p.peer_id, p.group_id, p.limit))
        }
        "markDmSeen" => {
            let p: MarkDmSeenParams = parse(params)?;
            json(api::mark_dm_seen(p.peer_id, p.msg_id))
        }
        "attachmentIsImage" => {
            let p: AttachmentIsImageParams = parse(params)?;
            ok(api::attachment_is_image(p.mime, p.name))
        }
        "dmSeenMessageIds" => {
            let p: DmSeenMessageIdsParams = parse(params)?;
            ok(api::dm_seen_message_ids(p.msg_ids))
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
