// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a font does to the size, the advance and the text of its characters.
//!
//! Input table. Each row is one test below.
//!
//! | page                                                 | expected                          |
//! |------------------------------------------------------|-----------------------------------|
//! | a font the file does not carry and no reader knows,  | the stated font size; words as    |
//! | with widths of its own                               | the widths of the file place them |
//! | text condensed to half its width                     | the stated font size; the words   |
//! |                                                      | half as wide; words kept apart    |
//! | a word whose letters are spaced out                  | one word                          |
//! | doubled letters and digits in heavily condensed text | every character is read           |
//! | text that is filled and outlined, to look bold       | every character once              |
//! | text that is outlined only                           | read                              |
//! | an amount filled and another outlined over it        | both are read                     |
//! | a character the file maps to a very long text        | not kept, counted as unreadable   |
//! | a character the file maps to a ligature              | kept with its letters             |
//! | a TrueType font embedded in the file                 | each character reaches as far as  |
//! |                                                      | the font says, at its size        |
//! | an embedded font that says it reaches three times    | no reach: the font is damaged     |
//! | its size                                             |                                   |
//! | an embedded font without units per em                | no reach                          |
//! | an embedded font that says it reaches nothing above  | no reach                          |
//! | its baseline                                         |                                   |
//! | an embedded font whose descent has the wrong sign    | read by its size, as fonts that   |
//! |                                                      | store it so are read              |

mod support;

use std::fmt::Write as _;

use doc2einvoice_pdf::{Extent, Glyph, PageLayout, PdfError, Word, read};
use support::{FIRST_EXTRA_OBJECT, FONT_SIZE, pdf, pdf_with_font, stream, text_at};

const X: f64 = 50.0;
const Y: f64 = 700.0;
const TOLERANCE: f64 = 0.01;

/// Codes of the characters the unknown font covers: the printable ASCII.
const FIRST_CODE: u8 = 32;
const LAST_CODE: u8 = 126;
/// Every character of the unknown font is this wide, in thousandths of the
/// font size. No real font has such widths, so a reader that takes the
/// widths of a substitute instead is found out.
const UNKNOWN_FONT_WIDTH: u16 = 700;

/// A font that is not in the file and that no reader can know by its name.
fn unknown_font() -> (String, Vec<String>) {
    let widths: Vec<String> = (FIRST_CODE..=LAST_CODE)
        .map(|_| UNKNOWN_FONT_WIDTH.to_string())
        .collect();
    let font = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Quillon /Encoding /WinAnsiEncoding \
         /FirstChar {FIRST_CODE} /LastChar {LAST_CODE} /Widths [{}] \
         /FontDescriptor {FIRST_EXTRA_OBJECT} 0 R >>",
        widths.join(" ")
    );
    let descriptor = "<< /Type /FontDescriptor /FontName /Quillon /Flags 32 \
                      /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 \
                      /CapHeight 700 /StemV 80 >>"
        .to_owned();
    (font, vec![descriptor])
}

/// Helvetica with a table that maps the letter A to `text`, given as the
/// hexadecimal digits of its UTF-16 code units.
fn font_mapping_a_to(text_hex: &str) -> (String, Vec<String>) {
    let font = format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding \
         /ToUnicode {FIRST_EXTRA_OBJECT} 0 R >>"
    );
    let table = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
         1 beginbfchar\n<41> <{text_hex}>\nendbfchar\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend"
    );
    (font, vec![stream(&table)])
}

fn words_of(data: &[u8]) -> Result<Vec<Word>, PdfError> {
    let pages = read(data)?;
    Ok(PageLayout::of(&pages[0])
        .blocks
        .into_iter()
        .flat_map(|block| block.lines)
        .flat_map(|line| line.words)
        .collect())
}

fn texts(words: &[Word]) -> Vec<&str> {
    words.iter().map(|word| word.text.as_str()).collect()
}

fn has_stated_size(glyphs: &[Glyph]) -> bool {
    glyphs
        .iter()
        .all(|glyph| (glyph.font_size - FONT_SIZE).abs() < TOLERANCE)
}

#[test]
fn an_unknown_font_keeps_its_size_and_widths() -> Result<(), PdfError> {
    let (font, extra) = unknown_font();
    let data = pdf_with_font(&text_at(X, Y, "Invoice 4711"), &font, &extra);
    let pages = read(&data)?;
    let words = words_of(&data)?;

    assert!(has_stated_size(&pages[0].glyphs));
    assert_eq!(texts(&words), ["Invoice", "4711"]);
    let letters = "Invoice".len();
    let expected_width =
        f64::from(u32::try_from(letters).unwrap_or(0)) * FONT_SIZE * f64::from(UNKNOWN_FONT_WIDTH)
            / 1000.0;
    assert!((words[0].right - words[0].left - expected_width).abs() < TOLERANCE);
    Ok(())
}

