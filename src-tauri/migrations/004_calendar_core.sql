-- Calendar core: account metadata, provider calendars, normalized event cache,
-- and cursor state. Secret material remains in the OS credential vault.

CREATE TABLE provider_accounts (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL CHECK (provider IN ('google', 'microsoft', 'caldav', 'apple_eventkit')),
    provider_subject_id TEXT NOT NULL,
    display_name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'connected'
        CHECK (status IN ('connected', 'reauth_required', 'disconnected', 'error')),
    last_authenticated_at TEXT,
    last_synced_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(provider, provider_subject_id)
);

CREATE TABLE calendars (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES provider_accounts(id) ON DELETE CASCADE,
    provider_calendar_id TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    color TEXT,
    access_role TEXT,
    is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0, 1)),
    is_selected INTEGER NOT NULL DEFAULT 1 CHECK (is_selected IN (0, 1)),
    sync_enabled INTEGER NOT NULL DEFAULT 1 CHECK (sync_enabled IN (0, 1)),
    sync_status TEXT NOT NULL DEFAULT 'pending'
        CHECK (sync_status IN ('pending', 'syncing', 'synced', 'error', 'reauth_required')),
    last_synced_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(account_id, provider_calendar_id)
);

CREATE TABLE events (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES provider_accounts(id) ON DELETE CASCADE,
    calendar_id TEXT NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    provider_event_id TEXT NOT NULL,
    occurrence_id TEXT NOT NULL DEFAULT '',
    recurring_event_id TEXT,
    title TEXT NOT NULL,
    description TEXT,
    start_at_utc TEXT,
    end_at_utc TEXT,
    start_date TEXT,
    end_date_exclusive TEXT,
    timezone_id TEXT,
    is_all_day INTEGER NOT NULL CHECK (is_all_day IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'confirmed'
        CHECK (status IN ('confirmed', 'tentative', 'cancelled')),
    response_status TEXT
        CHECK (response_status IS NULL OR response_status IN ('needs_action', 'accepted', 'declined', 'tentative', 'organizer')),
    location TEXT,
    meeting_url TEXT,
    provider_version TEXT,
    provider_updated_at TEXT,
    last_synced_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(account_id, calendar_id, provider_event_id, occurrence_id),
    CHECK (
        (is_all_day = 0 AND start_at_utc IS NOT NULL AND end_at_utc IS NOT NULL
            AND start_date IS NULL AND end_date_exclusive IS NULL
            AND end_at_utc > start_at_utc)
        OR
        (is_all_day = 1 AND start_date IS NOT NULL AND end_date_exclusive IS NOT NULL
            AND start_at_utc IS NULL AND end_at_utc IS NULL
            AND end_date_exclusive > start_date)
    )
);

CREATE INDEX idx_events_calendar_start ON events(calendar_id, start_at_utc, start_date);
CREATE INDEX idx_events_account_updated ON events(account_id, provider_updated_at);

-- Cursor identity includes the account, calendar and query fingerprint. A cursor
-- from one calendar/query must never be reused for another.
CREATE TABLE sync_cursors (
    account_id TEXT NOT NULL REFERENCES provider_accounts(id) ON DELETE CASCADE,
    calendar_id TEXT NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    query_fingerprint TEXT NOT NULL,
    cursor TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(account_id, calendar_id, query_fingerprint)
);
