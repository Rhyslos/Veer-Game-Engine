# The top of the repo

| File | What it's for |
| --- | --- |
| `README.md` | The front page: what Veer is, in a few lines. |
| `PLAN.md` | The plan: the games Veer is for, how work is done, the order of features, and the Veer language. |
| `CLAUDE.md` | The rules for working on Veer, read before every change. |
| `description.md` | This file: what's in this folder. Every folder has one, kept up to date. |
| `LICENSE` | The MIT licence: anyone may use, change and share Veer, keeping the copyright line. |
| `Cargo.toml`, `Cargo.lock` | The workspace: its crates, the libraries they use (one version of each, written in the lock file), and the rules every crate's code is checked against. |
| `.gitignore` | What Git leaves out: the build output in `target/`. |
| `rust-toolchain.toml` | The version of Rust everyone builds with. |
| `clippy.toml` | Lets tests stop loudly on a failure, which the code itself may not. |
| `about.toml` | Which licences Veer's libraries may have, for the notices the build writes. |
| `branding/` | Veer's logo, and the picture and icon made from it. |
| `crates/` | Veer's code, one crate for each job. |
| `installer/` | The Windows installer's script. |
| `licenses/` | Licences of what Veer ships besides its own code. |
| `.github/` | GitHub's automatic checks and builds. |
| `docs/` | Notes about building Veer: the roadmap, game code's library, choices to review, tools without a UI yet, where parts come from in the earlier engine, and the scale numbers. |
