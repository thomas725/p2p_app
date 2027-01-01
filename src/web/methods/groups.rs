//! Group web method dispatch.

use super::{json, parse};
use crate::{api, mobile_node};
use serde_json::Value;

use super::super::params::{
    GroupIdParams, GroupLimitParams, MarkGroupSeenParams, NameParams, SendGroupParams,
};

pub(super) fn groups(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "markGroupSeen" => {
            let p: MarkGroupSeenParams = parse(params)?;
            json(api::mark_group_seen(p.group_id, p.msg_id))
        }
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
