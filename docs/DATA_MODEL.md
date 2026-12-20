# Chronos Local Data Model

Logical schema proposal; concrete SQL and migrations are implementation tasks.

## provider_accounts
- id (local UUID, primary key)
- provider
- provider_subject_id
- display_name
- credential_reference (opaque OS vault key only)
- status, created_at, updated_at, last_authenticated_at

## calendars
- id, account_id, provider_calendar_id
- name, color, is_selected, sync_enabled
- access_role, sync_cursor, sync_cursor_updated_at
- last_synced_at, sync_status
- Unique: account_id + provider_calendar_id

## events
- id, account_id, calendar_id, provider_event_id, occurrence_id
- recurring_event_id
- title, description (sensitive)
- start_at_utc, end_at_utc (timed events)
- start_date, end_date_exclusive (all-day events)
- timezone_id, is_all_day, status, response_status
- location, meeting_url, provider_version, provider_updated_at, last_synced_at
- optional raw_payload_ref under explicit retention/privacy rules
- Unique identity: account_id + calendar_id + provider_event_id + occurrence_id

## event_attendees
- event_id, provider_attendee_id, email, display_name
- response_status, is_organizer
- Treat attendee data as sensitive.

## recurrence
- event_id, recurrence_definition, recurrence_timezone
- series_id, original_occurrence_start, exception_kind
- Retain provider-specific data when conversion cannot be lossless.

## world_clocks
- id, timezone_id, city_label, custom_label, sort_order, created_at

## reminder_rules
- id, scope (global/account/calendar/event), scope_ref
- offset_seconds, channel (native/popup/both), enabled, priority
- created_at, updated_at

Rule precedence: event > calendar > account > global. Define whether rules replace or merge in ADR-004.

## reminder_jobs
- id, event_id, rule_id, scheduled_at_utc, channel
- idempotency_key (unique)
- status (pending/scheduled_os/delivered/snoozed/cancelled/failed)
- attempt_count, next_attempt_at, snoozed_until, created_at, updated_at

## notification_history
- id, reminder_job_id, channel, result, delivered_at, action_taken, error_code

## Lifecycle
Disconnect removes credentials and disables sync. The user chooses whether cached events are retained or deleted. Deleting an account cascades its calendars/events/attendees/jobs. World clocks and general preferences are independent. Backups must not include vault secrets.
