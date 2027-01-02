// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages of the PDF an invoice is embedded in, shown beside its XML to
//! compare the two. The check itself is of the XML alone.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use doc2einvoice_pdf::PageLayout;
use serde::Serialize;
use ts_rs::TS;

use crate::drafting::document::pages_of;
use crate::drafting::pages::Original;
use crate::drafting::text::PageText;

/// The size of a page as it is shown, in points: turned if the page is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckPage {
    /// Its width.
    pub width: f64,
    /// Its height.
    pub height: f64,
}

/// The pages of a PDF as the interface shows them.
#[derive(Debug)]
pub struct PdfPages {
    /// The size of each page.
    pub sizes: Vec<CheckPage>,
    /// The text of each page, to lay over the drawn page.
    pub text: Vec<PageText>,
    /// The PDF its pages are drawn from.
    pub original: Original,
}

impl PdfPages {
    /// The pages of the PDF read from `path`.
    ///
    /// | The PDF                                   | Its pages                  |
    /// |-------------------------------------------|----------------------------|
    /// | shows text                                | with their text            |
    /// | shows none, as a scan                     | without text               |
    /// | is beyond a limit of the reader, damaged, | none: they are not shown   |
    /// | or one a reader fails on                  |                            |
    #[must_use]
    pub fn of(path: PathBuf, pdf: &Arc<Vec<u8>>) -> Option<Self> {
        let pages = pages_of(pdf).ok()?;
        let text = catch_unwind(AssertUnwindSafe(|| {
            pages
                .iter()
                .map(|page| PageText::of(&PageLayout::of(page)))
                .collect()
        }))
        .ok()?;
        Some(Self {
            sizes: pages
                .iter()
                .map(|page| CheckPage {
                    width: page.width,
                    height: page.height,
                })
                .collect(),
            text,
            original: Original::of(path, Arc::clone(pdf))?,
        })
    }
}
