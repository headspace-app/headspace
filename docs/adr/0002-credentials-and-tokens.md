# 0002. Tokens in the System Password Store, Answered to git Through a Scoped Askpass Bridge

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Headspace signs in to GitHub, GitLab and Bitbucket for pull requests, and the same tokens should let git fetch and push over HTTPS without asking for a password. Git asks for credentials through a helper program (`GIT_ASKPASS`), not an API. Any program git runs (a hook, a filter, another helper) could ask the same way, so an answer must not go to the wrong server. Tokens must never land in plain files, and a GUI app has no terminal for git to prompt in.

## Decision

- **Storage:** tokens are kept in the system password store (`keyring`: macOS Keychain, Windows Credential Manager, Linux Secret Service), keyed by account. `accounts.json` records only which accounts exist.
- **Askpass bridge:** for each operation that may need credentials, the app opens a private connection (a Unix socket in a folder only the user can read, or a loopback TCP port on Windows) with a random per-session token, and points `GIT_ASKPASS` at the app itself. When git asks, the helper forwards the question over that connection.
- **Scope:** an account answers only for its own server, and only for servers the operation connects to (from the repository's remote URLs). Other questions go to a prompt in the app for interactive operations, and get no answer for background ones such as automatic fetch.
- **Refused tokens:** when an operation fails to sign in after an account answered, that token isn't offered again for the server. The user is asked instead and told to sign in again.
- **Never a terminal prompt:** `GIT_TERMINAL_PROMPT=0`, so git never waits for input nobody can see.

## Consequences

- **Benefits:** no tokens in files or command lines; HTTPS fetch and push work after signing in once; a hook or helper can't collect a token for another server; background work never blocks on a prompt.
- **Trade-offs:** the bridge is code to maintain on three platforms (socket permissions, timeouts, cleanup on exit). Credential helpers configured in git still run first, so they can answer before Headspace does, which is git's normal behavior.
