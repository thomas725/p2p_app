CREATE TABLE IF NOT EXISTS tox_pending_msgv3 (
    msg_id_hex TEXT PRIMARY KEY NOT NULL,
    friend_number INTEGER NOT NULL,
    body TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_sent_at TEXT,
    attempts INTEGER NOT NULL DEFAULT 0
);
