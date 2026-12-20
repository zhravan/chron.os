CREATE TABLE IF NOT EXISTS world_clocks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timezone_id TEXT NOT NULL UNIQUE,
    city_label TEXT NOT NULL,
    custom_label TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_world_clocks_sort_order
    ON world_clocks(sort_order, id);
