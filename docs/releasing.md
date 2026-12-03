---
title: Releasing
weight: 18
---

Publication is a separate, explicitly authorized step.

1. Update `Cargo.toml`, `CHANGELOG.md` and the README, run the checks in [testing](testing.md), and merge to `main`.
2. Check the crate name is still free on crates.io and review the contents with `cargo package --list`.
3. Run `cargo publish --dry-run`, then `cargo publish` from the package directory.
4. Tag the published commit `v<version>`.
