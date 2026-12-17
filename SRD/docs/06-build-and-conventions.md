# 06 Build and conventions

## 1. Repo layout

```
useless-vpn-GUI/
  SRD/                     requirements and design (this folder). Never code
  src/                     frontend: React 19 + TS
    app/                   App shell, tabs, reducer and context
    screens/               Status, Settings, Events, Import, Fingerprint, Failure
    components/            StatusRing, Sparkline, Switch, SettingRow, ...
    api/                   typed wrappers around Tauri invoke/listen, and the TS types (written by hand)
    strings.ts             every user-visible string
    tokens.css             design tokens (04 §6)
  Cargo.toml               workspace: crates/gui-core and src-tauri
  crates/gui-core/         backend logic, pure Rust, no Tauri: builds and tests without WebKit
    src/vpnctl/            parse, Runner (child process)
    src/settings.rs src/state.rs src/types.rs
    tests/                 integration tests with the fake vpnctl
    tests/fake/            the fake vpnctl script and its recordings
    tests/fixtures/        JSON of every type crossing Tauri IPC, shared with the TS tests
  src-tauri/               the Tauri app: wires gui-core to D-Bus, the tray and the webview
    src/service.rs  src/watch.rs  src/poll.rs  src/journal.rs
    src/import.rs   src/tray.rs   src/commands.rs
    capabilities/          Tauri capability files
    icons/                 app and tray icons
  packaging/               polkit rule, systemd drop-in, postinst, .desktop
  tests/e2e/               WebdriverIO + tauri-driver
```

## 2. Toolchain

| Tool | Version |
|---|---|
| Rust | stable, 1.83 or later, edition 2021 |
| Tauri | 2.x (`tauri`, `tauri-build`, `@tauri-apps/cli`, `@tauri-apps/api`) |
| Node | 22 LTS, with npm (no pnpm or yarn) |
| React | 19 |
| TypeScript | 5.x, `strict: true` |
| Vite | 6.x |
| System | WebKitGTK 4.1, libayatana-appindicator3, a running systemd and polkit |

## 3. Dependency allowlist

Adding anything else needs the owner's approval ([CON-005]).

| Side | Allowed |
|---|---|
| Rust | `tauri` (features `tray-icon`), `tauri-plugin-single-instance`, `tauri-plugin-notification`, `tauri-plugin-autostart`, `tauri-plugin-dialog` (backend only, for the file picker), `tokio`, `zbus`, `serde`, `serde_json`, `thiserror`, `log` (already a Tauri dependency) |
| Frontend | `react`, `react-dom`, `@tauri-apps/api`, `@tauri-apps/plugin-notification` |
| Dev only | `vite`, `@vitejs/plugin-react`, `typescript`, `vitest`, `@testing-library/react`, `eslint`, `prettier`, `webdriverio`, `@wdio/*` |

Rule for a new dependency: only popular, well-maintained crates and packages (an official Tauri or React package, or one with wide use). The owner decides on anything less known before it is added. Dropped on 2026-12-17 to stay small: `ts-rs` (TS types are written by hand, G22) and `tracing` (`log` is enough).

Not allowed: `tauri-plugin-shell`, `tauri-plugin-fs` and `tauri-plugin-http` in the webview ([NFR-009]); any UI kit or CSS framework (G7); any network access at runtime.

## 4. Code style

**Rust:** `rustfmt` defaults, `clippy -D warnings` (pedantic on `parse` and `state`). No `unwrap`/`expect` outside tests. Errors are `thiserror` enums, mapped to one `GuiError` at the command layer. Every public function has a doc comment with what it does, its arguments, what it returns and how it fails. Child processes only through `vpnctl::Runner` and `import::BundleImporter`, always `Command::new(<absolute path>).args([...])`, `kill_on_drop(true)`.

**TypeScript:** `strict`, no `any`. Function components and hooks. State only through the reducer; components get data by props or context. No direct `invoke` outside `src/api/`. Same doc-comment rule for exported functions.

**Both:** names say what things are. No comments inside function bodies explaining what the code does; split the function instead.

## 5. Tests

| Level | What | How |
|---|---|---|
| Unit (Rust) | `vpnctl::parse` for every line of `03` §3, plus garbage; the settings checks; the state machine for every transition in `03` §4 | `cargo test` |
| Integration (Rust) | Runner, watcher and poller against a **fake vpnctl**: a small script in `crates/gui-core/tests/fake/` that replays recorded outputs and exit codes, set by env var; D-Bus through a fake `Service` | `cargo test` |
| Type contract | Every type that crosses Tauri IPC is serialized in a Rust test and compared with `crates/gui-core/tests/fixtures/*.json`. The TS tests parse the same files into the hand-written types | `cargo test`, `vitest` |
| Unit (frontend) | Reducer; each screen for each GUI state; settings form checks | `vitest` + Testing Library |
| End-to-end | The built app against the fake vpnctl: connect, fingerprint accept and reject, failure, settings refused, import cancelled | `tauri-driver` + WebdriverIO, in CI under Xvfb |
| Manual, root | Against the real core in a network namespace (core `SRD/docs/08-testing.md`), on GNOME and KDE | Checklist in `TODO.md` stage 6 |

Recordings for the fake vpnctl are taken from the real core and kept in `crates/gui-core/tests/fake/recordings/`, so a core output change shows up as a failing test.

## 6. Build

```sh
npm ci
npm run tauri dev                                      # run against the real vpnctl
VPNCTL=crates/gui-core/tests/fake/vpnctl npm run tauri dev   # run against the fake (debug builds only)
npm test && cargo test --workspace && cargo clippy --workspace -- -D warnings
cargo test -p gui-core                                 # backend logic only, no WebKit needed
npm run tauri build -- --bundles deb,appimage
```

The vpnctl path is fixed at build time (`/usr/local/bin/vpnctl`, the core's install prefix) and checked at start ([NFR-008]). The `VPNCTL` override exists only in debug builds.

## 7. Packaging

The `.deb` installs, besides the app:
- `/usr/share/polkit-1/rules.d/50-useless-vpn.rules` (CC2),
- `/etc/systemd/system/vpn-client.service.d/gui.conf` with `RestartPreventExitStatus=1` (CC3),
- `postinst`: `groupadd --system vpnusers` if missing, `mkdir -p /etc/vpnclient` (CC4), and a note to add users with `usermod -aG vpnusers <user>` and log in again.

It depends on the core package (vpnctl, vpn-client and the unit). The AppImage can't install system files: on first start it checks for the rule, the group and CC1, and shows what to run.
