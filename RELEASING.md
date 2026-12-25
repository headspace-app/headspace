# Releasing Headspace

Releases are built by GitHub Actions and published on [GitHub Releases](https://github.com/headspace-app/headspace/releases). Installed copies look for `https://github.com/headspace-app/headspace/releases/latest/download/latest.json` once a day (and on **Check for Updates…**), and install an update only if it's signed with the Headspace update key. Development builds and the manual **Build** workflow's test builds don't look for updates.

## Versions

Headspace follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). The version is recorded in `src-tauri/tauri.conf.json`, `package.json` and the root `Cargo.toml` (the crates inherit it); `scripts/set-version.mjs` changes all three. Every change goes under **Unreleased** in [CHANGELOG.md](./CHANGELOG.md) as it's made, and that section becomes the release notes.

## One-time setup (maintainers)

1. **Update signing key.** Generate a key pair with the Tauri CLI, writing it somewhere outside the repository:
   ```sh
   pnpm tauri signer generate -w <path outside the repository>/headspace-updater.key
   ```
   The public key goes in `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`. **Keep the private key secret and backed up.** Never commit it. If it's lost, installed copies can never update again, because they only accept updates signed with it.
2. **GitHub secret.** In the repository's **Settings → Secrets and variables → Actions**, add `TAURI_SIGNING_PRIVATE_KEY` with the contents of the private key:
   ```sh
   gh secret set TAURI_SIGNING_PRIVATE_KEY < <path to the private key>
   ```
3. **Public releases.** Updates are downloaded without signing in, so the repository's releases must be public.

## Each release

```sh
node scripts/set-version.mjs 0.3.0 && cargo update --workspace
# CHANGELOG.md: rename "## [Unreleased]" to "## [0.3.0] - <date>"
git commit -am "Release 0.3.0"
git tag v0.3.0
git push && git push origin v0.3.0
```

The **Release** workflow (`.github/workflows/release.yml`) then:

1. checks that the tag matches the app version, that CHANGELOG.md has a section for it, and that the update key secret is set;
2. runs the same checks and tests as CI on macOS, Windows and Linux;
3. builds every platform, each signing its update files with the key:

   | Platform | Installers | Updates (each with a `.sig`) |
   |---|---|---|
   | macOS Apple silicon, Intel | `.dmg` | `Headspace_aarch64.app.tar.gz`, `Headspace_x64.app.tar.gz` |
   | Windows | `-setup.exe` (NSIS), `.msi` | the installer the app was installed with |
   | Linux | `.deb`, `.rpm`, `.AppImage` | the package the app was installed with |

4. only if every build succeeded, creates one **draft** release "Headspace 0.3.0" with all the files, `latest.json` (`scripts/latest-json.mjs`), `SHA256SUMS`, and a description made of the changelog section and a table of what each file is (`scripts/release-files.mjs`).

Open the draft on GitHub, check the files and notes, and **Publish**. Installed copies see the update within a day.

A tag with a suffix (`v0.3.0-beta.1`) makes a pre-release, which the newest full release's `latest.json` doesn't point to.

If a check or build fails, no release is created. Delete the tag (`git push --delete origin v0.3.0` and `git tag -d v0.3.0`), fix the problem, and tag again.

## Test builds

The **Build** workflow (`.github/workflows/build.yml`) is started by hand from the **Actions** tab. It builds every platform without signing update files and keeps the installers as workflow artifacts, for trying a change before it's released. These builds don't look for updates.

## Code signing

Without certificates the apps are ad-hoc signed on macOS and unsigned on Windows. They work, but macOS says the app is from an unidentified developer the first time, and Windows SmartScreen asks before running the installer. The release notes and the [Install Guide](./docs/install.md) say how to open them. Updates are signed with the update key either way.

**macOS (Developer ID, paid Apple Developer account).** The Release workflow signs and notarizes as soon as these secrets exist:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | the *Developer ID Application* certificate exported as .p12, base64 (`base64 -i cert.p12 \| pbcopy`) |
| `APPLE_CERTIFICATE_PASSWORD` | the .p12's export password |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | for notarization: the Apple ID, an app-specific password from appleid.apple.com, and the team ID |

**Windows.** Not set up yet. The usual choices are Azure Trusted Signing (a monthly subscription that works from CI) or an OV/EV certificate (now issued on hardware tokens or cloud HSMs). Tauri signs with either through `bundle.windows.signCommand`.
