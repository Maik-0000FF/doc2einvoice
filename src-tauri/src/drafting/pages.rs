// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing the pages of a PDF for the view beside the work: the one a draft
//! was read from, or the one the invoice of a check is embedded in.
//!
//! The window asks for a page in the width it shows it at, counted in pixels
//! of the screen, so that a page is sharp at every zoom. It asks through an
//! address of the program's own (`page`), which [`request_of`] reads; the
//! page is drawn with the same family of interpreter the reader finds the
//! values with, so a value lies on the drawn page where the reader placed it.
//!
//! The file is drawn from the bytes kept when it was read, never read again:
//! the view shows the original the draft is made from, whatever became of the
//! file since.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use percent_encoding::percent_decode_str;

use crate::documents::DocumentId;

/// The widest page drawn, in pixels: wider asks are drawn this wide, and the
/// window shows the page enlarged.
pub const MAX_WIDTH: u32 = 8192;

/// The most pixels one drawn page has. A page much longer than wide, such as
/// a till receipt, is drawn smaller than asked for rather than taking
/// hundreds of megabytes.
pub const MAX_PIXELS: u64 = 40_000_000;

/// The threads of the processor left to the window while pages are drawn.
const KEPT_FOR_THE_WINDOW: usize = 1;

/// The most pages drawn at once. A page drawn for a sharp screen takes some
/// tens of megabytes while it is drawn; more at once would add up to a
/// gigabyte on a processor with many threads.
const MOST_AT_ONCE: usize = 4;

/// The PDF of a draft or of a check, as it was read.
pub struct Original {
    /// Where the file was read from. It never reaches the interface.
    pub path: PathBuf,
    /// The file as it was read.
    pub bytes: Arc<Vec<u8>>,
    /// The file read as a PDF once, to draw its pages from.
    pdf: Pdf,
}

impl Original {
    /// The original of a file read from `path`, or nothing if the drawing
    /// interpreter cannot read the file the reader read.
    #[must_use]
    pub fn of(path: PathBuf, bytes: Arc<Vec<u8>>) -> Option<Self> {
        let pdf = catch_unwind(AssertUnwindSafe(|| Pdf::new(Arc::clone(&bytes)).ok())).ok()??;
        Some(Self { path, bytes, pdf })
    }
}

impl fmt::Debug for Original {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Original")
            .field("path", &self.path)
            .field("bytes", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

/// Two originals are the same when they are the same file read once.
impl PartialEq for Original {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.bytes, &other.bytes)
    }
}

/// A page the window asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    /// The draft or the check the page belongs to.
    pub document: DocumentId,
    /// The page, counted from zero.
    pub page: usize,
    /// The width the window shows it at, in pixels of the screen.
    pub width: u32,
}

/// The page the window asks for, from the path of its address: the document,
/// the page and the width, each a number, separated by `/`, which may come
/// encoded as `%2F`.
///
/// | Path                    | Request                       |
/// |-------------------------|-------------------------------|
/// | `/7/0/2560`             | document 7, page 0, 2560 wide |
/// | `/7%2F0%2F2560`         | the same                      |
/// | `/7/0/99999`            | the same, 99999 wide: drawn at most [`MAX_WIDTH`] |
/// | `/7/0/0`                | none: no width                |
/// | `/7/0`, `/7/0/1/2`, `` | none: not three parts         |
/// | `/x/0/100`, `/7/-1/100`, `/7/0/1.5` | none: not whole numbers |
/// | `/7/0/+100`, `/7/0/ 100` | none                         |
#[must_use]
pub fn request_of(path: &str) -> Option<PageRequest> {
    let decoded = percent_decode_str(path).decode_utf8().ok()?;
    let parts: Vec<&str> = decoded.trim_start_matches('/').split('/').collect();
    let [document, page, width] = parts.as_slice() else {
        return None;
    };
    let number = |part: &str| -> Option<u64> {
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let width = u32::try_from(number(width)?)
        .ok()
        .filter(|width| *width > 0)?;
    Some(PageRequest {
        document: DocumentId::from_number(number(document)?),
        page: usize::try_from(number(page)?).ok()?,
        width,
    })
}

/// Why a page was not drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawError {
    /// The file has no such page.
    NoSuchPage,
    /// The interpreter failed on the page.
    Failed,
}

