# Chronos Product Requirements Document

Status: Draft for implementation planning. Platforms: macOS, Windows, Linux.

## Problem and promise
People working across timezones repeatedly need to know the local time of collaborators, understand upcoming commitments across calendars, and be reminded when to prepare for and join meetings. Chronos is a quiet desktop companion for world clocks, a unified agenda, and reliable meeting reminders.

## Target users
- People working with colleagues or customers in multiple timezones
- Remote workers and developers with meeting-heavy schedules
- Users who prefer lightweight desktop utilities and local-first software

## Core journeys
### First run
1. Launch without creating a Chronos account.
2. Use local time and world clocks immediately.
3. Optionally add cities.
4. Optionally connect calendar providers.
5. Select calendars to monitor.
6. Configure default reminders and notification surfaces.

### Calendar connection
1. Select Google, Microsoft, Apple Calendar (macOS) or a supported CalDAV server.
2. Complete provider-native authorization.
3. Store credentials in the OS credential vault.
4. Discover calendars and select which to sync.
5. Perform initial sync, then incremental sync where supported.
6. Show sync status and recoverable errors.

### Meeting reminder
1. A provider event is normalized and stored locally.
2. User rules generate persistent reminder jobs.
3. Native notification and/or optional custom popup is delivered.
4. User can join, snooze, or dismiss.
5. Event edits/cancellation reconcile pending jobs.

## Functional requirements
### World clock
- Add, edit, reorder and remove clocks.
- Search by city and IANA timezone.
- Display time, date, UTC offset and optional custom label.
- Support 12/24-hour preference.
- Compare multiple locations at a selected instant.
- Handle DST and date-line changes correctly.

### Calendar
- Support multiple provider accounts and calendars.
- Normalize events into a provider-independent model.
- Preserve provider/account/calendar/event identity.
- Handle timed and all-day events, recurrence, exceptions, cancellations and attendee response.
- Implement initial and incremental sync as supported by provider.
- Cache upcoming events for offline viewing.
- Keep v1 read-only.

### Agenda
- Show today's and upcoming events.
- Filter by provider account and calendar.
- Display event timezone and local time.
- Detect overlapping events.
- Open supported meeting links.

### Reminders
- Global defaults plus account/calendar/event overrides.
- Persist jobs before their trigger time.
- Stable idempotency keys prevent duplicates.
- Reschedule on event edits and cancel on cancellation/deletion.
- Support snooze and dismiss.
- Reconcile on app startup, provider sync, system resume and timezone change.
- Native OS notification baseline plus optional popup.

### Desktop
- System tray/menu-bar entry point.
- Launch at login where supported.
- Background core independent of React window lifecycle.
- Platform adapters for notifications, credentials, tray, autostart and lifecycle.

## Non-functional requirements
- No mandatory Chronos account or hosted service.
- No plaintext tokens in SQLite or logs.
- Least-privilege read-only calendar scopes initially.
- World clocks work offline.
- Cached agenda remains viewable offline with stale status.
- Time and reminder logic are testable without a GUI.
- Use timezone-aware types throughout.
- Keyboard navigation and screen-reader labels for core workflows.
- Telemetry disabled by default.

## Acceptance criteria for public beta
- World clock workflow works on all three OS families.
- Google and Microsoft connect and sync selected calendars.
- EventKit works on macOS with clear permissions.
- CalDAV support is advertised only for tested servers/auth methods.
- Move/cancel operations reconcile reminders correctly.
- Duplicate reminders are prevented across restart and repeated sync.
- Recovery is tested after process restart and system sleep/resume.
- Recurrence, DST and timezone boundary tests pass.
- Permission and provider failures are visible and recoverable.
- Privacy and data lifecycle are documented.

## Non-goals for v1
Calendar authoring/editing, hosted Chronos accounts, cross-device sync, mobile applications, AI transcription/recording, and team administration.
