// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text of a page as the view beside the draft lays it over the drawn
//! page, so that it can be selected, copied and dragged into a field: each
//! word with the box it covers, in the order the page is read.
//!
//! The words are those the reader found and ordered ([`PageLayout`]), so the
//! view selects exactly the text the values were read from. A box spans the
//! word from where its first character starts to where its last one ends,
//! and, the same for all words of a line, from as high above the baseline to
//! as low below it as its fonts reach, as their files embedded in the PDF
//! say, the way common PDF viewers place their text. Where a font does not
//! say, the shares those viewers fall back to stand in.

use doc2einvoice_pdf::{Extent, Line, PageLayout, Word};
use serde::Serialize;
use ts_rs::TS;

/// How far the box of a word whose font does not say reaches above its
/// baseline, as a share of its font size, and below it: what common PDF
/// viewers fall back to, eight tenths of the em square above the baseline
/// and the remaining two below.
pub const FALLBACK: Extent = Extent {
    above: 0.8,
    below: 0.2,
};

/// The text of one page, in the order it is read.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageText {
    /// The lines, block after block, each block from top to bottom.
    pub lines: Vec<TextLine>,
}

/// One line of words on a page.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TextLine {
    /// The words from left to right. Never empty.
    pub words: Vec<TextWord>,
    /// Whether the line ends a block, so that copying puts an empty line
    /// after it.
    pub ends_block: bool,
}

/// One word and the box it covers, in points from the top left corner of
/// the page as it is shown.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TextWord {
    /// The characters of the word.
    pub text: String,
    /// Where the box begins.
    pub left: f64,
    /// Where its top lies.
    pub top: f64,
    /// How wide it is: from where the first character starts to where the
    /// last one ends.
    pub width: f64,
    /// How high it is.
    pub height: f64,
}

impl PageText {
    /// The text of a page as the reader ordered it.
    ///
    /// | The page                              | Its text                    |
    /// | ------------------------------------- | --------------------------- |
    /// | no text, as a scanned page            | no lines                    |
    /// | one block of lines                    | its lines, the last ending  |
    /// |                                       | the block                   |
    /// | several blocks                        | block after block, each     |
    /// |                                       | last line ending its block  |
    /// | a word drawn right to left, its end   | a box of no width, never    |
    /// | before its start                      | one turned inside out       |
    /// | words of fonts that reach differently | each as high and as low as  |
    /// | on one line                           | the furthest of them        |
    /// | a font whose file says nothing        | [`FALLBACK`]                |
    #[must_use]
    pub fn of(layout: &PageLayout) -> Self {
        let lines = layout
            .blocks
            .iter()
            .flat_map(|block| {
                let last = block.lines.len().saturating_sub(1);
                block
                    .lines
                    .iter()
                    .enumerate()
                    .map(move |(at, line)| TextLine::of(line, at == last))
            })
            .collect();
        Self { lines }
    }
}

impl TextLine {
    /// A line whose words all span as high and as low as its fonts reach.
    fn of(line: &Line, ends_block: bool) -> Self {
        let reach = line
            .words
            .iter()
            .map(extent_of)
            .reduce(Extent::union)
            .unwrap_or(Extent {
                above: 0.0,
                below: 0.0,
            });
        Self {
            words: line
                .words
                .iter()
                .map(|word| TextWord::of(word, reach))
                .collect(),
            ends_block,
        }
    }
}

/// How far the fonts of a word reach above and below its baseline, in
/// points: as they say, else by [`FALLBACK`].
fn extent_of(word: &Word) -> Extent {
    word.extent.unwrap_or(Extent {
        above: FALLBACK.above * word.font_size,
        below: FALLBACK.below * word.font_size,
    })
}

impl TextWord {
    /// A word whose box reaches as `reach` says above and below its baseline.
    fn of(word: &Word, reach: Extent) -> Self {
        Self {
            text: word.text.clone(),
            left: word.left,
            top: word.baseline - reach.above,
            width: (word.right - word.left).max(0.0),
            height: reach.above + reach.below,
        }
    }
}

#[cfg(test)]
mod tests {
    use doc2einvoice_pdf::{Block, Extent, Line, PageLayout, Word};

