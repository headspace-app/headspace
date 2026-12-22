<p align="center">
  <img src="./src-tauri/icons/128x128@2x.png" alt="Headspace app icon" width="96" height="96" />
</p>

<h1 align="center">Headspace</h1>
<h3 align="center">A fast, friendly Git client for the desktop.</h3>

## About

Headspace is a free, open-source Git client built with Rust, Tauri and Svelte. Repository work
runs in Rust (libgit2 for reading, your own `git` for changes, so hooks, credential helpers and
signing behave exactly as in the terminal), and the commit graph is computed in Rust and streamed
to the UI so large repositories stay smooth.

Headspace is in early development. It runs on macOS, Windows and Linux.

## Install

Download the installer for your system from the
[latest release](https://github.com/headspace-app/headspace/releases/latest). Installed copies
update themselves.

The macOS and Windows builds aren't signed with a paid certificate yet, so the first launch
needs one extra step:

- **macOS:** open Headspace once, then in **System Settings → Privacy & Security** choose
  **Open Anyway**. Or run `xattr -dr com.apple.quarantine /Applications/Headspace.app`.
- **Windows:** when SmartScreen says "Windows protected your PC", choose **More info**, then
  **Run anyway**.
- **Linux:** on Wayland with NVIDIA's driver, or from the AppImage, Headspace turns off
  WebKitGTK's DMA-BUF renderer, which can leave the window blank there. If the window is
  still blank or flickers, try `WEBKIT_DISABLE_COMPOSITING_MODE=1` or run it under X11 with
  `GDK_BACKEND=x11`.

## Development

Install the platform's build tools (macOS: the Xcode command-line tools; Windows: the Visual
Studio C++ build tools and WebView2, which Windows 11 has; Linux: see the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), e.g. `libwebkit2gtk-4.1-dev`),
git, [Rust](https://rustup.rs) 1.85 or later, and Node.js 20 or
later with [pnpm](https://pnpm.io). Then run:

```sh
git clone https://github.com/headspace-app/headspace.git
cd headspace
pnpm install --frozen-lockfile
pnpm dev
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for checks and project layout.

## License

[GPL-3.0-only](LICENSE)
