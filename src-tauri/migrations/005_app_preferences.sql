-- Non-secret application configuration. OAuth client IDs are public identifiers,
-- not client secrets; refresh/access tokens remain in the OS credential vault.
CREATE TABLE app_preferences (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
