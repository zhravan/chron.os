# ADR-005: OAuth credential storage

- Status: Accepted
- Date: 2026-12-21

## Decision

Store OAuth refresh tokens and provider secrets only in an OS-backed credential vault. SQLite stores an opaque credential reference and non-secret provider/account metadata. The Rust `CredentialVault` abstraction is backed by the `keyring` crate:

- macOS: Keychain Services.
- Windows: Windows Credential Manager.
- Linux: Secret Service over D-Bus.

Linux installations without an available/unlocked Secret Service must fail closed. Chronos does not fall back to plaintext files, environment variables, or SQLite. The app must surface a useful secure-store-unavailable error before allowing an account connection.

The vault API supports store, retrieve and delete operations. UI-facing commands expose store and disconnect; credential retrieval remains within the Rust core so tokens are not returned to the React layer. SQLite stores only an opaque UUID reference in `integration_credentials`.

Use provider-approved desktop/public-client flows and PKCE where supported. Never embed client secrets in distributed binaries. Redact authorization headers, bearer values, access/refresh/id tokens and client secrets before logging.

## Consequences

- OS credential-store integration tests must run on machines with an available secure backend; portable unit tests use an in-memory test implementation of the vault contract.
- Linux headless environments may lack a credential service; explain this clearly.
- Disconnect deletes the vault credential and removes its opaque reference. Cached calendar data remains a separate user choice.
- Secrets are never persisted in SQLite, and vault errors are returned without embedding secret material.
