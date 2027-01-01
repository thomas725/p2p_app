//! In-progress inbound attachment assembly.

use super::{files_dir, hash_bytes, insert_file_row, is_valid_file_id, store_path_for};
use color_eyre::eyre::{Context as _, eyre};

/// In-progress inbound transfer assembled chunk-by-chunk on the receiver.
///
/// Owned by the swarm handler (keyed by `file_id` in a process-wide map), so
/// partial progress survives the individual request/response round-trips. The
/// blob is appended to a temporary `.part` path inside [`files_dir`] and only
/// renamed into the store once the hash verifies against `file_id`.
#[derive(Debug, Clone)]
pub struct ReceivingFile {
    /// Content address the delivered bytes must match
    pub file_id: String,
    /// Original filename advertised by the sender
    pub name: String,
    /// MIME hint advertised by the sender
    pub mime: Option<String>,
    /// Expected byte length (from the metadata handshake)
    pub size: u64,
    /// Bytes received so far
    pub received: u64,
    /// Temporary in-progress path (finalized via [`ReceivingFile::finalize`])
    pub path: std::path::PathBuf,
}

impl ReceivingFile {
    /// Start assembling a transfer in the store directory.
    ///
    /// A partial left by a process killed mid-transfer is resumed here when
    /// it can be trusted: the in-memory receive map does not survive a
    /// restart, so a `.part` at this content address belongs to a dead
    /// transfer of the same content. Its length is chunk-aligned and within
    /// the advertised size, the bytes came from the same content-addressed
    /// pull — appending the remaining chunks reconstructs the exact blob and
    /// `finalize` still hash-verifies it. A misaligned (torn append) or
    /// oversized partial cannot be trusted and is discarded, restarting from
    /// chunk 0.
    ///
    /// # Errors
    /// Returns an error if `file_id` is not a canonical content address, the
    /// store directory cannot be created, or an untrusted partial cannot be
    /// removed.
    pub fn new(
        file_id: &str,
        name: &str,
        mime: Option<String>,
        size: u64,
    ) -> color_eyre::Result<Self> {
        if !is_valid_file_id(file_id) {
            return Err(eyre!("invalid attachment file id: {file_id:?}"));
        }
        let path = files_dir()?.join(format!("{file_id}.part"));
        let existing = std::fs::metadata(&path).map(|meta| meta.len()).ok();
        let received = match existing {
            Some(len) if len <= size && len % super::FILE_CHUNK_SIZE == 0 => len,
            _ => {
                // No partial, or one that cannot be trusted: start clean.
                match std::fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(e).wrap_err_with(|| {
                            format!(
                                "failed to discard stale attachment partial {}",
                                path.display()
                            )
                        });
                    }
                }
                0
            }
        };
        Ok(Self {
            file_id: file_id.to_string(),
            name: name.to_string(),
            mime,
            size,
            received,
            path,
        })
    }

    /// Append one chunk's bytes to the in-progress blob.
    ///
    /// # Errors
    /// Returns an error if the append fails.
    pub fn write_chunk(&mut self, data: &[u8]) -> color_eyre::Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .wrap_err("failed to open in-progress attachment")?;
        file.write_all(data)
            .wrap_err("failed to append attachment chunk")?;
        self.received = self
            .received
            .saturating_add(u64::try_from(data.len()).unwrap_or(u64::MAX));
        Ok(())
    }

    /// Whether every advertised byte has arrived.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.received >= self.size
    }

    /// Verify the assembled bytes hash to `file_id`, move them into the store,
    /// and record the `files` row (direction = received). On any mismatch the
    /// partial blob is removed. An empty file (size 0) needs no `.part` blob:
    /// the store entry is created directly.
    ///
    /// # Errors
    /// Returns an error if the blob is unreadable, the hash does not match, or
    /// the store/DB update fails.
    pub fn finalize(self) -> color_eyre::Result<String> {
        let store_path = store_path_for(&self.file_id)?;
        if self.size == 0 {
            // An empty file is still content: its address must be the SHA-256
            // of the empty byte string. Without this check a peer could claim
            // any content address with size 0 and get an empty blob stored
            // under it (poisoning the store and any future lookup/serve).
            let empty_id = hash_bytes(&[]);
            if empty_id != self.file_id {
                let _ = std::fs::remove_file(&self.path);
                return Err(eyre!(
                    "empty attachment hash mismatch (expected {}, got {empty_id})",
                    self.file_id
                ));
            }
            if !store_path.exists() {
                std::fs::write(&store_path, []).wrap_err_with(|| {
                    format!(
                        "failed to create empty attachment blob {}",
                        store_path.display()
                    )
                })?;
            }
            insert_file_row(
                &self.file_id,
                &self.name,
                self.size,
                self.mime.as_deref(),
                0,
                &store_path,
            )?;
            return Ok(store_path.display().to_string());
        }
        let data = std::fs::read(&self.path).wrap_err_with(|| {
            format!(
                "failed to read in-progress attachment {}",
                self.path.display()
            )
        })?;
        if hash_bytes(&data) != self.file_id {
            let _ = std::fs::remove_file(&self.path);
            return Err(eyre!(
                "attachment hash mismatch (expected {}, got {})",
                self.file_id,
                hash_bytes(&data)
            ));
        }
        std::fs::rename(&self.path, &store_path).wrap_err_with(|| {
            format!(
                "failed to finalize attachment {} -> {}",
                self.path.display(),
                store_path.display()
            )
        })?;
        insert_file_row(
            &self.file_id,
            &self.name,
            self.size,
            self.mime.as_deref(),
            0,
            &store_path,
        )?;
        Ok(store_path.display().to_string())
    }

    /// Drop the in-progress blob (transfer failed or was aborted).
    pub fn discard(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