#[test]
fn condensed_text_keeps_its_size() -> Result<(), PdfError> {
    let plain = format!("BT /F1 {FONT_SIZE} Tf {X} {Y} Td (Invoice 4711) Tj ET");
    let condensed = format!("BT /F1 {FONT_SIZE} Tf 50 Tz {X} {Y} Td (Invoice 4711) Tj ET");
    let plain_words = words_of(&pdf(&plain))?;
    let condensed_data = pdf(&condensed);
    let condensed_words = words_of(&condensed_data)?;

    assert!(has_stated_size(&read(&condensed_data)?[0].glyphs));
    assert_eq!(texts(&condensed_words), ["Invoice", "4711"]);
    let plain_width = plain_words[0].right - plain_words[0].left;
    let condensed_width = condensed_words[0].right - condensed_words[0].left;
    assert!((condensed_width - plain_width / 2.0).abs() < TOLERANCE);
    Ok(())
}

#[test]
fn spaced_out_letters_are_one_word() -> Result<(), PdfError> {
    // Every letter is followed by three points of extra space.
    let content = format!("BT /F1 {FONT_SIZE} Tf 3 Tc {X} {Y} Td (TOTAL) Tj ET");

    assert_eq!(texts(&words_of(&pdf(&content))?), ["TOTAL"]);
    Ok(())
}

#[test]
fn condensed_text_keeps_its_doubled_letters() -> Result<(), PdfError> {
    let content = format!("BT /F1 {FONT_SIZE} Tf 40 Tz {X} {Y} Td (bill ill 11) Tj ET");
    let data = pdf(&content);

    assert_eq!(texts(&words_of(&data)?), ["bill", "ill", "11"]);
    assert_eq!(PageLayout::of(&read(&data)?[0]).copied_glyphs, 0);
    Ok(())
}

#[test]
fn filled_and_outlined_text_is_read_once() -> Result<(), PdfError> {
    const WORD: &str = "Total";
    // Mode 2 fills the letters and draws their contours.
    let content = format!("BT /F1 {FONT_SIZE} Tf 2 Tr {X} {Y} Td ({WORD}) Tj ET");
    let pages = read(&pdf(&content))?;

    assert_eq!(pages[0].glyphs.len(), WORD.len());
    assert_eq!(PageLayout::of(&pages[0]).copied_glyphs, 0);
    Ok(())
}

#[test]
fn outlined_text_is_read() -> Result<(), PdfError> {
    // Mode 1 draws the contours only.
    let content = format!("BT /F1 {FONT_SIZE} Tf 1 Tr {X} {Y} Td (Total) Tj ET");

    assert_eq!(texts(&words_of(&pdf(&content))?), ["Total"]);
    Ok(())
}

#[test]
fn another_text_outlined_over_a_filled_one_is_read() -> Result<(), PdfError> {
    const FILLED: &str = "100,00";
    const OUTLINED: &str = "999,99";
    // The digits of a font are equally wide, so both amounts put their
    // characters at the same places.
    let content = format!(
        "BT /F1 {FONT_SIZE} Tf {X} {Y} Td ({FILLED}) Tj ET\n\
         BT /F1 {FONT_SIZE} Tf 1 Tr {X} {Y} Td ({OUTLINED}) Tj ET"
    );
    let pages = read(&pdf(&content))?;
    let read_text: String = pages[0].glyphs.iter().map(|g| g.text.as_str()).collect();

    assert_eq!(read_text, format!("{FILLED}{OUTLINED}"));
    Ok(())
}

#[test]
fn a_character_mapped_to_a_long_text_is_not_kept() -> Result<(), PdfError> {
    const REPETITIONS: usize = 100;
    let (font, extra) = font_mapping_a_to(&"0058".repeat(REPETITIONS));
    let pages = read(&pdf_with_font(&text_at(X, Y, "AB"), &font, &extra))?;

    let kept: Vec<&str> = pages[0].glyphs.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(kept, ["B"]);
    assert_eq!(pages[0].unreadable_glyphs, 1);
    Ok(())
}

#[test]
fn a_character_mapped_to_a_ligature_is_kept() -> Result<(), PdfError> {
    // The letters f, f and i.
    let (font, extra) = font_mapping_a_to("006600660069");
    let pages = read(&pdf_with_font(&text_at(X, Y, "A"), &font, &extra))?;

    let kept: Vec<&str> = pages[0].glyphs.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(kept, ["ffi"]);
    Ok(())
}