/// Draws a page of the original `width` pixels wide, on white, as PNG.
///
/// | Ask                                         | Drawn                              |
/// |---------------------------------------------|------------------------------------|
/// | a page of the file, a width                 | that page, that wide               |
/// | wider than [`MAX_WIDTH`]                    | [`MAX_WIDTH`] wide                 |
/// | more pixels than [`MAX_PIXELS`] at that width | smaller, within the pixels       |
/// | a page beyond the last                      | refused: no such page              |
/// | a page the interpreter fails on             | refused: failed                    |
///
/// # Errors
///
/// Returns the [`DrawError`] that says why the page was not drawn.
pub fn draw(original: &Original, page: usize, width: u32) -> Result<Vec<u8>, DrawError> {
    let pages = original.pdf.pages();
    let page = pages.get(page).ok_or(DrawError::NoSuchPage)?;
    let (page_width, page_height) = page.render_dimensions();
    let wanted = f64::from(width.min(MAX_WIDTH));
    let height = wanted * f64::from(page_height) / f64::from(page_width).max(1.0);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of pixels far below 2^52"
    )]
    let fitting = (MAX_PIXELS as f64 / (wanted * height).max(1.0))
        .sqrt()
        .min(1.0);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a scale of a page, far within f32"
    )]
    let scale = (wanted * fitting / f64::from(page_width).max(1.0)) as f32;
    let pixmap = catch_unwind(AssertUnwindSafe(|| {
        render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        )
    }))
    .map_err(|_| DrawError::Failed)?;
    let rgb: Vec<u8> = pixmap
        .data()
        .iter()
        .flat_map(|pixel| [pixel.r, pixel.g, pixel.b])
        .collect();
    png_of(u32::from(pixmap.width()), u32::from(pixmap.height()), &rgb).ok_or(DrawError::Failed)
}

/// An image of colours without transparency as PNG, written fast rather than
/// small: it travels only to the window.
fn png_of(width: u32, height: u32, rgb: &[u8]) -> Option<Vec<u8>> {
    let mut written = Vec::new();
    let mut encoder = png::Encoder::new(&mut written, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgb).ok()?;
    writer.finish().ok()?;
    Some(written)
}

/// Lets only so many pages be drawn at once that the window stays quick and
/// the memory small: as many as the processor has threads, less those kept
/// for the window, and never more than [`MOST_AT_ONCE`].
#[derive(Debug)]
pub struct DrawingTurns {
    free: Mutex<usize>,
    released: Condvar,
}

impl Default for DrawingTurns {
    fn default() -> Self {
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        Self {
            free: Mutex::new(
                threads
                    .saturating_sub(KEPT_FOR_THE_WINDOW)
                    .clamp(1, MOST_AT_ONCE),
            ),
            released: Condvar::new(),
        }
    }
}

/// A turn to draw, given back when it is dropped.
pub struct Turn<'a>(&'a DrawingTurns);

