//! Single-instance database lock-file selection (production builds).

#[cfg(not(test))]
use color_eyre::eyre::Context as _;

/// Checks if a database file is locked by examining its lock file.
///
/// Production selection below scans the working directory for available
/// `SQLite` files; tests instead auto-select per-thread temp databases. With
/// the test build compiles this scanner out (its unit tests
/// are equally gated); otherwise it stays compiled so the unit tests can
/// exercise it directly.
#[cfg(not(test))]
pub(super) fn is_db_locked(lock_path: &std::path::Path) -> bool {
    use std::fs;

    if !lock_path.exists() {
        return false; // No lock file = available
    }

    if let Ok(content) = fs::read_to_string(lock_path) {
        if let Ok(other_pid) = content.trim().parse::<u32>() {
            if other_pid == 0 {
                let _ = fs::remove_file(lock_path);
                return false; // Empty/zero PID = unlocked/stale
            }
            #[cfg(target_os = "linux")]
            {
                let alive = std::path::Path::new(&format!("/proc/{other_pid}")).exists();
                if !alive {
                    let _ = fs::remove_file(lock_path);
                }
                alive
            }
            #[cfg(not(target_os = "linux"))]
            {
                true // Assume locked on non-Linux
            }
        } else {
            let _ = fs::remove_file(lock_path);
            false // Non-numeric content = stale/invalid lock
        }
    } else {
        let _ = fs::remove_file(lock_path);
        false // Unreadable lock is treated as stale and removed
    }
}

/// Tries to acquire the lock file for a database. Returns Ok if successful.
#[cfg(not(test))]
pub(super) fn try_acquire_lock(lock_path: &std::path::Path, pid: u32) -> Result<(), ()> {
    use std::fs;
    use std::io::Write;

    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(lock_path)
        .map(|mut f| {
            let _ = f.write_all(pid.to_string().as_bytes());
        })
        .map_err(|_| ())
}

/// Returns `true` if this process may use `url` as-is: there is no lock file,
/// the lock is stale (dead/zero/garbage PID), or the lock is already held by
/// this same process. Acquires the lock (or reclaims a stale one) as a side
/// effect when it returns `true`.
#[cfg(not(test))]
pub(super) fn can_own_lock(lock_path: &std::path::Path, pid: u32) -> bool {
    if !lock_path.exists() {
        return try_acquire_lock(lock_path, pid).is_ok();
    }
    if let Ok(content) = std::fs::read_to_string(lock_path) {
        if let Ok(other) = content.trim().parse::<u32>() {
            if other == pid {
                return true; // already ours
            }
            if other == 0 {
                let _ = std::fs::remove_file(lock_path);
                return try_acquire_lock(lock_path, pid).is_ok();
            }
            if !is_pid_alive(other) {
                let _ = std::fs::remove_file(lock_path);
                return try_acquire_lock(lock_path, pid).is_ok();
            }
            return false; // live foreign PID
        }
        // non-numeric content = stale/invalid lock
        let _ = std::fs::remove_file(lock_path);
        return try_acquire_lock(lock_path, pid).is_ok();
    }
    let _ = std::fs::remove_file(lock_path);
    try_acquire_lock(lock_path, pid).is_ok()
}

/// Best-effort check for whether a PID is still running.
#[cfg(not(test))]
pub(super) fn is_pid_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        // No portable liveness check; treat a numeric foreign PID as live so we
        // don't clobber another process's database.
        let _ = pid;
        true
    }
}