/// The units per em of the font made for the tests.
const UNITS_PER_EM: u16 = 1000;
/// How far that font says it reaches above and below its baseline, in its
/// units: shares no common font has, so that a reader taking any other
/// value is found out.
const ASCENDER: i16 = 937;
const DESCENDER: i16 = -281;
/// The square of the letter A, in the units of the font, and how far the
/// letter moves the next.
const SQUARE_WIDTH: i16 = 500;
const SQUARE_HEIGHT: i16 = 700;
const ADVANCE: i16 = 600;

/// A TrueType font of two glyphs, an empty one and a square for the letter
/// A, that says it reaches `ascender` above and `descender` below its
/// baseline, at `units_per_em`: the smallest font a PDF can embed and a
/// reader draws, made here so that the test sets what it reads.
fn true_type(units_per_em: u16, ascender: i16, descender: i16) -> Vec<u8> {
    let tables: [(&[u8; 4], Vec<u8>); 8] = [
        (b"cmap", character_map()),
        (b"glyf", square()),
        (b"head", header(units_per_em)),
        (b"hhea", horizontal_header(ascender, descender)),
        (b"hmtx", horizontal_metrics()),
        (b"loca", locations()),
        (b"maxp", maximum_profile()),
        (b"post", postscript()),
    ];
    let mut font = Vec::new();
    be32(&mut font, 0x0001_0000);
    for value in [8, 128, 3, 0] {
        be16(&mut font, value);
    }
    let mut offset = 12 + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in &tables {
        font.extend_from_slice(*tag);
        be32(&mut font, 0);
        be32(&mut font, u32::try_from(offset).unwrap_or(0));
        be32(&mut font, u32::try_from(data.len()).unwrap_or(0));
        let mut padded = data.clone();
        padded.resize(data.len().next_multiple_of(4), 0);
        offset += padded.len();
        body.extend_from_slice(&padded);
    }
    font.extend_from_slice(&body);
    font
}

fn be16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn be32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

/// A signed value as the bits a font writes it with.
const fn signed(value: i16) -> u16 {
    u16::from_ne_bytes(value.to_ne_bytes())
}

/// The square of the letter A: four points on the curve, from the origin
/// anticlockwise.
fn square() -> Vec<u8> {
    let mut glyph = Vec::new();
    for value in [1, 0, 0, signed(SQUARE_WIDTH), signed(SQUARE_HEIGHT), 3, 0] {
        be16(&mut glyph, value);
    }
    glyph.extend_from_slice(&[0x01; 4]);
    for delta in [0, SQUARE_WIDTH, 0, -SQUARE_WIDTH, 0, 0, SQUARE_HEIGHT, 0] {
        be16(&mut glyph, signed(delta));
    }
    glyph
}

fn header(units_per_em: u16) -> Vec<u8> {
    let mut head = Vec::new();
    be32(&mut head, 0x0001_0000);
    be32(&mut head, 0x0001_0000);
    be32(&mut head, 0);
    be32(&mut head, 0x5F0F_3CF5);
    be16(&mut head, 0);
    be16(&mut head, units_per_em);
    head.extend_from_slice(&[0; 16]);
    for value in [
        0,
        0,
        signed(SQUARE_WIDTH),
        signed(SQUARE_HEIGHT),
        0,
        8,
        2,
        0,
        0,
    ] {
        be16(&mut head, value);
    }
    head
}

fn horizontal_header(ascender: i16, descender: i16) -> Vec<u8> {
    let mut hhea = Vec::new();
    be32(&mut hhea, 0x0001_0000);
    for value in [
        signed(ascender),
        signed(descender),
        0,
        signed(ADVANCE),
        0,
        0,
        signed(SQUARE_WIDTH),
        1,
        0,
        0,
    ] {
        be16(&mut hhea, value);
    }
    hhea.extend_from_slice(&[0; 10]);
    be16(&mut hhea, 2);
    hhea
}

fn maximum_profile() -> Vec<u8> {
    let mut profile = Vec::new();
    be32(&mut profile, 0x0001_0000);
    be16(&mut profile, 2);
    for value in [4, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0] {
        be16(&mut profile, value);
    }
    profile
}

fn horizontal_metrics() -> Vec<u8> {
    let mut metrics = Vec::new();
    for value in [signed(ADVANCE), 0, signed(ADVANCE), 0] {
        be16(&mut metrics, value);
    }
    metrics
}

