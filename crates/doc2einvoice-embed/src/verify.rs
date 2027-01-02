// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Holding the new file against the old one, read again from its bytes: the
//! pages have to look and read the same, and the e-invoice has to be in it once,
//! as it was given.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use doc2einvoice_pdf::{AttachmentLimits, Limits, Page, xml_attachments};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::page::Page as DrawnPage;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

use crate::{EInvoice, attach, load};

/// How large the pages are drawn to be compared: twice their size, which shows
/// every stroke of a print. A page that would have more pixels is drawn smaller.
const SCALE: f32 = 2.0;
const MOST_PIXELS: f32 = 16_000_000.0;
/// How many pages are compared at once: each takes its memory twice.
const AT_ONCE: usize = 4;

/// In what the new file differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mismatch {
    /// It cannot be read.
    Unreadable,
    /// It has another number of pages.
    Pages,
    /// A page, counted from zero, holds other text, or text elsewhere.
    Text(usize),
    /// A page, counted from zero, looks otherwise.
    Look(usize),
    /// The e-invoice is not in it, not as it was given, or not alone.
    EInvoice,
}

/// Says in what `after` differs from `before`, whose pages were read already.
pub fn verify(
    before: &[u8],
    pages: &[Page],
    after: &[u8],
    invoice: EInvoice<'_>,
) -> Result<(), Mismatch> {
    let read = doc2einvoice_pdf::read_within(
        after,
        Limits {
            // It holds the e-invoice beside what it had.
            bytes: after.len(),
            ..Limits::DEFAULT
        },
    )
    .map_err(|_| Mismatch::Unreadable)?;
    if read.len() != pages.len() {
        return Err(Mismatch::Pages);
    }
    if let Some(page) = (0..pages.len()).find(|page| read[*page] != pages[*page]) {
        return Err(Mismatch::Text(page));
    }
    has_the_invoice(after, invoice)?;
    look_the_same(before, after)
}

fn has_the_invoice(after: &[u8], invoice: EInvoice<'_>) -> Result<(), Mismatch> {
    let limits = AttachmentLimits {
        pdf_bytes: after.len(),
        ..AttachmentLimits::DEFAULT
    };
    let attached = xml_attachments(after, limits).map_err(|_| Mismatch::EInvoice)?;
    let mut named = attached
        .iter()
        .filter(|file| file.name == invoice.level.file_name());
    let first = named.next();
    let same = first.is_some_and(|file| file.content.as_deref() == Ok(invoice.xml));
    // Nor does it hold another anywhere else, such as at a page.
    let count = load::load(after)
        .map(|mut document| attach::count_invoices(&mut document))
        .map_err(|_| Mismatch::Unreadable)?;
    (same && named.next().is_none() && count == 1)
        .then_some(())
        .ok_or(Mismatch::EInvoice)
}

fn look_the_same(before: &[u8], after: &[u8]) -> Result<(), Mismatch> {
    let open = |data: &[u8]| Pdf::new(Arc::new(data.to_vec())).map_err(|_| Mismatch::Unreadable);
    let (before, after) = (open(before)?, open(after)?);
    let (before, after) = (before.pages(), after.pages());
    if before.len() != after.len() {
        return Err(Mismatch::Pages);
    }
    let next = AtomicUsize::new(0);
    let differs = AtomicBool::new(false);
    let first = AtomicUsize::new(usize::MAX);
    thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(before.len()) {
            scope.spawn(|| {
                // No page is begun once one differs.
                while !differs.load(Ordering::Relaxed) {
                    let page = next.fetch_add(1, Ordering::Relaxed);
                    let (Some(one), Some(other)) = (before.get(page), after.get(page)) else {
                        break;
                    };
                    if drawn(one) != drawn(other) {
                        differs.store(true, Ordering::Relaxed);
                        first.fetch_min(page, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    match first.into_inner() {
        usize::MAX => Ok(()),
        page => Err(Mismatch::Look(page)),
    }
}

/// A page as it looks: its size and its pixels.
fn drawn<'a>(page: &'a DrawnPage<'a>) -> (u16, u16, Vec<u8>) {
    let (width, height) = page.render_dimensions();
    let fitting = (MOST_PIXELS / (width * height * SCALE * SCALE).max(1.0))
        .sqrt()
        .min(1.0);
    let scale = SCALE * fitting;
    let pixmap = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    (
        pixmap.width(),
        pixmap.height(),
        pixmap.data_as_u8_slice().to_vec(),
    )
}

#[cfg(test)]
mod tests {
    use doc2einvoice_pdf::read;

    use super::{Mismatch, verify};
    use crate::{EInvoice, Level};

    use crate::support::{embedding, pdf_embedding_beside, pdf_of, stream, text_at};

    const INVOICE: EInvoice<'_> = EInvoice {
        xml: b"<a/>",
        level: Level::En16931,
    };

    /// How a file made of `after` is judged against one that shows `before`.
    fn judged(before: &str, after: &str, files: &[(&str, &str)]) -> Result<(), Mismatch> {
        let old = pdf_of(&[before]);
        let files: Vec<_> = files
            .iter()
            .map(|(name, content)| embedding(name, stream(content).as_bytes()))
            .collect();
        let new = pdf_embedding_beside(after, &files);
        let pages = read(&old).unwrap_or_else(|error| unreachable!("{error}"));
        verify(&old, &pages, &new, INVOICE)
    }

    #[test]
    fn a_file_that_differs_is_not_given_back() {
        let text = text_at(72.0, 700.0, "100,00");
        let moved = text_at(72.0, 690.0, "100,00");
        let box_drawn = format!("{text}0 0 9 9 re f");
        let invoice = [("factur-x.xml", "<a/>")];
        assert_eq!(judged(&text, &text, &invoice), Ok(()));
        assert_eq!(
            judged(&text, &text.replace('1', "7"), &invoice),
            Err(Mismatch::Text(0))
        );
        assert_eq!(judged(&text, &moved, &invoice), Err(Mismatch::Text(0)));
        assert_eq!(judged(&text, &box_drawn, &invoice), Err(Mismatch::Look(0)));
        for files in [
            &[][..],
            &[("factur-x.xml", "<b/>")],
            &[("other.xml", "<a/>")],
            &[("factur-x.xml", "<a/>"), ("factur-x.xml", "<a/>")],
        ] {
            assert_eq!(
                judged(&text, &text, files),
                Err(Mismatch::EInvoice),
                "{files:?}"
            );
        }
        let two = pdf_of(&[&text, &text]);
        let pages = read(&two).unwrap_or_else(|error| unreachable!("{error}"));
        let one = pdf_embedding_beside(&text, &[]);
        assert_eq!(verify(&two, &pages, &one, INVOICE), Err(Mismatch::Pages));
        assert_eq!(
            verify(&two, &pages, b"no PDF", INVOICE),
            Err(Mismatch::Unreadable)
        );
    }
}
