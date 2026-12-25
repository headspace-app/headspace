# Architecture Decision Records (ADRs)

This directory contains short records of significant architectural decisions in Headspace: their context, what was chosen, and the consequences.

## Index

| ADR | Title | Status |
| --- | --- | --- |
| [0001](./0001-rust-tauri-svelte-architecture.md) | Rust workspace with Tauri and Svelte; libgit2 for reading, the git CLI for changes | Accepted |
| [0002](./0002-credentials-and-tokens.md) | Tokens in the system password store, answered to git through a scoped askpass bridge | Accepted |

## Adding a new ADR

1. Copy the template below into `NNNN-short-title.md` with the next number.
2. Fill in **Status**, **Context**, **Decision** and **Consequences**.
3. Add a row to the index above.

### Template

```markdown
# NNNN. Short Title

- **Status:** Proposed | Accepted | Superseded by XXXX
- **Date:** YYYY-MM-DD

## Context

What problem or constraint prompted this decision?

## Decision

What did we choose to do?

## Consequences

What are the benefits, trade-offs and follow-up implications?
```
