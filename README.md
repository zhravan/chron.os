# Chronos

A local-first, open-source desktop companion for world clocks, calendars, and meeting reminders.

## Product direction

- Platforms: macOS, Windows, Linux
- Calendar providers: Google Calendar, Microsoft Outlook/365, Apple Calendar on macOS, and CalDAV where supported
- Notifications: native OS notifications plus an optional custom meeting popup
- Product scope: Clocker-style world clocks plus agenda and meeting assistance

## Current status

**Early foundation scaffold — not yet a usable calendar or reminder product.**

The `feat/foundation-scaffold` branch contains the initial Tauri 2 + React + TypeScript + Rust shell, a first visual world-clock screen, a minimal Rust command bridge, architecture decision records, and CI checks. The world-clock screen now supports a curated city/timezone search and persists pinned locations in a local SQLite database. Tray integration, arbitrary timezone lookup, reordering, and full platform lifecycle behavior are still to be implemented.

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

## Run the development preview

Prerequisites: Node.js 22+, Rust stable, and the Tauri system prerequisites for your operating system.

```bash
npm install
npm run dev
```

To run the desktop shell:

```bash
npm run tauri dev
```

To check the frontend:

```bash
npm run typecheck
npm run build
```

To check the Rust core:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

See the official [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for platform-specific system dependencies.

## Architecture decisions

See [docs/adr](docs/adr) for accepted decisions on the desktop shell, event model, provider adapters, reminder engine, credential storage, and Linux support.

## Roadmap

See [docs/ROADMAP.md](docs/ROADMAP.md) and the [GitHub issue tracker](https://github.com/zhravan/chron.os/issues).

## Scope exclusions for v1

- Calendar event creation/editing
- Hosted cross-device sync
- Mobile apps
- AI transcription, recording or summaries
- Team administration

## License

License is not yet selected. Add a LICENSE before accepting external contributions or publishing a stable release.
