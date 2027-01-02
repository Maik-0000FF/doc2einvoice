// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What keeps a PDF from becoming a PDF/A-3 without a change of its pages.

use std::collections::BTreeSet;

use lopdf::{Dictionary, Document, Object};

use crate::content;
use crate::text::{at, dictionary_at, dictionary_of, entries};

/// Why a PDF cannot become a PDF/A-3 as it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Obstacle {
    /// It is encrypted, if only to keep it from being edited. Writing it anew
    /// would take that protection off.
    Encrypted,
    /// It is signed: the signature would not hold for the new file.
    Signed,
    /// It has a form to be filled.
    Form,
    /// It runs a script, or does something else by itself or when it is pressed
    /// that a file to be kept may not do.
    Active,
    /// It shows text in a font it does not carry, by its name.
    Font(String),
    /// It uses colours of a device no profile describes, such as the inks of a
    /// press.
    Colour,
    /// It has a note that is not said to be printed, or that plays something, or
    /// such a link with a frame of its own.
    Annotation,
    /// It embeds a file of a kind that may not stand beside an e-invoice, by its
    /// name.
    Attachment(String),
    /// Something else PDF/A does not allow.
    Feature(Feature),
    /// A part that decides this cannot be read.
    Unreadable,
}

/// What PDF/A does not allow beside the more common obstacles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Feature {
    /// Data packed by LZW, or by a means of its own.
    Packing,
    /// Content that stands in another file.
    External,
    /// Instructions in `PostScript`.
    PostScript,
    /// A picture to be smoothed as it is shown, or with another in its place.
    Picture,
    /// Colours changed for a device.
    Transfer,
    /// A font that does not say which of its shapes stands for which character.
    FontMap,
    /// It is written in version 2 of PDF.
    Version,
}

/// Actions a PDF/A may not have.
const ACTIONS: [&[u8]; 11] = [
    b"JavaScript",
    b"Launch",
    b"Sound",
    b"Movie",
    b"ResetForm",
    b"ImportData",
    b"Hide",
    b"SetOCGState",
    b"Rendition",
    b"Trans",
    b"GoTo3DView",
];
/// The keys an action stands under.
const ACTION_KEYS: [&[u8]; 3] = [b"A", b"OpenAction", b"Next"];

/// Notes that play something.
const PLAYING: [&[u8]; 5] = [b"3D", b"Sound", b"Screen", b"Movie", b"RichMedia"];
const LINK: &[u8] = b"Link";
/// Notes that need no appearance of their own.
const WITHOUT_APPEARANCE: [&[u8]; 2] = [b"Popup", LINK];
/// How a note is shown, by the bits of its flags: printed it has to be, and
/// none of the others.
const PRINTED: i64 = 1 << 2;
const NOT_SEEN: i64 = 1 | 1 << 1 | 1 << 5 | 1 << 8;

const PACKINGS: [&[u8]; 2] = [b"LZWDecode", b"Crypt"];
/// How packings are called within a page.
const LZW_SHORT: &[u8] = b"LZW";

/// The bit that says that a file is signed.
const SIGNED: i64 = 1;

/// Everything that stands in the way, each reason once.
///
/// | The file                                           | Obstacle    |
/// |----------------------------------------------------|-------------|
/// | encrypted, also where it opens without a password  | encrypted   |
/// | with a signature                                   | signed      |
/// | with fields of a form that are no signature        | form        |
/// | with a script, or an action of `ACTIONS`           | active      |
/// | with a link that leads to a page or an address     | none        |
/// | that shows text in a font it does not carry        | that font   |
/// | that names such a font without showing text in it, | none        |
/// | or only text that is not seen, as below a scan     |             |
/// | with colours of a press and no profile of it       | colour      |
/// | with the same and its profile as output intent     | none        |
/// | with a note that is not printed, or plays          | annotation  |
/// | with a link that is not said to be printed, and    | none: that  |
/// | draws nothing                                      | is said     |
/// | with the same that draws a frame                   | annotation  |
pub fn obstacles(document: &Document) -> BTreeSet<Obstacle> {
    let mut found = BTreeSet::new();
    if document.was_encrypted() || document.trailer.has(b"Encrypt") {
        found.insert(Obstacle::Encrypted);
    }
    if !document.version.starts_with("1.") {
        found.insert(Obstacle::Feature(Feature::Version));
    }
    let Ok(catalog) = document.catalog() else {
        found.insert(Obstacle::Unreadable);
        return found;
    };
    of_catalog(document, catalog, &mut found);
    for object in document.objects.values() {
        each_dictionary(object, &mut |dictionary| {
            of_dictionary(document, dictionary, &mut found);
        });
        if let Object::Stream(stream) = object {
            of_stream(document, &stream.dict, &mut found);
        }
    }
    for page in document.get_pages().values() {
        match document.get_dictionary(*page) {
            Ok(page) => of_notes(document, page, &mut found),
            Err(_) => {
                found.insert(Obstacle::Unreadable);
            }
        }
    }
    found.extend(content::obstacles(document, intent_colours(document)));
    found
}

