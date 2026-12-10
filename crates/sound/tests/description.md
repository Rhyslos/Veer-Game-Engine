# sound/tests

Test files for the `sound` crate; the tests themselves are in `../src/tests.rs`.

| Folder | What it holds |
| --- | --- |
| `data/` | Small sound files the tests read: good Ogg Vorbis files (`silence_22k.ogg`, `tone_mono_44k.ogg`, `tone_stereo_48k.ogg`, `tone_six_channels.ogg`, and `tone_many_pages.ogg`, four seconds on four pages, for moving about in), two damaged ones fuzzing found (`huge_codebook.ogg`, `huge_comment_count.ogg`, whose headers claim far more than they hold), `chained_huge_codebook.ogg` (a good sound followed by the damaged one: a chained Ogg, refused), and `chained_after_stray_byte.ogg` (a good sound, one stray byte, then a second stream, refused for the stray byte). It has no description of its own, as the tests read its files as data. |
