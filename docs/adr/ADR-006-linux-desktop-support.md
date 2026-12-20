# ADR-006: Linux desktop support policy

- Status: Accepted for initial implementation
- Date: 2026-12-21

## Context
Linux desktops vary in tray protocol, notification daemon, webview dependencies, autostart conventions, and credential services.

## Decision
Treat Linux as a supported platform family, not a single uniform runtime. Initially test and document GNOME and KDE Plasma on supported Ubuntu LTS and Fedora releases. Use Tauri plugins or platform adapters for notifications, tray, autostart, and credential storage. Detect unavailable capabilities at runtime and explain them in settings/diagnostics.

Do not silently downgrade credential storage to plaintext. Do not promise identical popup or notification behavior across all desktop environments.

## Consequences
- Linux release notes include tested distributions and desktop environments.
- CI compilation is necessary but not sufficient; manual/VM integration testing is required.
- A capability matrix is part of the public beta checklist.
