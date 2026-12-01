# updater/src

| File | What it's for |
| --- | --- |
| `lib.rs` | Lists the parts and what the crate offers. |
| `release.rs` | Reads GitHub's answer about the newest release, and the checksum file beside the installer, within size limits. A release's tag is `build-` and its number. |
| `fetch.rs` | Talks to GitHub (`Source`): asks for the newest release, and downloads a file while working out its SHA-256, keeping it only if it matches. |
| `check.rs` | One check or download (`run`, `download`), each on a thread of its own (`start`, `start_download`), ending in a `Status`. `Copy` says whether this copy may update itself. |
| `install.rs` | This copy's build number (set when GitHub builds it), whether the installer put it there (`installed.txt` beside it), where updates are downloaded, and starting the installer. |
| `tests.rs` | The tests, with a stand-in for GitHub. |
