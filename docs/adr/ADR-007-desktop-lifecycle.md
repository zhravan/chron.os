# ADR-007: Desktop lifecycle and tray behavior

- Status: Accepted
- Date: 2026-12-21

## Context

Chronos must remain available as a desktop utility without requiring its primary window to remain open. Background services must not be coupled to React component lifetime.

## Decision

Use Tauri 2 native tray integration and the single-instance plugin. Closing the main window hides it; the tray provides explicit Open and Quit actions. Autostart is delegated to the OS through the Tauri autostart plugin. The Rust application core owns lifecycle handling and emits a resume event for downstream reconciliation.

Linux is supported with an explicit environment-dependent validation matrix. Chronos must not claim that tray behavior is identical across Linux desktop environments. Suspend and timezone-change notifications remain platform-adapter work until reliable cross-platform implementations are available.

## Consequences

- The app remains alive after the main window is closed.
- Explicit quit terminates the process.
- A second launch focuses the existing instance.
- Platform-specific lifecycle gaps remain visible rather than being hidden behind unreliable polling.
