# Chronos

A local-first, open-source desktop companion for world clocks, calendars, and meeting reminders.

## Product direction

- Platforms: macOS, Windows, Linux
- Calendar providers: Google Calendar, Microsoft Outlook/365, Apple Calendar on macOS, and CalDAV where supported
- Notifications: native OS notifications plus an optional custom meeting popup
- Product scope: Clocker-style world clocks plus agenda and meeting assistance

## Current status

**World clock foundation and remote calendar connections implemented.** Chronos includes an offline IANA timezone catalog, persisted pinned locations and labels, reorder controls, 12/24-hour preference, and a time-comparison slider. Google Calendar and Microsoft Graph account connections are available; native Apple EventKit integration is macOS-only and currently under validation.

The main window, local SQLite world-clock persistence, native tray menu, single-instance focus behavior, and OS autostart adapter are implemented in the Rust/Tauri shell. Closing the main window hides Chronos; use the tray's Quit action to stop the process. Linux tray behavior remains desktop-environment dependent and requires runtime validation.

## Principles

1. No mandatory Chronos account or hosted backend.
2. World clocks work offline.
3. Calendar providers are isolated behind adapters.
4. Rust core owns synchronization, reminder scheduling, persistence, and OS orchestration.
5. React is a presentation layer, not the source of truth for reminders.
6. Tokens live in the operating system credential store (Keychain, Credential Manager, or Linux Secret Service), never in plaintext SQLite or logs. Linux without Secret Service fails closed.
7. Timed instants are stored in UTC with IANA timezone identifiers retained; all-day events are date ranges.
8. Reminder jobs are durable and reconciled after startup, sync changes, sleep/resume, and timezone changes.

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

See [docs/adr](docs/adr) for accepted decisions on the desktop shell, event model, provider adapters, reminder engine, credential storage, Linux support, and desktop lifecycle.

See [docs/PLATFORM_SUPPORT.md](docs/PLATFORM_SUPPORT.md) for the current platform validation matrix, lifecycle contract, and credential-store behavior.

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


## Releases and versioning

Chronos releases use Semantic Versioning. See [docs/RELEASING.md](docs/RELEASING.md) for the version-bump rules, tag format, and automated cross-platform release process.
