# LIVISI Unofficial for the desktop

A small desktop app around the gateway's web UI, built with [Tauri](https://tauri.app).

On the first start it asks for the address of your gateway, checks it and remembers it. After that it opens
`<gateway>/ui/` directly, with the login of the gateway. Because the pages come from the gateway, the app
is up to date whenever the gateway is.

- Closing the window keeps the app in the tray; **Quit** in the tray menu ends it.
- **Change gateway…** in the tray menu connects to another gateway.
- **Start with the system** starts it in the tray.
- Links to other sites open in the browser, exports go to the downloads folder.
- When a newer release is on GitHub, it says so once at the start. You download it yourself; the installers are not signed.

Only the bundled setup page (`src/`) may call the app (`src-tauri/capabilities/setup.json`). The pages of the gateway cannot.

## Development

Requirements: Rust (stable), Node, pnpm and the [system dependencies of Tauri](https://tauri.app/start/prerequisites/).

```bash
cd desktop
pnpm install
pnpm dev      # run the app
pnpm build    # build installers into src-tauri/target/release/bundle
```

Checks:

```bash
cd desktop/src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The setup page is tested in `ui-new/e2e/desktop-setup.spec.ts`, together with the web UI.

## Releases

A tag `v*.*.*` builds the installers for Windows (MSI, NSIS), macOS (DMG) and Linux (AppImage, deb) and attaches
them to the GitHub release. The version is taken from the tag. A pull request that changes `desktop/` builds
them as well; they are among the artifacts of its run.
