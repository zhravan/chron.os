# ADR-001: Desktop shell and process model

- Status: Accepted for initial implementation
- Date: 2026-12-21

## Decision
Use Tauri 2 with React + TypeScript for presentation and Rust for application/domain services. Keep domain logic independent of Tauri APIs. Expose narrow commands and events across the UI boundary. Use one application process with independently managed windows; closing the main window must not implicitly terminate reminder services. Explicit quit stops services cleanly.

Use OS-specific adapters for tray, login launch, sleep/resume, notifications, and credentials. Linux support must name tested desktop environments. The UI is not responsible for background timers or reminder correctness.

## Consequences
- Shared UI and a small desktop footprint.
- Rust core can be tested without launching a webview.
- Native integrations require platform-specific code and CI coverage.
- Tauri plugins are adopted only after checking platform support and permissions.
- A real tray icon asset and packaging test are required before claiming full tray support.
