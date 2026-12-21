-- Distinct cities may share an IANA timezone (e.g. Bengaluru and Mumbai).
CREATE TABLE world_clocks_v3 (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timezone_id TEXT NOT NULL,
    city_label TEXT NOT NULL,
    custom_label TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
INSERT INTO world_clocks_v3 (id, timezone_id, city_label, custom_label, sort_order, created_at)
SELECT id, timezone_id, city_label, custom_label, sort_order, created_at FROM world_clocks;
DROP TABLE world_clocks;
ALTER TABLE world_clocks_v3 RENAME TO world_clocks;
CREATE INDEX idx_world_clocks_sort_order ON world_clocks(sort_order, id);
CREATE TABLE IF NOT EXISTS clock_preferences (key TEXT PRIMARY KEY, value TEXT NOT NULL);
