# .github/workflows

| File | What it's for |
| --- | --- |
| `build.yml` | On every pull request: formatting, lints and tests on Windows, then the program, kept as a download named `veer-game-engine-windows` to try before merging. On every merge into main, also: the installer, published as release `build-<number>` (also under its old name, `veer-setup.exe`, so copies installed before the rename update across), which installed copies update to by themselves. The ten newest releases are kept. |
