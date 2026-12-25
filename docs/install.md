# Install Guide

Headspace runs on macOS, Windows and Linux. Every version is on [GitHub Releases](https://github.com/headspace-app/headspace/releases), and installed copies update themselves.

## Requirements

| Platform | Needs |
| --- | --- |
| macOS 10.15+ (Intel), macOS 11+ (Apple silicon) | `git`: the Xcode command-line tools (`xcode-select --install`), Homebrew's git, or any other |
| Windows 10/11 (64-bit) | [Git for Windows](https://git-scm.com/download/win), and the Microsoft Edge WebView2 runtime (Windows 11 has it; the installer gets it on Windows 10) |
| Linux (64-bit) | `git`, and WebKitGTK 4.1 (the `.deb` and `.rpm` install it; the AppImage brings its own) |

Headspace reads repositories itself and runs your `git` for every change, so hooks, credential helpers, commit signing and your git settings work exactly as in the terminal. If `git` isn't on your `PATH`, set **Git executable** in **Preferences → Git**.

## macOS

1. Download `Headspace_<version>_aarch64.dmg` (Apple silicon) or `Headspace_<version>_x64.dmg` (Intel).
2. Open it and drag **Headspace** to **Applications**.

Headspace isn't signed with an Apple Developer ID yet, so macOS blocks it the first time you open it. Allow it once:

- **macOS 15 (Sequoia) or later:** Open Headspace, then go to **System Settings → Privacy & Security** and click **Open Anyway** next to *"Headspace" was blocked*.
- **macOS 14 or earlier:** Right-click Headspace in Applications, choose **Open**, then **Open** again.
- **Any version, from Terminal:** `xattr -dr com.apple.quarantine /Applications/Headspace.app`

After that it opens normally.

## Windows

- **`Headspace_<version>_x64-setup.exe`** installs for your user account and doesn't need administrator rights. This is the one most people want.
- **`Headspace_<version>_x64_en-US.msi`** (the Windows Installer package) is for managed installs (Group Policy, Intune and the like).

Headspace isn't code-signed yet, so Microsoft Defender SmartScreen may say it doesn't recognize the app. Click **More info**, then **Run anyway**.

## Linux

- **Debian, Ubuntu and derivatives:** `sudo apt install ./Headspace_<version>_amd64.deb`
- **Fedora, RHEL, openSUSE:** `sudo dnf install ./Headspace-<version>-1.x86_64.rpm` (or `zypper install`)
- **Any distribution:** `chmod +x Headspace_<version>_amd64.AppImage`, then run it.

On Wayland with NVIDIA's driver, or from the AppImage, Headspace turns off WebKitGTK's DMA-BUF renderer, which can leave the window blank there. If the window is still blank or flickers, start it with `WEBKIT_DISABLE_COMPOSITING_MODE=1`, or under X11 with `GDK_BACKEND=x11`.

## Check a download

Each release has a `SHA256SUMS` file. Compare it with your download:

- **macOS:** `shasum -a 256 Headspace_<version>_aarch64.dmg`
- **Linux:** `sha256sum -c --ignore-missing SHA256SUMS`
- **Windows (PowerShell):** `Get-FileHash .\Headspace_<version>_x64-setup.exe`

## Updates

Headspace looks for a new version once a day, and when you choose **Check for Updates…** in the app menu. When one is out, an update button appears in the toolbar. Click it, then **Install and Restart**: Headspace downloads the update, checks its signature and installs it. **Restart Now** starts the new version with your tabs, or choose **Later** and it starts next time. An update that isn't signed with the Headspace release key is refused.

The Linux `.deb`, `.rpm` and AppImage update themselves the same way.

## Uninstall

- **macOS:** Move **Headspace** from Applications to the Trash.
- **Windows:** **Settings → Apps → Installed apps → Headspace → Uninstall**.
- **Linux:** `sudo apt remove headspace` or `sudo dnf remove headspace`, or delete the AppImage.

Uninstalling keeps your settings. To remove them too, delete the settings folder:

| Platform | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Headspace` |
| Windows | `%APPDATA%\Headspace` |
| Linux | `~/.config/Headspace` |

Account tokens are kept in the system password store, not in that folder. Sign out of each account in **Preferences → Accounts** first, or remove the `Headspace` entries in Keychain Access, Windows Credential Manager or your keyring app.
