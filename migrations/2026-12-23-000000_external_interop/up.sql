CREATE TABLE IF NOT EXISTS external_contacts (
    id INTEGER PRIMARY KEY NOT NULL,
    transport TEXT NOT NULL,
    external_id TEXT NOT NULL,
    display TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE(transport, external_id)
);

CREATE TABLE IF NOT EXISTS external_messages (
    id INTEGER PRIMARY KEY NOT NULL,
    transport TEXT NOT NULL,
    external_id TEXT NOT NULL,
    direction TEXT NOT NULL,
    body TEXT NOT NULL,
    sent_at TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_external_messages_transport_external_id
    ON external_messages(transport, external_id);

CREATE TABLE IF NOT EXISTS tox_savedata (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    savedata BLOB NOT NULL,
    updated_at TEXT NOT NULL
);
