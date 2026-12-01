# .github/workflows

| File | What it's for |
| --- | --- |
| `build.yml` | On every pull request: formatting, lints and tests on Windows, then the program, kept as a download named `veer-windows` to try before merging. On every merge into main, also: the installer, published as release `build-<number>`, which installed copies update to by themselves. The ten newest releases are kept. |
