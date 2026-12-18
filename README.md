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
