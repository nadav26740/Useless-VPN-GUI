# TODO

Follow the stages in order. Tick a box when its unit is done, built and tested.

## Stage 0: decisions and design
- [x] 0a Scope, stack, socket access, lifecycle (`01-decisions.md` G1–G14), 2026-12-17
- [x] 0b Layout A chosen from mockups A/B/C, frontend React 19 + TS (G5, G15), 2026-12-17
- [ ] 0c Owner reviews the SRD and closes A-001 to A-007 in `02-requirements.md` §6
- [ ] 0d Owner approves CC1–CC4 in the core repo (`05-core-changes.md`)

## Stage 1: core changes (in `useless-vpn`)
- [ ] 1 CC1 `paths.control_socket_group`, socket `0660 root:<group>`, docs and threat model
- [ ] 2 CC2 polkit rule, CC3 `RestartPreventExitStatus=1`, CC4 `vpnctl import` creates `--dir`
- [ ] 3 Record real vpnctl outputs for every row of `03` §3 into `crates/gui-core/tests/fake/recordings/`

## Stage 2: skeleton
- [ ] 4 Tauri 2 + React 19 + Vite + TS project, lint, format, CI (build, test, clippy)
- [ ] 5 Capability file with only the commands of `03` §5, CSP, bundled fonts, tokens (`04` §6)
- [ ] 6 Single instance, tray with the five icons and the menu, hide-on-close, no-tray fallback (REQ-041–045)

## Stage 3: backend
- [x] 7 `vpnctl::parse` and its unit tests (every line of `03` §3), with the exit-code mapping (`vpnctl::exit`), 22 tests
- [ ] 8 `vpnctl::Runner` with timeouts, the fake vpnctl, integration tests
- [ ] 9 `ServiceControl` over D-Bus: start, stop, properties, `PropertiesChanged`
- [ ] 10 `EventWatcher` with backoff restart, `StatusPoller` with rates
- [x] 11 `state::Machine` and its transition tests (`03` §4), with `failure` (client log line → kind), 24 tests
- [ ] 12 `LastError` from the journal with the D-Bus fallback, failure mapping (`04` §5)
- [ ] 13 `settings::Catalog` and checks (done: `settings.rs`, `conf.rs`), `BundleImporter` with pkexec (open)
- [ ] 14 Tauri commands and events, hand-written TS types with shared JSON fixtures (G22)

## Stage 4: frontend
- [ ] 15 App shell, reducer, tabs, `api/` wrappers
- [ ] 16 Status tab: ring, main button, traffic card with sparkline, quick switches
- [ ] 17 Fingerprint screen and Failure screen
- [ ] 18 Settings tab (live and file modes)
- [ ] 19 Events tab with copy
- [ ] 20 Import tab: pick, preview, import, force, delete bundle file
- [ ] 21 Light theme, keyboard navigation, contrast check (NFR-016–019)

## Stage 5: packaging
- [ ] 22 `.deb` with polkit rule, unit drop-in, postinst; AppImage with the first-start check
- [ ] 23 Autostart option (REQ-040), notifications (INT-005)

## Stage 6: verification
- [ ] 24 End-to-end tests with tauri-driver against the fake vpnctl
- [ ] 25 Manual run against the real core on GNOME (with AppIndicator) and KDE: every user story, happy and exception paths
- [ ] 26 Measure NFR-001–005 and write the numbers here
