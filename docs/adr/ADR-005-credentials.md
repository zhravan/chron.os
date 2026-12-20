# ADR-005: OAuth credential storage

- Status: Accepted for initial implementation
- Date: 2026-12-21

## Decision
Store OAuth refresh tokens and provider secrets only in an OS-backed credential vault. SQLite stores an opaque credential reference and non-secret account metadata. Use platform secure storage where available (macOS Keychain, Windows Credential Manager/DPAPI-backed vault, Linux Secret Service). If secure storage is unavailable, fail closed for account connection or require an explicit documented user decision; never silently fall back to plaintext.

Use provider-approved desktop/public-client flows and PKCE where supported. Never embed client secrets in distributed binaries. Redact authorization headers, tokens, event descriptions, attendee details, and meeting URLs from logs.

## Consequences
- Credential storage needs platform integration tests.
- Linux headless environments may lack a credential service; explain this clearly.
- Disconnect deletes vault credentials and lets users choose whether to clear cached calendar data.
