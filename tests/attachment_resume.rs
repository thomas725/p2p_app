//! Attachment-pull resume (files lane §12): a `.part` left by a killed
//! process is resumed from its last chunk instead of discarded, the next
//! chunk index follows the resumed progress, and the startup GC keeps
//! referenced partials alive as resumable progress.

use p2p_app::files::{FILE_CHUNK_SIZE, ReceivingFile, gc};
use p2p_app::messages::MessageMeta;
use p2p_app_test_support as test_utils;
use std::collections::HashSet;
use std::io::Write as _;
use std::time::{Duration, SystemTime};

fn chunk_len() -> usize {
    usize::try_from(FILE_CHUNK_SIZE).expect("chunk size fits usize")
}

fn write_partial(file_id: &str, bytes: &[u8]) {
    let path = p2p_app::files::files_dir()
        .expect("files dir")
        .join(format!("{file_id}.part"));
    let mut file = std::fs::File::create(&path).expect("create partial");
    file.write_all(bytes).expect("write partial");
}

/// Force a `.part`'s mtime past the GC grace window so the sweep's age gate
/// passes and the test exercises the reference/active gates only.
fn age_partial_beyond_grace(file_id: &str) {
    let path = p2p_app::files::files_dir()
        .expect("files dir")
        .join(format!("{file_id}.part"));
    let old = SystemTime::now()
        .checked_sub(Duration::from_secs(600))
        .expect("now minus 600s");
    std::fs::File::options()
        .write(true)
        .open(&path)
        .expect("open partial")
        .set_modified(old)
        .expect("backdate partial");
}

#[test]
fn resume_continues_from_a_chunk_aligned_partial() {
    test_utils::with_test_db(|| {
        let first: Vec<u8> = (0..chunk_len())
            .map(|i| u8::try_from(i % 251).unwrap())
            .collect();
        let second: Vec<u8> = vec![7u8; 1024];
        let file_id = {
            let mut all = first.clone();
            all.extend_from_slice(&second);
            p2p_app::files::hash_bytes(&all)
        };
        write_partial(&file_id, &first);

        let mut receiving =
            ReceivingFile::new(&file_id, "resumed.bin", None, FILE_CHUNK_SIZE + 1024)
                .expect("open with partial");
        assert_eq!(
            receiving.received, FILE_CHUNK_SIZE,
            "an aligned partial within the size resumes"
        );
        assert_eq!(
            receiving.received.div_euclid(FILE_CHUNK_SIZE),
            1,
            "the next chunk request must follow the resumed progress"
        );

        receiving.write_chunk(&second).expect("append tail");
        assert!(receiving.is_complete());
        let path = std::path::PathBuf::from(receiving.finalize().expect("finalize"));
        assert!(path.exists(), "the resumed blob lands in the store");
        assert!(
            !p2p_app::files::files_dir()
                .expect("files dir")
                .join(format!("{file_id}.part"))
                .exists(),
            "the partial is consumed by finalize"
        );
    });
}

#[test]
fn misaligned_or_oversized_partials_restart_from_zero() {
    test_utils::with_test_db(|| {
        let torn = p2p_app::files::hash_bytes(&[0u8; 3000]);
        write_partial(&torn, &[1u8; 100]); // not chunk-aligned
        let receiving = ReceivingFile::new(&torn, "torn.bin", None, FILE_CHUNK_SIZE * 2)
            .expect("open torn partial");
        assert_eq!(receiving.received, 0, "a torn append cannot be trusted");

        let payload = vec![2u8; 4096];
        let small = p2p_app::files::hash_bytes(&payload);
        write_partial(&small, &vec![2u8; chunk_len()]); // longer than the size
        let receiving = ReceivingFile::new(
            &small,
            "small.bin",
            None,
            u64::try_from(payload.len()).expect("payload len fits u64"),
        )
        .expect("open oversized partial");
        assert_eq!(
            receiving.received, 0,
            "a partial longer than the advertised size is discarded"
        );
    });
}

#[test]
fn gc_keeps_referenced_partials_and_sweeps_unreferenced_ones() {
    test_utils::with_test_db(|| {
        // A message row referencing a partial makes it resumable progress.
        let wanted = p2p_app::files::hash_bytes(&[3u8; 5000]);
        write_partial(&wanted, &vec![3u8; chunk_len()]);
        let attachment = p2p_app::files::MessageAttachment {
            file_id: wanted.clone(),
            name: "wanted.bin".to_string(),
            size: 5000,
            mime: None,
        };
        let meta = MessageMeta {
            attachment: Some(attachment),
            ..Default::default()
        };
        p2p_app::save_message_with_meta(
            "body",
            Some("peer-gc"),
            p2p_app::behavior::CHAT_TOPIC,
            true,
            Some("peer-gc"),
            meta,
        )
        .expect("save referencing message");

        // An unreferenced partial of the same age must be swept.
        let dead = p2p_app::files::hash_bytes(&[4u8; 6000]);
        write_partial(&dead, &vec![4u8; chunk_len()]);

        age_partial_beyond_grace(&wanted);
        age_partial_beyond_grace(&dead);

        let stats = gc(&HashSet::new(), p2p_app::files::GC_GRACE).expect("gc");
        assert_eq!(stats.incomplete_removed, 1, "only the dead partial goes");
        assert!(
            p2p_app::files::files_dir()
                .expect("files dir")
                .join(format!("{wanted}.part"))
                .exists(),
            "a referenced partial survives as resumable progress"
        );
        assert!(
            !p2p_app::files::files_dir()
                .expect("files dir")
                .join(format!("{dead}.part"))
                .exists(),
            "the unreferenced partial is reclaimed"
        );
    });
}
