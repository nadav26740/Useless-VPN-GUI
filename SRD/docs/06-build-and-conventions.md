# 06 Build and conventions

## 1. Repo layout

```
useless-vpn-GUI/
  SRD/              requirements and design. Never code
  index.html        Vite entry
  src/              frontend: React 19 + TS, one file per screen (03 §2)
  src-tauri/        the Tauri app: one crate, seven files in src/ (03 §2)
    capabilities/   what the window may call
    icons/          app icons, and tray/ with off, on, busy, alert
  packaging/        polkit rule, systemd drop-in, postinst (stage 5)
```

## 2. Toolchain

| Tool | Version |
|---|---|
| Rust | stable, 1.83 or later, edition 2021 |
| Tauri | 2.x (`tauri`, `tauri-build`, `@tauri-apps/cli`, `@tauri-apps/api`) |
| Node | 22 LTS, with npm (no pnpm or yarn) |
| React | 19 |
| TypeScript | 5.x, `strict: true` |
| Vite | 8.x, Vitest 5.x |
| System | WebKitGTK 4.1, libayatana-appindicator3, systemd and polkit |

## 3. Dependency allowlist

Adding anything else needs the owner's approval ([CON-005]). The list was cut on 2026-12-17 (G23).

| Side | Allowed |
|---|---|
| Rust | `tauri` (features `tray-icon`, `image-png`), `tauri-plugin-dialog` (file picker, backend only), `tokio`, `serde`, `serde_json` (for CC7; already built as part of Tauri, owner 2026-12-18) |
| Frontend | `react`, `react-dom`, `@tauri-apps/api` |
| Dev only | `vite`, `@vitejs/plugin-react`, `typescript`, `vitest`, `@tauri-apps/cli`, `@types/react`, `@types/react-dom` |

Not allowed: `tauri-plugin-shell`, `tauri-plugin-fs` and `tauri-plugin-http` in the webview ([NFR-009]); any UI kit or CSS framework (G7); any network access at runtime.

## 4. Code style

**Rust:** `rustfmt`, `clippy -D warnings` with pedantic, no `unwrap`/`expect`. Every function has a doc comment: what it does, arguments, returns, errors. Child processes only as `Command::new(<absolute path>).args([...])` with `kill_on_drop(true)`, never a shell.

**TypeScript:** `strict`, no `any`. Function components. `invoke` and `listen` only in `src/api.ts`. Exported functions have a doc comment.

**Both:** names say what things are. No comments inside function bodies explaining what the code does.

## 5. Tests

| Level | What | How |
|---|---|---|
| Unit (Rust) | vpnctl exit codes, `status` and `get` parsing (`vpnctl.rs`); failure reason, exit kinds, log limit (`client.rs`) | `cargo test` |
| Unit (frontend) | event line parsing, circle text for each state, failure advice, packet rates, fingerprint grouping | `vitest` |
| Manual | Against the real core: connect, disconnect, fingerprint, settings, import, failed run, no access | Checklist in `TODO.md` stage 6 |

## 6. Build

```sh
npm ci
npm run tauri dev                              # run against the real vpnctl
VPNCTL=/path/to/fake npm run tauri dev         # another vpnctl (debug builds only)
npm test && npm run build
(cd src-tauri && cargo fmt --check && cargo test && cargo clippy --all-targets -- -D warnings)
npm run tauri build -- --bundles deb,appimage
```

The debug build cache is about 1.5 GB: dependencies are built without debug info (`src-tauri/Cargo.toml`). Run `cargo clean` in `src-tauri/` to free it.

## 7. Packaging

The `.deb` installs, besides the app:
- `/usr/share/polkit-1/rules.d/50-useless-vpn.rules` (CC2),
- `postinst`: `groupadd --system vpnusers` if missing, and a note to add users with `usermod -aG vpnusers <user>` and log in again.

Pushing a tag `v<version>` runs `.github/workflows/release.yml`: it builds the AppImage on Ubuntu 22.04 and attaches it to that tag's GitHub release. The tag must match the version in `tauri.conf.json`.

The `.deb` depends on the core package (vpnctl and vpn-client). Its `vpn-client.service` must stay disabled: the GUI runs the client itself, and two clients would fight over the socket and the tun device.