/// Derive a process-unique database filename next to `url`, e.g.
/// `/dir/p2p.db` -> `/dir/p2p-<pid>.db`. Used when the requested database is
/// already owned by another live process so the two instances keep distinct
/// identities (peer ids) and never contend on the same `SQLite` file.
#[cfg(not(test))]
pub(super) fn unique_db_variant(url: &str) -> String {
    let path = std::path::Path::new(url);
    let parent = path.parent().map(|p| p.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(
        || "sqlite".to_string(),
        |s| s.to_string_lossy().into_owned(),
    );
    let ext = path
        .extension()
        .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    let file = format!("{stem}-{}{ext}", std::process::id());
    match parent {
        Some(p) if !p.is_empty() => format!("{p}/{file}"),
        _ => file,
    }
}

/// Claim `url` for this process, returning the path it should actually open.
///
/// Creates a PID lock file so a concurrently auto-selecting process (such as
/// the TUI scanning the working directory) skips this database. If another
/// live process already owns `url`, returns a process-unique variant instead so
/// the two instances never share the same identity/peer id.
#[cfg(not(test))]
pub(super) fn claim_db_url_with_lock(url: &str) -> String {
    let pid = std::process::id();
    let lock_path = format!("{url}.lock");
    if can_own_lock(std::path::Path::new(&lock_path), pid) {
        return url.to_string();
    }
    let variant = unique_db_variant(url);
    let _ = try_acquire_lock(std::path::Path::new(&format!("{variant}.lock")), pid);
    variant
}

/// Finds the first unused `SQLite` database in the current working directory using lock files.
/// If none is available, creates a new database with the next sequential name.
#[cfg(not(test))]
pub(super) fn find_or_create_unused_db() -> color_eyre::Result<String> {
    use crate::logging::p2plog_debug;
    use std::fs;
    use std::process::id as getpid;

    let cwd = std::env::current_dir().wrap_err("failed to get current working directory")?;
    let pid = getpid();
    p2plog_debug(format!("[DB] cwd={} pid={}", cwd.display(), pid));

    // Collect existing .db files and check each immediately
    let mut db_files: Vec<_> = fs::read_dir(&cwd)
        .wrap_err("failed to read current directory")?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("db") {
                path.file_name().and_then(|n| n.to_str()).map(String::from)
            } else {
                None
            }
        })
        .collect();
    db_files.sort();

    // Cleanup pass: remove stale/invalid lock files across all known DB files.
    // This prevents long-term lock-file accumulation from prior crashed test runs.
    for db_file in &db_files {
        let lock_path = cwd.join(format!("{db_file}.lock"));
        let _ = is_db_locked(&lock_path);
    }

    // Check each db file in order, return first available
    for db_file in &db_files {
        let lock_path = cwd.join(format!("{db_file}.lock"));
        p2plog_debug(format!("[DB] checking {db_file}"));

        if is_db_locked(&lock_path) {
            p2plog_debug(format!("[DB]   {db_file} has active lock"));
            continue;
        }

        // Try to acquire lock (may fail if race)
        match try_acquire_lock(&lock_path, pid) {
            Ok(()) => {
                return Ok(cwd.join(db_file.clone()).to_string_lossy().into_owned());
            }
            Err(()) => {
                p2plog_debug(format!(
                    "[DB] lock for {db_file} already exists, trying next"
                ));
            }
        }
    }

    // All existing dbs locked or taken, create new one
    Ok(create_new_db(&db_files, &cwd, pid))
}

#[cfg(not(test))]
pub(super) fn create_new_db(db_files: &[String], cwd: &std::path::Path, pid: u32) -> String {
    use std::fs;
    use std::io::Write;

    let max_n = db_files
        .iter()
        .filter_map(|name| {
            let stem = name.trim_start_matches("sqlite_").trim_end_matches(".db");
            stem.parse::<u32>().ok()
        })
        .max()
        .unwrap_or(0);
    let mut candidate = format!("sqlite_{}.db", max_n.saturating_add(1));
    let mut attempts: u32 = 0;

    loop {
        if attempts > 1000 {
            return "sqlite.db".to_string(); // Give up
        }
        let lock_path = cwd.join(format!("{candidate}.lock"));
        if let Ok(mut f) = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&lock_path)
        {
            let _ = f.write_all(pid.to_string().as_bytes());
            return candidate;
        }
        attempts = attempts.saturating_add(1);
        candidate = format!("sqlite_{}.db", max_n.saturating_add(attempts));
    }
}
