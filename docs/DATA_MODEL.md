# Chronos Local Data Model

Chronos stores non-secret account metadata, selected calendars, normalized event cache and provider sync state in SQLite. OAuth secrets remain exclusively in the operating-system credential vault; the existing `integration_credentials` table contains opaque vault references only.

## provider_accounts (migration 004)
- `id`: local stable account UUID, primary key
- `provider`: google, microsoft, caldav, apple_eventkit
- `provider_subject_id`: provider-scoped stable subject identifier
- `display_name`, `status`, authentication/sync timestamps
- Unique: provider + provider_subject_id

The credential reference is associated with the same local account ID in `integration_credentials`; it is not duplicated in calendar metadata.

## calendars
- `id`: local stable calendar UUID, primary key
- `account_id`: provider account foreign key
- `provider_calendar_id`: provider-scoped calendar ID
- `name`, `description`, `color`, `access_role`, `is_primary`
- `is_selected`, `sync_enabled`, `sync_status`, `last_synced_at`
- Unique: account_id + provider_calendar_id

## events
- Local UUID primary key and provider-scoped identity: account_id + calendar_id + provider_event_id + occurrence_id
- `recurring_event_id`, title, description, location and meeting URL
- Timed events: `start_at_utc`, `end_at_utc`, optional IANA `timezone_id`
- All-day events: `start_date`, exclusive `end_date_exclusive`; never midnight-UTC timestamps
- `status`, `response_status`, provider version/update time and local sync timestamps
- Database constraints enforce mutually exclusive timed/all-day representations and positive duration/date ranges.

## sync_cursors
- `account_id`, `calendar_id`, `query_fingerprint`, opaque provider cursor and update timestamp
- Composite primary key: account_id + calendar_id + query_fingerprint
- Cursor updates must be committed atomically with corresponding event changes.

## Remaining planned tables
- `event_attendees`: provider attendee ID, email, display name, response status and organizer flag. Treat attendee data as sensitive.
- Recurrence metadata: series definitions, recurrence timezone, original occurrence start and exception kind. Retain provider-specific data when conversion cannot be lossless.
- `reminder_rules`, `reminder_jobs`, `notification_history`: durable reminder policy and delivery state (later milestone).

## Lifecycle and privacy
Disconnect removes OS-vault credentials and disables sync. The user chooses whether cached events are retained or deleted. Deleting an account cascades its calendars, events and sync cursors. World clocks and general preferences are independent. Backups must not include vault secrets.
