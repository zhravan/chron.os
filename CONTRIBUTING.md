# Contributing to Chronos

Thanks for considering a contribution.

## Before a PR
- Check issues and roadmap milestones.
- Open an issue or ADR for significant architectural changes.
- Keep pull requests focused and include tests.
- Never commit OAuth tokens, secrets, real calendar exports, or private meeting data.

## Engineering guidelines
- Domain logic must not depend on React or provider SDKs.
- OS-specific functionality belongs behind platform adapters.
- Provider adapters implement provider conformance tests.
- Use timezone-aware types and test DST/recurrence behavior.
- Reminder changes include idempotency and restart/reconciliation tests.
- Logs must redact tokens and private event information.

## Pull request checklist
- [ ] Scope and behavior explained
- [ ] Tests added or updated
- [ ] Formatting, lint, and tests pass
- [ ] Platform impact documented
- [ ] Privacy/security impact considered
- [ ] UI screenshots included where useful
- [ ] Documentation and limitations updated

## Provider contributions
Include authentication and credential lifecycle, calendar discovery, full/incremental sync, deletion semantics, recurrence/timezone mapping, rate-limit handling, conformance tests, scopes, and known limitations.

## License
A license has not yet been selected. Do not assume contribution or redistribution terms until a LICENSE file is added.
