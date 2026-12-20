# ADR-004: Persistent reminder engine and delivery semantics

- Status: Accepted for initial implementation
- Date: 2026-12-21

## Decision
SQLite is the source of truth for reminder rules, planned jobs, snoozes, and delivery history. In-memory timers are only an optimization. Each job has a stable idempotency key derived from event identity, rule identity/version, trigger instant, and channel.

After sync or rule changes, compute the desired reminder set and transactionally reconcile it with pending jobs. Reconcile at startup, after system resume, and after timezone changes. Cancel jobs for cancelled/deleted/declined events according to policy.

Use native OS notification scheduling where available. A custom popup is a separate channel and requires Chronos to be running in an active logged-in desktop session. Do not promise popup delivery while the process is stopped, user is logged out, or machine is asleep.

Internal delivery is at-least-once with deduplication and recorded outcomes; exact timing remains subject to OS scheduling and machine availability.

Rule precedence for v1: event overrides calendar; calendar overrides account; account overrides global. More-specific scope replaces the inherited rule set for the same category; multiple offsets within that scope are allowed.

## Consequences
- Restart recovery is deterministic and testable.
- OS notification capabilities vary and must be surfaced.
- Notification history supports diagnosis without storing event contents.