impl DrawingTurns {
    /// Waits for a turn to draw.
    pub fn wait(&self) -> Turn<'_> {
        let mut free = self
            .free
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *free == 0 {
            free = self
                .released
                .wait(free)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *free -= 1;
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut free = self
            .0
            .free
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *free += 1;
        self.0.released.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use super::{DrawError, MAX_PIXELS, MAX_WIDTH, Original, PageRequest, draw, request_of};
    use crate::documents::DocumentId;
    use crate::drafting::test_files::{invoice_page, pdf_of, text_line_at};

    fn original(pages: &[&str]) -> Original {
        let bytes = Arc::new(pdf_of(pages));
        Original::of(PathBuf::from("invoice.pdf"), bytes).unwrap_or_else(|| unreachable!("a PDF"))
    }

    /// Width and height of a PNG, from its header.
    fn size_of(png: &[u8]) -> (u32, u32) {
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let reader = decoder
            .read_info()
            .unwrap_or_else(|_| unreachable!("a PNG"));
        let info = reader.info();
        (info.width, info.height)
    }

    #[test]
    fn a_request_is_read_from_its_path() {
        let request = |draft, page, width| {
            Some(PageRequest {
                document: DocumentId::from_number(draft),
                page,
                width,
            })
        };
        let table = [
            ("/7/0/2560", request(7, 0, 2560)),
            ("/7%2F0%2F2560", request(7, 0, 2560)),
            ("/7/0/99999", request(7, 0, 99999)),
            ("/7/0/0", None),
            ("/7/0", None),
            ("/7/0/1/2", None),
            ("", None),
            ("/x/0/100", None),
            ("/7/-1/100", None),
            ("/7/0/1.5", None),
            ("/7/0/+100", None),
            ("/7/0/ 100", None),
        ];
        for (path, expected) in table {
            assert_eq!(request_of(path), expected, "{path:?}");
        }
    }

    #[test]
    fn a_page_is_drawn_as_wide_as_asked_with_its_proportions() {
        let drawn = draw(&original(&[&invoice_page("RE-1")]), 0, 600).unwrap_or_default();

        let (width, height) = size_of(&drawn);
        assert_eq!(width, 600);
        // The pages of the tests are A4: 842 points high, 595 wide.
        assert!((i64::from(height) - 849).abs() <= 1, "{height}");
    }

    #[test]
    fn a_page_is_drawn_at_most_as_wide_and_as_large_as_allowed() {
        let drawn = draw(&original(&[&invoice_page("RE-1")]), 0, MAX_WIDTH * 2).unwrap_or_default();

        let (width, height) = size_of(&drawn);
        assert!(width <= MAX_WIDTH);
        assert!(u64::from(width) * u64::from(height) <= MAX_PIXELS);
    }

    #[test]
    fn a_page_beyond_the_last_is_refused() {
        assert_eq!(
            draw(&original(&[&invoice_page("RE-1")]), 1, 600),
            Err(DrawError::NoSuchPage)
        );
    }

    /// The reader and the drawing agree on where a text stands: where the
    /// test page writes a line, the drawn page is dark.
    #[test]
    fn a_text_is_drawn_where_the_reader_finds_it() {
        let (left, baseline) = (72.0, 700.0);
        let page = text_line_at(left, baseline, "MMMMMMMMMMMM");
        let drawn = draw(&original(&[&page]), 0, 595).unwrap_or_default();
        let decoder = png::Decoder::new(std::io::Cursor::new(&drawn[..]));
        let mut reader = decoder
            .read_info()
            .unwrap_or_else(|_| unreachable!("a PNG"));
        let mut pixels = vec![0; reader.output_buffer_size().unwrap_or_default()];
        let info = reader
            .next_frame(&mut pixels)
            .unwrap_or_else(|_| unreachable!("a frame"));
        let row = |y: u32| -> u32 {
            (0..info.width)
                .filter(|x| {
                    let at = ((y * info.width + x) * 3) as usize;
                    pixels[at] < 128
                })
                .count()
                .try_into()
                .unwrap_or(0)
        };
        // A point is a pixel at this width; the line lies just above its
        // baseline, counted from the top: 842 - 700 = 142.
        let above_baseline: u32 = (135..142).map(row).sum();
        let far_below: u32 = (300..310).map(row).sum();
        assert!(above_baseline > 0, "nothing drawn where the text stands");
        assert_eq!(far_below, 0);
    }
}
