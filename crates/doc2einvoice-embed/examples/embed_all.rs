// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embeds an e-invoice in every PDF below some folders, to measure which of
//! them can become a PDF/A-3, and writes the files made into another folder,
//! for a validator of PDF/A to judge.
//!
//! ```text
//! cargo run --release --example embed_all -- <xml> <folder to write to> <folder>...
//! verapdf --flavour 3b --format text <folder to write to>
//! ```
//!
//! The report goes to standard output as a table in Markdown. No PDF read is
//! changed; each file written is called by its number in the table.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use chrono::NaiveDateTime;
use doc2einvoice_embed::{EInvoice, EmbedError, Level, embed};

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(xml), Some(target)) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: embed_all <xml> <folder to write to> <folder>...");
        return ExitCode::FAILURE;
    };
    let folders: Vec<OsString> = arguments.collect();
    match measured(Path::new(&xml), Path::new(&target), &folders) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn measured(xml: &Path, target: &Path, folders: &[OsString]) -> io::Result<()> {
    let xml = std::fs::read(xml)?;
    let invoice = EInvoice {
        xml: &xml,
        level: Level::En16931,
    };
    let mut paths = Vec::new();
    for folder in folders {
        pdfs(Path::new(folder), &mut paths)?;
    }
    println!("| Number | File | Result | Milliseconds |\n|---|---|---|---|");
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut longest = Duration::ZERO;
    for (number, path) in paths.iter().enumerate() {
        let pdf = std::fs::read(path)?;
        let begun = Instant::now();
        let result = embed(&pdf, invoice, NaiveDateTime::default());
        let took = begun.elapsed();
        longest = longest.max(took);
        let said = match result {
            Ok(hybrid) => {
                std::fs::write(target.join(format!("{number}.pdf")), &hybrid.bytes)?;
                format!("made, changed {:?}", hybrid.changes)
            }
            Err(EmbedError::Unfit(obstacles)) => format!("unfit {obstacles:?}"),
            Err(error) => format!("{error}"),
        };
        let kind = said.split([',', ' ']).next().unwrap_or_default().to_owned();
        *counts.entry(kind).or_default() += 1;
        println!(
            "| {number} | {} | {said} | {} |",
            path.display(),
            took.as_millis()
        );
    }
    println!("\n{counts:?}, longest {} ms", longest.as_millis());
    Ok(())
}

/// Every PDF below `folder`, in a stable order; links are not followed.
fn pdfs(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<_>>()?;
    paths.sort();
    for path in paths {
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            pdfs(&path, found)?;
        } else if path
            .extension()
            .is_some_and(|end| end.eq_ignore_ascii_case("pdf"))
        {
            found.push(path);
        }
    }
    Ok(())
}
