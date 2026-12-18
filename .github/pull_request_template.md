## What and why

<!-- What does this change, and which issue does it close? For example: Closes #12 -->

## How it was tested

<!-- What you ran or tried. For a change you can see, add a screenshot. -->

## Checklist

- [ ] `npm test`, `npm run build`, `cargo fmt --check`, `cargo test` and `cargo clippy --all-targets -- -D warnings` pass
- [ ] No new dependency, or it was agreed in an issue first
- [ ] Docs in `SRD/` and the README are updated if this changes a decision, a requirement or how the GUI is used
- [ ] The GUI still never runs as root, never uses a shell, and never reads key material
