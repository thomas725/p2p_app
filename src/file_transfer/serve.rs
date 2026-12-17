//! Serve-side file-transfer request handling.

use crate::behavior::AppBehaviour;
use libp2p::swarm::Swarm;

/// Serve a transfer request from a peer who wants a blob we hold: answer
/// `"meta"` with the descriptor + chunking parameters, `"chunk"` with the
/// requested slice, or `"error"` for anything else.
pub(super) fn serve_file_transfer_request(
    request: &crate::FileTransfer,
    channel: libp2p::request_response::ResponseChannel<crate::FileTransferResponse>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let file_id = request.file_id.clone();
    let response = match request.kind.as_str() {
        "meta" => match crate::files::serve_file_meta(&file_id) {
            Some((name, size, mime)) => crate::FileTransferResponse {
                kind: "meta".to_string(),
                file_id,
                name: Some(name),
                size: Some(size),
                mime,
                total_chunks: Some(crate::files::total_chunks(size)),
                chunk_size: Some(crate::files::FILE_CHUNK_SIZE),
                ..Default::default()
            },
            None => crate::FileTransferResponse {
                kind: "error".to_string(),
                file_id,
                reason: Some("unknown file".to_string()),
                ..Default::default()
            },
        },
        "chunk" => {
            let chunk_index = request.chunk_index.unwrap_or_default();
            match crate::files::serve_chunk(&file_id, chunk_index) {
                Some(data) => crate::FileTransferResponse {
                    kind: "chunk".to_string(),
                    file_id,
                    chunk_index: Some(chunk_index),
                    data: Some(data),
                    ..Default::default()
                },
                None => crate::FileTransferResponse {
                    kind: "error".to_string(),
                    file_id: file_id.clone(),
                    reason: Some(format!("no chunk {chunk_index} for {file_id}")),
                    ..Default::default()
                },
            }
        }
        other => crate::FileTransferResponse {
            kind: "error".to_string(),
            file_id,
            reason: Some(format!("unknown file-transfer kind: {other}")),
            ..Default::default()
        },
    };
    let _ = swarm
        .behaviour_mut()
        .file_transfer
        .send_response(channel, response);
}
