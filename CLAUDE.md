# CLAUDE.md

Instructions for Claude Code working in this repository.

## What this is

The desktop GUI for the useless-vpn client (core repo: `~/infinity/gits/useless-vpn`). Tauri 2 with a Rust backend and a React 19 + TypeScript frontend. Client only; it controls the client through the CLI programs `vpnctl` and `pkexec` (it runs `vpn-client` itself as a child), never through the control socket directly.

## Source of truth, in this order

1. `SRD/docs/01-decisions.md`: decisions agreed with the owner. Don't change them silently.
2. `SRD/docs/02-requirements.md`: requirements with IDs. Reference the ID in code comments and tests where it helps.
3. `SRD/docs/03-architecture.md` (modules, the vpnctl output contract, state machine, IPC) and `04-ui-design.md` (screens, words, tokens).
4. `SRD/docs/06-build-and-conventions.md`: layout, dependencies, style, tests.

The core's own SRD wins on how the client behaves. If docs disagree, report it to the owner instead of guessing.

## How to work

- Follow `SRD/TODO.md` in order. Tick a box when its unit is built and tested.
- Keep it small (G23): no new module, abstraction or dependency unless the owner asks.
- Build and test after every task: `npm test`, `npm run build`, and in `src-tauri/`: `cargo fmt --check`, `cargo test`, `cargo clippy --all-targets -- -D warnings`.
- Run `cargo clean` in `src-tauri/` when the build cache grows past a few GB.
- Dependencies: only those in `06` §3. Only popular, well-maintained ones; ask the owner before adding a less-known one.
- Never touch the core repo from here. Core changes are listed in `SRD/docs/05-core-changes.md` and need the owner's approval there.
- The GUI never runs as root, never uses a shell to start a process, and never reads key material.
- Change SRD files only to tick TODO boxes, or when the owner approves a design change; update the matching doc in the same commit.
