# Chronos Delivery Roadmap

Milestones are outcome-based; calendar API and desktop notification unknowns must be validated with spikes before dates are committed.

## M0 — Definition
PRD, architecture, domain glossary, event model, UX flows and ADRs. Exit: high-risk assumptions recorded and reviewed.

## M1 — Desktop foundation
Tauri/React/Rust workspace and minimal app metadata bridge are scaffolded. Local SQLite initialization and the first world-clock migration are implemented. Remaining: app lifecycle, single-instance behavior, tray, secure credential-store abstraction, and platform capability diagnostics. Exit: launch, tray, open/close, restart and persistence work on macOS, Windows and Linux.

## M2 — World clock
Implemented in the offline world-clock feature branch: bundled IANA timezone catalog, pinned cities (including multiple cities sharing one timezone), custom labels, reorder, persisted 12/24-hour setting, comparison slider, and DST/date-line transition tests. Remaining: verify packaged desktop runtime and visual behavior on each supported OS.

## M3 — Calendar core + Google
In progress: provider-neutral event and provider contracts plus SQLite account/calendar/event/cursor schema are being established first. Next: Google desktop OAuth with PKCE, account/calendar discovery, initial and incremental sync, token refresh/revocation, idempotent transactional event/cursor persistence and sync diagnostics. Exit: idempotent sync, restart recovery and cursor invalidation handling.

## M4 — Microsoft + Apple providers
Microsoft Graph OAuth and delta sync, macOS EventKit adapter, CalDAV/iCloud authentication and sync spike, provider conformance tests. Exit: supported features and limitations documented per provider.

## M5 — Agenda
Day/upcoming views, account/calendar filters, meeting URL, timezone display, overlap and free-gap indicators, offline cache. Exit: provider-neutral presentation.

## M6 — Reminder engine
Rule precedence, durable job store, idempotency/reconciliation, native notifications, optional custom popup, join/snooze/dismiss, startup and resume recovery. Exit: edit/cancel/restart/duplicate-sync/sleep scenarios pass.

## M7 — Hardening
Recurrence and exception correctness, DST/timezone tests, offline/rate-limit behavior, accessibility, credential/privacy audit and OS integration matrix. Exit: P0 acceptance evidence on supported targets.

## M8 — Public beta
Installers, signing/notarization where appropriate, Linux support matrix, setup/troubleshooting docs, privacy/data lifecycle, contributor guide, issue templates and release notes.

## Scope guard
Do not start event editing, hosted sync, AI features or mobile applications until the persistent reminder engine is stable.
