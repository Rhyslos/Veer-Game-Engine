//! The icon table: every icon's name and its drawing, as path text on a
//! 16 × 16 grid ([`super::reader`] says how the text is read).
//!
//! The drawings are the project lead's own, from the design's screens and
//! the earlier engine's table. Only the icons Veer uses are here: each
//! comes over when a feature needs it. Nothing is taken from an icon
//! library or another program.
//!
//! An entry is the icon's name in code, its name in the design's files,
//! how heavy its lines are ([`Weight`]), and its parts: `lines` are
//! stroked, `fills` filled, `dashed` stroked in dashes (so long on, so
//! long off, in grid units), `faint` stroked at half strength.

/// How heavy an icon's lines are, as the design draws that kind of icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Weight {
    /// Nearly every icon.
    Line,
    /// Small marks that must carry: an error's cross, a warning, close,
    /// back.
    Mark,
}

/// One icon's drawing: its parts, each a list of paths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drawing {
    /// How heavy its lines are.
    pub(crate) weight: Weight,
    /// Paths stroked with the icon's colour.
    pub(crate) lines: &'static [&'static str],
    /// Paths filled with it.
    pub(crate) fills: &'static [&'static str],
    /// Paths stroked in dashes.
    pub(crate) dashed: &'static [&'static str],
    /// A dash's length and the gap after it, in grid units.
    pub(crate) dash: [f32; 2],
    /// Paths stroked at half strength.
    pub(crate) faint: &'static [&'static str],
}

macro_rules! icons {
    (@dash) => {
        [0.0, 0.0]
    };
    (@dash $on:literal, $off:literal) => {
        [$on, $off]
    };
    ($(
        $(#[$doc:meta])*
        $name:ident = $label:literal, $weight:ident
        $(, lines: [$($line:literal),* $(,)?])?
        $(, fills: [$($fill:literal),* $(,)?])?
        $(, dashed($on:literal, $off:literal): [$($dash:literal),* $(,)?])?
        $(, faint: [$($faint:literal),* $(,)?])?
        ;
    )*) => {
        /// An icon: a small line drawing on a tab, a button or a row.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub(crate) enum Icon {
            $($(#[$doc])* $name,)*
        }

        impl Icon {
            /// Every icon, in the table's order.
            pub(crate) const ALL: &'static [Self] = &[$(Self::$name),*];

            /// The icon's drawing.
            pub(crate) fn drawing(self) -> Drawing {
                match self {
                    $(Self::$name => Drawing {
                        weight: Weight::$weight,
                        lines: &[$($($line),*)?],
                        fills: &[$($($fill),*)?],
                        dashed: &[$($($dash),*)?],
                        dash: icons!(@dash $($on, $off)?),
                        faint: &[$($($faint),*)?],
                    },)*
                }
            }
        }
    };
}

icons! {
    /// A chevron pointing left: Back to the editor.
    ChevronLeft = "chevron-left", Mark,
        lines: ["M10 3L5 8l5 5"];
    /// Four tiles: Projects.
    FourSquares = "four-squares", Line,
        lines: [
            "M3 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
            "M10 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
            "M3 9h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
            "M10 9h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
        ];
    /// An arrow into a tray: Updates.
    Import = "import", Line,
        lines: ["M8 2v8M4.5 6.5L8 10l3.5-3.5M2.5 12.5v1h11v-1"];
}
