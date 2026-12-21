# Google Calendar setup (desktop)

Chronos uses Google's installed-app OAuth flow with a loopback redirect and PKCE. It does not embed a client secret.

## One-time Google Cloud setup

1. Create or select a project in Google Cloud Console.
2. Enable the **Google Calendar API**.
3. Configure the OAuth consent screen and add the Google accounts allowed to test the app while it is in testing mode.
4. Create an OAuth client ID with application type **Desktop app**.
5. Copy the client ID (the value ending in `.apps.googleusercontent.com`) into Chronos when connecting an account.

The desktop client ID is a public identifier and is stored as a non-secret Chronos preference. Never paste a client secret into Chronos; the desktop flow does not use one.

## Requested scopes

- `openid` and `email`: identify the account that was authorized.
- `profile`: retrieve a display name for the connected account.
- `https://www.googleapis.com/auth/calendar.readonly`: read calendar lists and event data only.

Chronos requests offline access so it can refresh an access token without repeatedly prompting the user. Refresh/access token material is stored only in the operating-system credential vault. SQLite stores an opaque credential reference and non-secret account metadata.

## Redirect and security

- Chronos binds a temporary callback listener only to `127.0.0.1` on an ephemeral port.
- The OAuth authorization request uses a fresh state value and an S256 PKCE challenge.
- The callback state is verified before the authorization code is exchanged.
- The callback listener has a bounded lifetime and does not expose a network-facing service.
- Google event access is read-only. Chronos does not request write, delete, or sharing permissions.

## Current implementation boundary

This slice connects and lists Google accounts. Calendar discovery, event normalization from Google API payloads, initial sync, incremental `syncToken` handling, token refresh scheduling, revocation, and full-resync behavior are the next sync implementation slice. The app must not claim calendars are synchronized until that work is complete.
