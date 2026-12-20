# Chronos

A local-first, open-source desktop companion for world clocks, calendars, and meeting reminders.

## Product direction

- Platforms: macOS, Windows, Linux
- Calendar providers: Google Calendar, Microsoft Outlook/365, Apple Calendar on macOS, and CalDAV where supported
- Notifications: native OS notifications plus an optional custom meeting popup
- Product scope: Clocker-style world clocks plus agenda and meeting assistance

## Status

Planning / greenfield. The repository currently has no application implementation. This README records the initial product direction.

## Principles

1. No mandatory Chronos account or hosted backend.
2. World clocks work offline.
3. Calendar providers are isolated behind adapters.
4. Rust core owns synchronization, reminder scheduling, persistence, and OS orchestration.
5. React is a presentation layer, not the source of truth for reminders.
6. Tokens live in the operating system credential store, never in plaintext SQLite or logs.
7. Timed instants are stored in UTC with IANA timezone identifiers retained; all-day events are date ranges.
8. Reminder jobs are durable and reconciled after startup, sync changes, sleep/resume, and timezone changes.

## Proposed stack

- Tauri 2 desktop shell
- React + TypeScript UI
- Rust application core
- SQLite local persistence
- Google Calendar API
- Microsoft Graph Calendar API
- EventKit native bridge for macOS Calendar
- CalDAV adapter for compatible servers, including tested iCloud flows
- OS credential vault for OAuth credentials

## Initial milestones

| Milestone | Outcome |
|---|---|
| M0 Definition | PRD, architecture decisions, event and UX models |
| M1 Foundation | Desktop shell, tray, SQLite, secure storage spike, CI matrix |
| M2 World clock | Search, pinned clocks, timezone comparison, offline support |
| M3 Calendar core | Unified event model and Google sync |
| M4 Providers | Microsoft, EventKit and CalDAV capability-tested adapters |
| M5 Agenda | Unified timeline, calendar filters, meeting links |
| M6 Reminders | Persistent scheduler, native notifications, popup and actions |
| M7 Hardening | DST, recurrence, restart, sleep/resume, offline and security tests |
| M8 Public beta | Packaging, docs, privacy review and release checklist |

## Scope exclusions for v1

- Calendar event creation/editing
- Hosted cross-device sync
- Mobile apps
- AI transcription, recording or summaries
- Team administration

## Repository layout (target)

```text
apps/desktop/
  src/                         # React UI
  src-tauri/src/
    domain/                    # Provider-independent models
    providers/                 # Google, Microsoft, EventKit, CalDAV
    sync/                      # Sync orchestration
    scheduler/                 # Persistent reminder engine
    notifications/             # Native + popup dispatch
    platform/                  # OS adapters
    storage/                   # SQLite repositories and migrations
packages/ui/
packages/shared-types/
docs/
```

See `docs/` for the detailed PRD, architecture, roadmap, data model, and UX flows. License is not yet selected; add a LICENSE before accepting external contributions or publishing a stable release.
