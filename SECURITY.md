# Security Policy

Headspace works with your source code, runs git on your behalf, and holds tokens for GitHub, GitLab and Bitbucket, so security reports are taken seriously. Thank you for helping keep Headspace and its users safe.

## Supported versions

Security fixes go into the latest release only. Headspace updates itself, so please check that a problem still happens on the [latest release](https://github.com/headspace-app/headspace/releases/latest) before reporting it.

| Version | Supported |
| --- | --- |
| Latest release | Yes |
| Older releases | No |

## Reporting a vulnerability

**Please don't open a public issue, discussion or pull request for a security problem.**

Report it privately in either of these ways:

- **GitHub:** go to the [Security tab](https://github.com/headspace-app/headspace/security) of this repository, click **Report a vulnerability**, describe the problem and submit. Only the maintainers can see it.
- **Email:** write to [ikhanraheel@gmail.com](mailto:ikhanraheel@gmail.com) with "Headspace security" in the subject.

Please include:

- What the problem is and what an attacker could do with it
- Steps to reproduce, or a proof of concept
- The Headspace version, your operating system and its version, and your git version
- Any logs or screenshots that help, with tokens, passwords, private repository names and server names removed

You'll get a reply within a few days. Once the problem is confirmed, a fix is released as soon as practical, and you'll be credited in the release notes unless you'd rather not be. Please give us a chance to release the fix before you share details publicly.

## Scope

Reports are especially welcome about:

- **Tokens:** account tokens leaking out of the macOS Keychain, Windows Credential Manager or Linux Secret Service, ending up in plain files or logs, or being sent to a server other than the account's own
- **Credential prompts:** the bridge that answers git's password questions (askpass) answering for the wrong server, or being reachable by other users or programs
- **Repositories:** a cloned or opened repository, its files, its git config, or a crafted file name running code, reading or writing files outside the repository, or reaching the app's internal commands
- **Hosting services:** a server's answers (pull request text, comments, Markdown, links, redirects) running code in the app, opening something other than a web page, or getting a token sent somewhere else
- **Updates:** installing an update whose signature doesn't verify

These are known and out of scope:

- The installers aren't code-signed yet (ad-hoc on macOS, unsigned on Windows), so macOS Gatekeeper and Windows SmartScreen warn the first time. Updates are still signed and verified.
- Git itself runs a repository's hooks and follows its config, as it does in the terminal. Hooks in a repository you opened and ran a git command in are git's behavior, not a Headspace vulnerability.
- Someone who can already use your unlocked computer as you (they can read your password store the same way Headspace does)
- Problems in a dependency that don't affect Headspace. Please report those to the dependency's project.

## How Headspace protects your data

- **Tokens** are kept in the system password store (macOS Keychain, Windows Credential Manager, Linux Secret Service). They never go into the settings, state or accounts files.
- **Git's password questions** are answered through a private, per-operation connection that only that git process knows about. An account's token answers only for its own server, and only for servers the operation connects to.
- **A refused token** (revoked or expired) is no longer offered; you're asked instead and told to sign in again.
- **Web content** from hosting services and READMEs is rendered without raw HTML or scripts, images aren't loaded from the network, and only web and email links open, in your browser.
- **Hosting requests** follow redirects only within the same server, so a redirect can't carry your token elsewhere.
- **Updates** are signed, and the app checks the signature before installing anything.