/// One byte for each code of the Macintosh roman encoding: A is glyph 1.
fn character_map() -> Vec<u8> {
    let mut table = Vec::new();
    for value in [0, 1, 1, 0] {
        be16(&mut table, value);
    }
    be32(&mut table, 12);
    for value in [0, 262, 0] {
        be16(&mut table, value);
    }
    let mut codes = [0_u8; 256];
    codes[usize::from(b'A')] = 1;
    table.extend_from_slice(&codes);
    table
}

/// Where each glyph begins, in halves of bytes: the empty one, then the
/// square.
fn locations() -> Vec<u8> {
    let half = u16::try_from(square().len() / 2).unwrap_or(0);
    let mut table = Vec::new();
    for value in [0, 0, half] {
        be16(&mut table, value);
    }
    table
}

fn postscript() -> Vec<u8> {
    let mut table = Vec::new();
    be32(&mut table, 0x0003_0000);
    table.extend_from_slice(&[0; 28]);
    table
}

/// That font embedded in the file as the font of the page, its bytes written
/// as hexadecimal digits so that the file stays text.
fn embedded(font_file: &[u8]) -> (String, Vec<String>) {
    let font = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Testsquare /Encoding /WinAnsiEncoding \
         /FirstChar 65 /LastChar 65 /Widths [{ADVANCE}] /FontDescriptor {FIRST_EXTRA_OBJECT} 0 R >>"
    );
    let descriptor = format!(
        "<< /Type /FontDescriptor /FontName /Testsquare /Flags 32 /FontBBox [0 0 {SQUARE_WIDTH} {SQUARE_HEIGHT}] \
         /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight {SQUARE_HEIGHT} /StemV 80 \
         /FontFile2 {} 0 R >>",
        FIRST_EXTRA_OBJECT + 1
    );
    let hex = font_file.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a string cannot fail.
        let _ = write!(hex, "{byte:02X}");
        hex
    });
    let file = format!(
        "<< /Length {} /Length1 {} /Filter /ASCIIHexDecode >>\nstream\n{hex}>\nendstream",
        hex.len() + 1,
        font_file.len()
    );
    (font, vec![descriptor, file])
}

/// The reach of the characters of a page drawn with the letter A of `font`.
fn reach_with(font_file: &[u8]) -> Result<Vec<Option<Extent>>, PdfError> {
    let (font, extra) = embedded(font_file);
    let pages = read(&pdf_with_font(&text_at(X, Y, "AA"), &font, &extra))?;
    Ok(pages[0].glyphs.iter().map(|glyph| glyph.extent).collect())
}

#[test]
fn a_character_of_an_embedded_font_reaches_as_far_as_the_font_says() -> Result<(), PdfError> {
    let reach = reach_with(&true_type(UNITS_PER_EM, ASCENDER, DESCENDER))?;
    let scale = FONT_SIZE / f64::from(UNITS_PER_EM);
    assert_eq!(reach.len(), 2, "{reach:?}");
    for extent in reach {
        let extent = extent.ok_or(PdfError::Invalid)?;
        assert!((extent.above - f64::from(ASCENDER) * scale).abs() < TOLERANCE);
        assert!((extent.below + f64::from(DESCENDER) * scale).abs() < TOLERANCE);
    }
    Ok(())
}

#[test]
fn a_font_that_says_it_reaches_three_times_its_size_is_not_believed() -> Result<(), PdfError> {
    let three_times = i16::try_from(3 * UNITS_PER_EM).unwrap_or(i16::MAX);
    assert_eq!(
        reach_with(&true_type(UNITS_PER_EM, three_times, DESCENDER))?,
        [None, None]
    );
    Ok(())
}

#[test]
fn a_font_without_units_per_em_tells_no_reach() -> Result<(), PdfError> {
    let reach = reach_with(&true_type(0, ASCENDER, DESCENDER))?;
    assert_eq!(reach.len(), 2, "both characters are read");
    assert!(reach.iter().all(Option::is_none), "{reach:?}");
    Ok(())
}

#[test]
fn a_font_that_reaches_nothing_above_its_baseline_tells_no_reach() -> Result<(), PdfError> {
    assert_eq!(
        reach_with(&true_type(UNITS_PER_EM, 0, DESCENDER))?,
        [None, None]
    );
    Ok(())
}

#[test]
fn a_font_whose_descent_has_the_wrong_sign_is_read_by_its_size() -> Result<(), PdfError> {
    let right = reach_with(&true_type(UNITS_PER_EM, ASCENDER, DESCENDER))?;
    assert_eq!(
        reach_with(&true_type(UNITS_PER_EM, ASCENDER, -DESCENDER))?,
        right
    );
    Ok(())
}