fn of_catalog(document: &Document, catalog: &Dictionary, found: &mut BTreeSet<Obstacle>) {
    if catalog.has(b"Perms") {
        found.insert(Obstacle::Signed);
    }
    if let Some(form) = dictionary_at(document, catalog, b"AcroForm") {
        let signed = at(document, form, b"SigFlags")
            .and_then(|flags| flags.as_i64().ok())
            .is_some_and(|flags| flags & SIGNED != 0);
        let fields = form
            .get(b"Fields")
            .map(|fields| entries(document, fields))
            .unwrap_or_default();
        if signed {
            found.insert(Obstacle::Signed);
        } else if !fields.is_empty() || form.has(b"XFA") {
            found.insert(Obstacle::Form);
        }
    }
    let scripts =
        dictionary_at(document, catalog, b"Names").is_some_and(|names| names.has(b"JavaScript"));
    if scripts {
        found.insert(Obstacle::Active);
    }
}

fn of_dictionary(document: &Document, dictionary: &Dictionary, found: &mut BTreeSet<Obstacle>) {
    if dictionary.has(b"ByteRange") && dictionary.has(b"Contents") {
        found.insert(Obstacle::Signed);
    }
    let acts = ACTION_KEYS.iter().any(|key| {
        dictionary.get(key).is_ok_and(|action| {
            entries(document, action).into_iter().any(|action| {
                document
                    .dereference(action)
                    .ok()
                    .and_then(|(_, action)| action.as_dict().ok())
                    .and_then(|action| at(document, action, b"S"))
                    .and_then(|kind| kind.as_name().ok())
                    .is_some_and(|kind| ACTIONS.contains(&kind))
            })
        })
    });
    if acts || dictionary.has(b"AA") {
        found.insert(Obstacle::Active);
    }
    let default_transfer = at(document, dictionary, b"TR2")
        .is_none_or(|transfer| transfer.as_name().is_ok_and(|name| name == b"Default"));
    if dictionary.has_type(b"ExtGState") && (dictionary.has(b"TR") || !default_transfer) {
        found.insert(Obstacle::Feature(Feature::Transfer));
    }
}

fn of_stream(document: &Document, stream: &Dictionary, found: &mut BTreeSet<Obstacle>) {
    let name = |key: &[u8]| at(document, stream, key).and_then(|value| value.as_name().ok());
    if stream.has(b"F") || stream.has(b"FFilter") {
        found.insert(Obstacle::Feature(Feature::External));
    }
    if stream
        .get(b"Filter")
        .is_ok_and(|filters| is_packed_otherwise(document, filters))
    {
        found.insert(Obstacle::Feature(Feature::Packing));
    }
    let kind = name(b"Subtype");
    if kind == Some(b"PS") || name(b"Subtype2") == Some(b"PS") || stream.has(b"PS") {
        found.insert(Obstacle::Feature(Feature::PostScript));
    }
    if kind == Some(b"Form") && stream.has(b"Ref") {
        found.insert(Obstacle::Feature(Feature::External));
    }
    if kind == Some(b"Image") {
        let smoothed = at(document, stream, b"Interpolate")
            .is_some_and(|smoothed| matches!(smoothed, Object::Boolean(true)));
        if smoothed || stream.has(b"Alternates") || stream.has(b"OPI") {
            found.insert(Obstacle::Feature(Feature::Picture));
        }
    }
}

/// Whether one of the filters is not allowed.
pub fn is_packed_otherwise(document: &Document, filters: &Object) -> bool {
    entries(document, filters).into_iter().any(|filter| {
        document
            .dereference(filter)
            .ok()
            .and_then(|(_, filter)| filter.as_name().ok())
            .is_some_and(|filter| PACKINGS.contains(&filter) || filter == LZW_SHORT)
    })
}

