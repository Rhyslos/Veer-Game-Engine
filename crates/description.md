# crates

Veer's code, one crate for each job.

| Crate | What it does |
| --- | --- |
| `app/` | The program itself (`veer.exe`): for now, the launcher, which shows which build this is and keeps Veer up to date. |
| `updater/` | Finding, downloading and checking new builds of Veer on GitHub, and starting their installer. Used only by `app`. |
