# ADR-007: Offline world clock catalog and preferences

- Status: Accepted
- Date: 2026-12-21

## Decision

The world-clock feature uses the IANA timezone database bundled by `chrono-tz`; searching and rendering pinned clocks must not require a network request or calendar provider. The timezone catalog is exposed to the UI from the Rust core. The frontend may supplement timezone identifiers with a small offline city-alias index.

A city is a user-facing label, not a unique timezone. Multiple cities may share one IANA timezone and may be pinned independently. SQLite stores each pinned clock with a stable row ID, city label, optional custom label, and sort order.

The hour-format preference is stored locally. Comparison is an ephemeral offset from the current instant and is applied consistently to all displayed clocks. Timezone conversion is based on IANA rules, not fixed UTC offsets.

## Consequences

- Existing installations migrate from schema version 2 to 3 without losing pinned clocks.
- DST gaps, DST overlaps, and date-line skips are covered by domain tests.
- The clock engine has no calendar-provider dependency.
- City alias coverage can grow independently of the canonical timezone catalog.
