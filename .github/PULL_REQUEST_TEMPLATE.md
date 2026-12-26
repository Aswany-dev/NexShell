## Summary
Briefly describe the changes and the problem solved.

## Related Issues
Closes #

## Type of Change
- [ ] Bug fix
- [ ] New feature / simulated command
- [ ] Academy lesson / challenge content
- [ ] Updater / release engineering
- [ ] Documentation / UI polish

## Verification Checklist
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] Frontend `npm run typecheck && npm run build` (if UI changed)
- [ ] Confirmed zero host command execution (`std::process::Command`) in simulation crates
- [ ] Updated `CHANGELOG.md` if user-facing
