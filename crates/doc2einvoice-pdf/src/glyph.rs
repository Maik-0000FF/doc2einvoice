// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a reader delivers: the characters of a page with their places.

/// One character drawn on a page.
///
/// All lengths are in points and all places in the coordinates of the
/// displayed page (see the crate documentation).
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// The text the character stands for. Usually one character; a ligature
    /// stands for several.
    pub text: String,
    /// Horizontal place of the origin: where the character starts on its
    /// baseline.
    pub x: f64,
    /// Vertical place of the origin, which lies on the baseline.
    pub y: f64,
    /// How far the next character is moved along the baseline. Zero if the
    /// font does not state it.
    pub advance: f64,
    /// Size of the font as it appears on the page.
    pub font_size: f64,
    /// Angle of the baseline in radians. Zero is text running to the right.
    pub rotation: f64,
    /// How far its font reaches above and below the baseline, at its size,
    /// as the font file embedded in the PDF says; none where the font has no
    /// file that says so, as Type 1 fonts, characters drawn by instructions
    /// of the file (Type 3) and characters read by other means.
    pub extent: Option<Extent>,
}

/// How far a font reaches above and below the baseline, in points, or as
/// shares of its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    /// Above the baseline.
    pub above: f64,
    /// Below the baseline.
    pub below: f64,
}

impl Extent {
    /// The extent that covers both.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            above: self.above.max(other.above),
            below: self.below.max(other.below),
        }
    }
}

/// The characters of one page.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Width of the visible page.
    pub width: f64,
    /// Height of the visible page.
    pub height: f64,
    /// The characters in the order the file draws them, which need not be the
    /// order they are read in.
    pub glyphs: Vec<Glyph>,
    /// Characters that are drawn but could not be read: the file does not say
    /// which text they stand for, or their place is not a usable number.
    pub unreadable_glyphs: usize,
}
