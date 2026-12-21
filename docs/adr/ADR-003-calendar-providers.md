# ADR-003: Calendar provider adapters and synchronization

- Status: Accepted for initial implementation
- Date: 2026-12-21

## Decision
Each calendar integration implements a provider contract and reports capabilities. The contract covers account lifecycle, calendar discovery, initial sync, incremental sync, deletion semantics, and typed errors. Provider-specific pagination, cursor state, rate limits, and auth details stay inside adapters.

Initial targets:
- Google Calendar API: desktop/public-client OAuth and incremental sync token.
- Microsoft Graph: desktop/public-client OAuth with PKCE, per-calendar calendarView delta links, and a bounded rolling sync window (one year back through two years ahead).
- Microsoft Graph: desktop/public-client OAuth and calendar delta query.
- Apple EventKit: native macOS-only adapter.
- CalDAV: separate cross-platform adapter for tested servers/authentication modes, including a separately validated iCloud flow.

Calendar access is read-only in the first release. Do not embed client secrets in the desktop binary. Store refresh credentials in the OS credential vault. Never ask for an Apple Account primary password.

## Core contract

The Rust core defines a provider-neutral `CalendarProvider` interface. Adapters expose calendar discovery, initial sync, incremental sync and capability reporting through typed results. A sync batch contains normalized changed events, removed identities, the next cursor, pagination state and an explicit full-resync signal.

The coordinator must persist a batch's event changes and cursor in one SQLite transaction. Cursor identity is scoped by local account, local calendar and a stable query fingerprint. Provider-issued cursor values remain opaque and are never shared between calendars or query shapes.

The normalized event model distinguishes timed instants (UTC plus optional IANA timezone) from all-day date ranges (date-only start and exclusive end). Recurring instances retain occurrence identity. Provider adapters must not silently flatten cancellation or recurrence exceptions.

Microsoft Graph v1.0 calendarView delta is scoped to a calendar and fixed start/end range. The initial request uses a rolling window from one year before the initial sync date through two years after it; Graph encodes that range in its opaque delta link. Persist the complete delta link only after all pages have been applied with the event changes. If Graph invalidates the delta state, perform a full replacement sync for that calendar. Microsoft desktop sign-in uses the system browser, authorization code + PKCE, a loopback callback, delegated Calendars.Read and User.Read, and offline_access. Refresh tokens remain in the OS credential vault.

## Consequences
- New providers do not require provider-specific UI.
- Apple Calendar on macOS and iCloud CalDAV are distinct integrations.
- Support claims must be based on tested auth and sync behavior.
- Sync cursors are scoped to provider account, calendar, and query shape.


## Apple EventKit on macOS

Apple Calendar is a local provider, not an OAuth account. The macOS adapter uses EventKit's full calendar access, exposes only read-only operations, and maps events into the same normalized domain model as remote providers. It is compiled only for macOS; Windows and Linux retain explicit unsupported command responses and do not link EventKit.

EventKit does not provide a durable delta cursor through this adapter. Chronos therefore fetches a bounded snapshot (one year back through two years forward) and replaces the local event cache transactionally. The UI refreshes selected Apple calendars when the app regains focus and every five minutes while running. EventKit's store-changed notification is not currently exposed by the Rust binding; this polling/focus refresh is the documented fallback, not an instantaneous push notification.

The app bundle declares the macOS calendar usage descriptions and calendar entitlement. Permission revocation is surfaced as an actionable error directing the user to System Settings. Disconnecting removes only Chronos' local cached account/calendar/event data; it never deletes items from macOS Calendar.
