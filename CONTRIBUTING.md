# Contributing

Thanks for helping. This repo is the desktop GUI for the [useless-vpn](https://github.com/nadav26740/Useless-VPN) client. Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

- **Bugs and ideas:** open an issue with one of the templates. Search the open issues first.
- **Security problems:** don't open an issue. Follow [SECURITY.md](SECURITY.md).
- **Bigger changes:** open an issue before you write code for a new feature, a new module or a new dependency. The GUI is meant to stay small (about 1500 lines of Rust and TypeScript), so some good ideas are still turned down.
- **The right repo:** how the VPN client connects, routes, logs or answers `vpnctl` belongs to the [core repo](https://github.com/nadav26740/Useless-VPN). This repo only holds the window, the tray icon and the packaging.

## Set up

Install the prerequisites in the README's [Getting Started](README.md#getting-started), then:

```sh
npm ci
npm run tauri dev                              # runs against the vpnctl in /usr/local/bin
VPNCTL=/path/to/fake npm run tauri dev         # another vpnctl, debug builds only
```

## Rules the code follows

The design is in [`SRD/`](SRD/). The main rules:

- **The GUI talks to the client only through the `vpnctl` and `pkexec` programs.** It never opens the control socket itself.
- **The GUI never runs as root**, never starts a process through a shell, and never reads key material such as `client_key`.
- **Dependencies:** only those in [`06-build-and-conventions.md`](SRD/docs/06-build-and-conventions.md) §3. Ask in an issue before adding one.
- **Design changes:** if your change goes against a decision in [`01-decisions.md`](SRD/docs/01-decisions.md) or a requirement in [`02-requirements.md`](SRD/docs/02-requirements.md), say so in the issue first, and update that doc in the same pull request. Mention the requirement ID (such as `REQ-011`) in tests and comments where it helps.
- **Style** ([`06`](SRD/docs/06-build-and-conventions.md) §4): Rust passes `rustfmt` and `clippy` with no `unwrap` or `expect`. TypeScript is `strict` with no `any`, and `invoke`/`listen` are used only in `src/api.ts`. Every function has a doc comment saying what it does, what it takes, what it returns and how it fails. Avoid comments inside function bodies that repeat what the code does.

## Check before you push

These are the same checks CI runs on every push:

```sh
npm test
npm run build
cd src-tauri
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

Add a unit test for new parsing or logic: Rust tests sit next to the code, frontend tests are in `src/helpers.test.ts`.

## Pull requests

1. Fork the repo and create a branch from `main`, such as `feature/profile-names` or `fix/tray-icon`.
2. Keep one topic per pull request.
3. Write commit messages as a short summary of what changed, such as `Settings: log file is read-only`.
4. Open the pull request and fill in its template. For a change you can see, add a screenshot.

## Releases

The maintainer sets the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, then pushes a tag `v<version>`. The release workflow builds the AppImage and attaches it to the GitHub release.

## License

By contributing, you agree that your contributions are licensed under the [Apache License 2.0](LICENSE), like the rest of the project.
