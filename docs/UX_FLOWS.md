# Chronos UX Flows

## Surfaces
### Tray/menu-bar popover
- Next meeting and countdown
- Local time and pinned world clocks
- Short upcoming agenda
- Open agenda, manage clocks and settings

### Agenda window
- Day and upcoming views
- Account/calendar filters
- Event details and timezone
- Join meeting action
- Conflict and free-gap indicators

### Meeting popup
- Event title, start time and countdown
- Meeting URL and join action
- Snooze and dismiss
- Non-modal by default; keyboard accessible
- Position/display behavior configurable where platform allows

### Settings
- Connected accounts and calendars
- Reminder defaults and overrides
- Time/date preferences
- Appearance and accessibility
- Notification permissions and diagnostics
- Privacy and data management

## Onboarding
- World clocks are usable without connecting a calendar.
- Calendar integrations are optional and provider-specific.
- Explain requested permissions before system/OAuth prompts.
- Show exactly which calendars are selected for sync.
- Preview reminder behavior and make it configurable.
- Permission denial is recoverable from settings.

## Notification principles
- Native notification is baseline where platform scheduling and permissions support it.
- Popup is optional and only guaranteed while Chronos can run in the active desktop session.
- Avoid stealing focus or interrupting full-screen work by default.
- Do not remind for cancelled or declined events.
- Snooze options must be explicit.
