// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a description of colours, an ICC profile, is what it is said to be.
//! Only its head is read: it says what colours it describes, and for what.

use lopdf::{Document, Object};

use crate::text::{at, resolved};
use crate::unpack::{self, MEBIBYTE};

/// The head of a profile, and where in it stand its size, its version, what it is
/// for, its colours and the mark every profile has.
const HEAD_BYTES: usize = 128;
const VERSION: usize = 8;
const PURPOSE: usize = 12;
const COLOURS: usize = 16;
const MARK: usize = 36;
const PROFILE_MARK: &[u8; 4] = b"acsp";

/// The latest version PDF/A-3 takes.
const LATEST: u8 = 4;
/// For a printer, a screen, a scanner, or to change one kind of colours into
/// another.
const PURPOSES: [&[u8; 4]; 4] = [b"prtr", b"mntr", b"scnr", b"spac"];
/// The kinds of colours, and how many each has.
const KINDS: [(&[u8; 4], i64); 4] = [(b"GRAY", 1), (b"RGB ", 3), (b"Lab ", 3), (b"CMYK", 4)];

/// The most that is unpacked of all profiles together: each page may bring one
/// of its own.
pub const TOGETHER: usize = 512 * MEBIBYTE;

/// Whether the stream of a profile holds one, of as many colours as it says,
/// within what is `left` to unpack.
pub fn fits(document: &Document, profile: &Object, left: &mut usize) -> bool {
    let Some(Object::Stream(stream)) = resolved(document, profile).1 else {
        return false;
    };
    let content = unpack::whole(document, stream, left);
    let colours = at(document, &stream.dict, b"N").and_then(|colours| colours.as_i64().ok());
    content.is_some_and(|content| colours.is_some_and(|colours| describes(&content, colours)))
}

/// Whether the data is a profile of so many colours.
///
/// | Data                                         | Is one |
/// |----------------------------------------------|--------|
/// | the profile of a screen, three colours       | yes    |
/// | the same, said to have four                  | no     |
/// | the same with more after its end             | yes    |
/// | the same without its end                     | no     |
/// | the same, said to be shorter than its head   | no     |
/// | the same of version 5                        | no     |
/// | anything else, or nothing                    | no     |
fn describes(data: &[u8], colours: i64) -> bool {
    let part = |from: usize| -> Option<&[u8; 4]> { data.get(from..from + 4)?.try_into().ok() };
    let size = part(0).map(|size| u32::from_be_bytes(*size));
    size.and_then(|size| usize::try_from(size).ok())
        .is_some_and(|size| (HEAD_BYTES..=data.len()).contains(&size))
        && part(MARK) == Some(PROFILE_MARK)
        && data[VERSION] <= LATEST
        && part(PURPOSE).is_some_and(|purpose| PURPOSES.contains(&purpose))
        && KINDS
            .iter()
            .any(|(kind, count)| part(COLOURS) == Some(*kind) && *count == colours)
}

#[cfg(test)]
mod tests {
    use super::{VERSION, describes};
    use crate::SRGB_PROFILE;

    #[test]
    fn a_profile_is_told_by_its_head() {
        let screen = SRGB_PROFILE.to_vec();
        assert!(describes(&screen, 3));
        assert!(!describes(&screen, 4));
        assert!(!describes(&screen[..screen.len() - 1], 3));
        let mut longer = screen.clone();
        longer.extend([0; 2]);
        assert!(describes(&longer, 3));
        let mut empty = screen.clone();
        empty[..4].fill(0);
        assert!(!describes(&empty, 3));
        let mut later = screen.clone();
        later[VERSION] = 5;
        assert!(!describes(&later, 3));
        assert!(!describes(b"no profile", 3));
        assert!(!describes(b"", 3));
    }
}
