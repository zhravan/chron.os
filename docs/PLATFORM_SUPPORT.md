# Desktop platform support

Chronos uses Tauri 2 for its desktop shell. The tray is part of the native shell, not a React-owned background process.

## Lifecycle contract

- Closing the main window hides it; it does not terminate Chronos or its Rust-owned services.
- The tray's **Open Chronos** action restores and focuses the main window.
- The tray's **Quit Chronos** action exits the process explicitly.
- A second launch forwards focus to the existing main window.
- The autostart adapter exposes enable, disable, and status commands through the Tauri plugin.
- The Rust shell emits `chronos://system-resumed` after the application receives the OS resume event. Durable reminder reconciliation should subscribe to this event when the reminder engine is introduced.

## Current platform validation

| Platform | Build integration | Runtime validation |
| --- | --- | --- |
| macOS | Tauri tray, single-instance and LaunchAgent autostart adapters | Manual validation required |
| Windows | Tauri tray, single-instance and autostart adapters | Manual validation required |
| Linux GNOME | Tauri tray integration | Validate indicator/AppIndicator support and autostart behavior on Ubuntu LTS and Fedora |
| Linux KDE Plasma | Tauri tray integration | Validate StatusNotifierItem behavior and autostart behavior on Ubuntu LTS and Fedora |
| Other Linux desktops | Best effort | Not in the initial tested support matrix |

A successful compile is not proof that a tray is visible in every Linux session. Chronos reports the detected desktop environment and exposes a diagnostic note when Linux runtime behavior still needs validation.

## Known lifecycle boundary

Tauri's cross-platform run loop exposes resume, but does not provide a uniform cross-platform suspend and timezone-change event in this implementation. Those need platform-specific adapters before Chronos can claim complete sleep/resume and timezone-change coverage. Do not infer these events from wall-clock polling.

## Credential storage

Chronos uses the operating system credential store through the Rust keyring adapter. macOS uses Keychain, Windows uses Credential Manager, and Linux uses Secret Service over the user D-Bus session. Linux systems without an unlocked Secret Service cannot connect calendar accounts. There is deliberately no plaintext fallback.

The SQLite `integration_credentials` table contains provider, account identifier and an opaque credential reference only. Secret values stay in the OS store and retrieval is restricted to Rust provider code.
