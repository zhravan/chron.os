# ADR-003: Calendar provider adapters and synchronization

- Status: Accepted for initial implementation
- Date: 2026-12-21

## Decision
Each calendar integration implements a provider contract and reports capabilities. The contract covers account lifecycle, calendar discovery, initial sync, incremental sync, deletion semantics, and typed errors. Provider-specific pagination, cursor state, rate limits, and auth details stay inside adapters.

Initial targets:
- Google Calendar API: desktop/public-client OAuth and incremental sync token.
- Microsoft Graph: desktop/public-client OAuth and calendar delta query.
- Apple EventKit: native macOS-only adapter.
- CalDAV: separate cross-platform adapter for tested servers/authentication modes, including a separately validated iCloud flow.

Calendar access is read-only in the first release. Do not embed client secrets in the desktop binary. Store refresh credentials in the OS credential vault. Never ask for an Apple Account primary password.

## Consequences
- New providers do not require provider-specific UI.
- Apple Calendar on macOS and iCloud CalDAV are distinct integrations.
- Support claims must be based on tested auth and sync behavior.
- Sync cursors are scoped to provider account, calendar, and query shape.
