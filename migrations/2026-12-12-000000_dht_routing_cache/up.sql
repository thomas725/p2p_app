-- Startup routing hints discovered from the public Kademlia DHT.
-- Separate from `peers`/contacts: rows are never surfaced in Contacts/DM/group
-- pickers and never treated as p2p_app contacts.
CREATE TABLE dht_routing_cache (
    peer_id TEXT NOT NULL PRIMARY KEY,
    -- JSON array of multiaddr strings.
    addresses_json TEXT NOT NULL DEFAULT '[]',
    last_seen TEXT NOT NULL,
    last_success TEXT,
    source TEXT NOT NULL DEFAULT 'public_dht'
);

CREATE INDEX idx_dht_routing_cache_last_seen ON dht_routing_cache(last_seen);
