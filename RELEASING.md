# Releasing Headspace

Releases are built by GitHub Actions and published on GitHub Releases. Installed copies look
for `https://github.com/headspace-app/headspace/releases/latest/download/latest.json` once a
day (and on *Check for Updates…*), and install updates only if they are signed with the
Headspace update key. Development builds and the manual Build workflow's test builds don't
look for updates.

## One-time setup

1. **Update signing key.** Generated at `~/.tauri/headspace-updater.key` (private, no
   password) and `~/.tauri/headspace-updater.key.pub` (its contents are
   `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`). **Back up the private key
   somewhere safe. If it's lost, installed copies can never update again**: they only accept
   updates signed with it. Never commit it.
2. **GitHub secret.** In the repository's Settings → Secrets and variables → Actions, add
   `TAURI_SIGNING_PRIVATE_KEY` with the contents of `~/.tauri/headspace-updater.key`:
   ```sh
   gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/headspace-updater.key
   ```
3. **Public releases.** Updates are downloaded without signing in, so the repository's
   releases must be public.

## Each release

```sh
node scripts/set-version.mjs 0.2.0 && cargo update --workspace
# CHANGELOG.md: rename "## [Unreleased]" to "## [0.2.0] - <date>" (it becomes the release notes)
git commit -am "Release 0.2.0"
git tag v0.2.0
git push && git push origin v0.2.0
```

The **Release** workflow then checks that the tag matches the version, creates a draft
release named "Headspace 0.2.0" with the changelog section as its notes, and builds:

| Platform | Installers | Updates from |
|---|---|---|
| macOS Apple Silicon, Intel | `.dmg` | `.app.tar.gz` + `.sig` |
| Windows | `-setup.exe` (NSIS), `.msi` | the NSIS installer + `.sig` |
| Linux | `.deb`, `.rpm`, `.AppImage` | the AppImage + `.sig` (deb/rpm: update with the package) |

When all four builds are done, open the draft on GitHub, check the files and notes, and
**Publish**. Installed copies see the update within a day. A tag with a suffix (`v0.2.0-beta.1`)
makes a pre-release, which `latest.json` of the newest full release doesn't point to.

If a build fails, delete the draft release and the tag (`git push --delete origin v0.2.0`,
`git tag -d v0.2.0`), fix, and tag again.

## Code signing (optional, later)

Without certificates the apps are ad-hoc signed: they work, but macOS says the app is from an
unidentified developer the first time (right-click → Open, or System Settings → Privacy &
Security → Open Anyway), and Windows SmartScreen asks before running the installer.

**macOS (Developer ID, paid Apple Developer account).** The Release workflow signs and
notarizes as soon as these secrets exist:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | the *Developer ID Application* certificate exported as .p12, base64 (`base64 -i cert.p12 \| pbcopy`) |
| `APPLE_CERTIFICATE_PASSWORD` | the .p12's export password |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | for notarization: your Apple ID, an app-specific password from appleid.apple.com, your team ID |

**Windows.** Not set up yet. The usual choices are Azure Trusted Signing (a monthly
subscription, works from CI) or an OV/EV certificate (now issued on hardware tokens or cloud
HSMs). Tauri signs with either through `bundle.windows.signCommand`; this will be added when a
certificate is chosen.