    use super::*;

    /// The font size of the words of the tests.
    const SIZE: f64 = 10.0;

    /// How far a font of the tests reaches, as its file says, at [`SIZE`].
    const SAID: Extent = Extent {
        above: 9.0,
        below: 2.5,
    };

    /// A word whose font says nothing.
    fn word(text: &str, left: f64, right: f64, baseline: f64) -> Word {
        Word {
            text: text.to_owned(),
            left,
            right,
            ends: Vec::new(),
            baseline,
            font_size: SIZE,
            extent: None,
        }
    }

    /// A word whose font says how far it reaches.
    fn said(text: &str, left: f64, right: f64, baseline: f64, extent: Extent) -> Word {
        Word {
            extent: Some(extent),
            ..word(text, left, right, baseline)
        }
    }

    fn line(words: Vec<Word>) -> Line {
        Line { words }
    }

    fn page(blocks: Vec<Vec<Line>>) -> PageLayout {
        PageLayout {
            blocks: blocks.into_iter().map(|lines| Block { lines }).collect(),
            off_axis_glyphs: 0,
            copied_glyphs: 0,
        }
    }

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-9
    }

    #[test]
    fn a_page_without_text_has_no_lines() {
        assert_eq!(PageText::of(&page(Vec::new())).lines, Vec::new());
    }

    #[test]
    fn lines_follow_block_after_block_and_the_last_of_each_ends_it() {
        let text = PageText::of(&page(vec![
            vec![
                line(vec![word("Invoice", 10.0, 50.0, 20.0)]),
                line(vec![
                    word("No.", 10.0, 25.0, 32.0),
                    word("4711", 30.0, 52.0, 32.0),
                ]),
            ],
            vec![line(vec![word("Total", 10.0, 40.0, 80.0)])],
        ]));
        let words: Vec<(Vec<&str>, bool)> = text
            .lines
            .iter()
            .map(|line| {
                (
                    line.words.iter().map(|word| word.text.as_str()).collect(),
                    line.ends_block,
                )
            })
            .collect();
        assert_eq!(
            words,
            vec![
                (vec!["Invoice"], false),
                (vec!["No.", "4711"], true),
                (vec!["Total"], true),
            ]
        );
    }

    #[test]
    fn a_word_reaches_as_far_as_its_font_says() {
        let text = PageText::of(&page(vec![vec![line(vec![said(
            "4711", 30.0, 52.0, 100.0, SAID,
        )])]]));
        let box_of = &text.lines[0].words[0];
        assert!(close(box_of.left, 30.0));
        assert!(close(box_of.width, 22.0));
        assert!(close(box_of.top, 100.0 - SAID.above));
        assert!(close(box_of.height, SAID.above + SAID.below));
    }

    #[test]
    fn a_word_whose_font_says_nothing_reaches_as_common_viewers_assume() {
        let text = PageText::of(&page(vec![vec![line(vec![word("x", 0.0, 5.0, 100.0)])]]));
        let box_of = &text.lines[0].words[0];
        assert!(close(box_of.top, 100.0 - FALLBACK.above * SIZE));
        assert!(close(
            box_of.height,
            (FALLBACK.above + FALLBACK.below) * SIZE
        ));
    }

    #[test]
    fn the_words_of_a_line_all_reach_as_far_as_the_furthest_font() {
        let high = Extent {
            above: 12.0,
            below: 1.0,
        };
        let text = PageText::of(&page(vec![vec![line(vec![
            said("Total", 0.0, 20.0, 100.0, SAID),
            said("EUR", 25.0, 40.0, 100.0, high),
        ])]]));
        for box_of in &text.lines[0].words {
            assert!(close(box_of.top, 100.0 - high.above), "{box_of:?}");
            assert!(close(box_of.height, high.above + SAID.below), "{box_of:?}");
        }
    }

    #[test]
    fn a_word_whose_end_lies_before_its_start_has_no_width() {
        let text = PageText::of(&page(vec![vec![line(vec![word("x", 50.0, 40.0, 20.0)])]]));
        assert!(text.lines[0].words[0].width.abs() < f64::EPSILON);
    }
}