fn of_notes(document: &Document, page: &Dictionary, found: &mut BTreeSet<Obstacle>) {
    let Ok(notes) = page.get(b"Annots") else {
        return;
    };
    for note in entries(document, notes) {
        let note = document
            .dereference(note)
            .ok()
            .and_then(|(_, note)| dictionary_of(note));
        let Some(note) = note else {
            found.insert(Obstacle::Unreadable);
            continue;
        };
        let kind = at(document, note, b"Subtype")
            .and_then(|kind| kind.as_name().ok())
            .unwrap_or_default();
        let flags = at(document, note, b"F").and_then(|flags| flags.as_i64().ok());
        let shown = flags.is_some_and(|flags| flags & PRINTED != 0 && flags & NOT_SEEN == 0)
            || (kind == LINK
                && flags.unwrap_or(0) & NOT_SEEN == 0
                && draws_nothing(document, note));
        let drawn = WITHOUT_APPEARANCE.contains(&kind) || note.has(b"AP");
        if PLAYING.contains(&kind) || !drawn || (kind != b"Popup" && !shown) {
            found.insert(Obstacle::Annotation);
        }
    }
}

/// Whether a link draws nothing: without an appearance, and with a frame of no
/// width. One that says nothing of its frame has one.
fn draws_nothing(document: &Document, link: &Dictionary) -> bool {
    let is_zero = |width: &Object| width.as_float().is_ok_and(|width| width == 0.0);
    let style = dictionary_at(document, link, b"BS").and_then(|style| at(document, style, b"W"));
    let frame = at(document, link, b"Border").and_then(|frame| frame.as_array().ok());
    !link.has(b"AP")
        && match (style, frame) {
            (Some(width), _) => is_zero(width),
            (None, Some(frame)) => frame.get(2).is_some_and(is_zero),
            (None, None) => false,
        }
}

/// Says of every link that it belongs to the print, and whether one did not say
/// so. Those this would show in print are an obstacle before.
pub fn complete_links(document: &mut Document) -> bool {
    let mut found = false;
    for object in document.objects.values_mut() {
        each_dictionary_mut(object, &mut |dictionary| {
            let is_link = dictionary.has(b"Rect")
                && dictionary
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|kind| kind == LINK);
            let flags = dictionary.get(b"F").and_then(Object::as_i64).unwrap_or(0);
            if is_link && flags & PRINTED == 0 {
                dictionary.set("F", flags | PRINTED);
                found = true;
            }
        });
    }
    found
}

fn each_dictionary_mut(object: &mut Object, seen: &mut impl FnMut(&mut Dictionary)) {
    match object {
        Object::Array(parts) => {
            for part in parts {
                each_dictionary_mut(part, seen);
            }
        }
        Object::Dictionary(dictionary) => {
            seen(dictionary);
            for (_, value) in dictionary.iter_mut() {
                each_dictionary_mut(value, seen);
            }
        }
        _ => {}
    }
}

/// Calls `seen` for a dictionary and every one within it, that of a stream
/// included; what is referred to stands for itself. How deep they stand in each
/// other the library bounds as it reads them.
fn each_dictionary(object: &Object, seen: &mut impl FnMut(&Dictionary)) {
    match object {
        Object::Array(parts) => parts.iter().for_each(|part| each_dictionary(part, seen)),
        Object::Dictionary(dictionary) => within(dictionary, seen),
        Object::Stream(stream) => within(&stream.dict, seen),
        _ => {}
    }
}

fn within(dictionary: &Dictionary, seen: &mut impl FnMut(&Dictionary)) {
    seen(dictionary);
    for (_, value) in dictionary {
        each_dictionary(value, seen);
    }
}

/// The output intents of a file: each a dictionary.
pub fn output_intents(document: &Document) -> Vec<&Dictionary> {
    document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"OutputIntents").ok())
        .map(|intents| entries(document, intents))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|intent| dictionary_of(document.dereference(intent).ok()?.1))
        .collect()
}

/// The profile the file means its device colours by, where it has one.
pub fn profile_of_file(document: &Document) -> Option<&Object> {
    output_intents(document)
        .into_iter()
        .find_map(|intent| intent.get(b"DestOutputProfile").ok())
}

/// How many colours that profile has; those of a screen without one, as the
/// file gets that of a screen then.
fn intent_colours(document: &Document) -> i64 {
    profile_of_file(document)
        .and_then(|profile| dictionary_of(document.dereference(profile).ok()?.1))
        .and_then(|profile| at(document, profile, b"N")?.as_i64().ok())
        .unwrap_or(crate::SRGB_COLOURS)
}

/// Leaves the list of the characters a font holds out of every font, and says
/// whether there was one.
pub fn leave_out_cid_sets(document: &mut Document) -> bool {
    let mut found = false;
    for object in document.objects.values_mut() {
        if let Object::Dictionary(dictionary) = object
            && dictionary.has_type(b"FontDescriptor")
        {
            found |= dictionary.remove(b"CIDSet").is_some();
        }
    }
    found
}
