# patches/triple_buffer

Hands the newest value from one thread (the writer) to another (the reader) without either waiting: the part of the `triple_buffer` crate's interface that Kira uses to pass commands to its sound thread. It stands in for `triple_buffer` (MPL-2.0), written for the earlier engine from the interface alone, with no code from the original.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The stand-in's settings: named and numbered as the crate it stands in for, so the root `Cargo.toml`'s `[patch.crates-io]` can point Kira here. |
| `src/` | `lib.rs`: the whole stand-in (three slots, each owned by one side at a time, swapped in one atomic step) and its tests. |
