# ADR-002: Provider-neutral event and recurrence model

- Status: Accepted for initial implementation
- Date: 2026-12-21

## Decision
Use a local Chronos UUID as the database primary key and retain provider identity as a composite key: provider, account, calendar, provider event ID, and occurrence identity.

Timed events store UTC start/end instants and retain the provider/event IANA timezone when available. All-day events store date-only start and exclusive end dates. They must not be converted into midnight UTC timestamps.

Recurring series, generated occurrences, moved exceptions, and cancelled exceptions remain distinguishable. Preserve original occurrence identity and provider version metadata. Where a provider recurrence cannot be represented losslessly, retain a privacy-conscious provider-specific representation rather than silently dropping semantics.

## Consequences
- Provider IDs are never assumed globally unique.
- Recurrence handling requires dedicated tests.
- Timezone and all-day behavior is explicit in the domain model.
