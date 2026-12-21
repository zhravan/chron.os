# Google Calendar synchronization

Chronos keeps a local event cache and uses Google Calendar's incremental synchronization token per account, calendar and query shape.

## Behavior

- Calendar discovery uses the authenticated account's Calendar List API and follows all pages.
- Calendar selection is stored locally per connected Google account.
- Event sync follows every Events API page before committing any changes.
- The initial sync stores the complete snapshot and the provider's `nextSyncToken` in one SQLite transaction.
- Later syncs use the saved `syncToken`; changed events are upserted and cancelled/deleted events remove the matching local occurrence.
- The cursor key is `(account_id, local_calendar_id, query_fingerprint)`. A token is never reused across accounts, calendars, or query shapes.
- If Google rejects a cursor with HTTP 410, Chronos clears that cursor, performs a full sync, and replaces the old local snapshot only after all pages have been fetched successfully.
- Recurring masters and exceptions are retained separately. An exception's `originalStartTime` is part of its local identity so a moved or cancelled occurrence does not affect the series or a different occurrence.
- All-day events remain date-only and use an exclusive end date. Timed events are normalized to UTC while retaining the provider timezone when available.
- Google access tokens are refreshed before expiry. Rotated token material is written back to the OS credential vault; no token is returned to the React layer.
- Rate-limit, authentication, permission, network and invalid-cursor failures are translated into actionable app errors.

## Current limitations

- Sync is user-triggered from the calendar list; background scheduling and push notifications are not implemented.
- Event sync is currently a complete paged fetch in one operation. Large calendars may take time, but the local cache and cursor commit atomically.
- Cancelled/deleted occurrences are removed from the local cache rather than retained as visible cancellation tombstones.
- EventKit and Microsoft Graph adapters are separate future integrations.
