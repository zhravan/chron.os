# Chronos System Architecture

## Overview
Chronos is a local-first desktop application. Tauri hosts the desktop experience; React renders the UI; Rust owns domain logic, provider sync, persistence, reminder planning and platform orchestration. The UI is never the source of truth for reminders.

## Components
- UI: tray/menu-bar popover, agenda, world-clock manager, meeting popup, settings.
- Core: domain models, provider registry, sync coordinator, event normalization, reminder policy, persistent scheduler, notification dispatcher.
- Storage: SQLite for non-secret app data and event cache; OS credential vault for tokens.
- Platform adapters: tray, notifications, secure storage, login launch, sleep/resume, EventKit bridge on macOS.

## Event flow
1. Sync coordinator asks an adapter for changes.
2. Adapter normalizes provider data.
3. Event changes and sync cursor are committed transactionally.
4. Changed events trigger reminder reconciliation.
5. Reconciler computes desired jobs and persists inserts/updates/cancellations.
6. Due jobs dispatch through native and/or popup channels.
7. Delivery results are recorded for retry and deduplication.

## Provider contract
Each provider exposes authentication/restore, disconnect, calendar discovery, initial sync, incremental sync, capability reporting and typed errors. Sync results include changed events, removed identities, next cursor, full-resync requirement and rate-limit guidance. Cursor identity must be scoped to account, calendar and query shape.

## Event identity and recurrence
Use composite identity: provider + account + calendar + provider event + occurrence. Do not assume provider event IDs are globally unique. Preserve timed instants in UTC, IANA timezone, all-day date ranges, recurrence masters, occurrence exceptions, attendee response, cancellation state and provider version metadata. Never flatten recurring exceptions into a simple event list without retaining original identity.

## Reminder engine
Input: event, rule set and platform capabilities. Output: deterministic desired jobs with stable idempotency keys. Persist jobs before dispatch. Reconcile after startup, sync, resume and timezone changes. At-least-once internal dispatch with deduplication is more realistic than claiming exact delivery guarantees. Native OS delivery may work after app exit when scheduled with the OS; a custom popup requires an active logged-in desktop session and running app process.

## Time handling
- Timed events: UTC instant + retained IANA timezone.
- All-day events: date range, not midnight UTC.
- Recurrence: evaluate in the event's timezone.
- Test DST gaps/overlaps, date-line transitions, timezone changes and moved recurrence instances.

## Security
- Use provider-approved public desktop OAuth flows and PKCE where supported.
- Never embed client secrets in the distributed binary.
- Store refresh credentials in OS secure storage.
- Redact authorization headers, tokens, descriptions, attendees and meeting URLs from logs.
- Use read-only calendar permissions initially.
- Disconnect removes credentials and gives user a choice to delete local cache.
- Telemetry is opt-in, off by default.

## Platform boundaries
Tauri does not make all operating-system APIs equivalent. Tray, notification, credential, autostart, lifecycle and EventKit behavior must be isolated behind adapters. Linux behavior must be tested against named desktop environments and notification services.

## ADRs required
- ADR-001 desktop shell, process and lifecycle model
- ADR-002 event identity and recurrence model
- ADR-003 provider auth and sync contracts
- ADR-004 durable reminder scheduler and delivery semantics
- ADR-005 secure credential storage
- ADR-006 Linux notification and background strategy
