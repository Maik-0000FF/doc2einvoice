// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What tells this computer from another in the lock beside a draft file,
//! where its name cannot: a computer may have none, change it, or share it
//! with another.
//!
//! The operating system keeps an identifier of the computer, made once at
//! its installation: `/etc/machine-id` on Linux, `MachineGuid` on Windows,
//! the hardware UUID on macOS. It is confidential and never written as it
//! is (machine-id(5)). The program writes what is derived from it with its
//! own key, as systemd's `sd_id128_get_machine_app_specific` does: an
//! HMAC-SHA256 keyed with the identifier over the identifier of the
//! program, cut to 128 bits. It is the same on each run on one computer,
//! differs from that of any other program, and tells nothing of the
//! identifier it came from.
//!
//! Computers copied from one image without a new identifier share it, and
//! are told apart by nothing here.

use std::sync::OnceLock;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// The identifier of this program, the message the identifier of the
/// computer is keyed over: made once, and never changed, or every lock
/// written before names another computer.
const APP_ID: [u8; 16] = [
    0xc9, 0xbb, 0x84, 0xab, 0x45, 0x22, 0x4d, 0xc7, 0x93, 0xeb, 0xf9, 0x08, 0x41, 0xde, 0x19, 0x86,
];

/// How many bytes of the HMAC are kept: 128 bits, as systemd keeps.
const DERIVED_BYTES: usize = 16;

/// How many bytes an identifier of the computer holds.
const ID_BYTES: usize = 16;

/// The identifier as 32 hexadecimal digits, and as a UUID with its four
/// hyphens.
const HEX_LEN: usize = 2 * ID_BYTES;
const UUID_LEN: usize = HEX_LEN + UUID_HYPHENS.len();

/// Where a UUID has its hyphens.
const UUID_HYPHENS: [usize; 4] = [8, 13, 18, 23];

/// The digits of the name of a computer, in lower case.
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// What this computer is called in the locks of this program, looked up
/// once; none where the system does not tell.
#[must_use]
pub fn id() -> Option<&'static str> {
    static OWN: OnceLock<Option<String>> = OnceLock::new();
    OWN.get_or_init(|| system::read().and_then(|machine| derive(&machine)))
        .as_deref()
}

/// The name the computer with the identifier `machine` has for this
/// program: 32 hexadecimal digits in lower case. HMAC takes a key of any
/// length, so it is always made.
fn derive(machine: &[u8; ID_BYTES]) -> Option<String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(machine).ok()?;
    mac.update(&APP_ID);
    let digest = mac.finalize().into_bytes();
    let mut name = String::with_capacity(2 * DERIVED_BYTES);
    for byte in digest.get(..DERIVED_BYTES)? {
        name.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        name.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
    }
    Some(name)
}

/// The identifier of a computer as the system writes it.
///
/// | The text                                          | Identifier |
/// | ------------------------------------------------- | ---------- |
/// | 32 hexadecimal digits, with a line break or not   | read       |
/// | the same in upper case                            | read       |
/// | a UUID, 32 digits in groups of 8-4-4-4-12         | read       |
/// | empty, or only white space                        | none       |
/// | `uninitialized`, as systemd writes it at first    | none       |
/// | boot                                              |            |
/// | only zeros, which machine-id(5) does not allow    | none       |
/// | another length, hyphens elsewhere, a sign, any    | none       |
/// | other character                                   |            |
fn parse(text: &str) -> Option<[u8; ID_BYTES]> {
    let text = text.trim();
    let digits: String = match text.len() {
        HEX_LEN => text.to_owned(),
        UUID_LEN
            if text
                .char_indices()
                .all(|(at, sign)| (sign == '-') == UUID_HYPHENS.contains(&at)) =>
        {
            text.replace('-', "")
        }
        _ => return None,
    };
    if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let mut id = [0; ID_BYTES];
    for (byte, pair) in id.iter_mut().zip(digits.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    id.iter().any(|byte| *byte != 0).then_some(id)
}

/// Reading the identifier on Linux and other systems that keep it as
/// machine-id(5) says.
#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use std::fs::File;
    use std::io::Read;

    use super::{ID_BYTES, UUID_LEN, parse};

    /// Where the identifier is kept, in the order machine-id(5) gives:
    /// the second is the older place of D-Bus.
    const SOURCES: [&str; 2] = ["/etc/machine-id", "/var/lib/dbus/machine-id"];

    /// The most that is read of a source: a UUID and its line break, and a
    /// little more, so that a larger file is told and refused.
    const MAX_BYTES: u64 = 2 * UUID_LEN as u64;

    /// The first source that holds an identifier.
    ///
    /// | A source                                       | Then          |
    /// | ---------------------------------------------- | ------------- |
    /// | holds an identifier ([`parse`])                | it is taken   |
    /// | is missing, may not be read, fails to be read  | the next      |
    /// | holds none, or more than an identifier         | the next      |
    /// | none is left                                   | none          |
    pub(super) fn read() -> Option<[u8; ID_BYTES]> {
        SOURCES.iter().find_map(|source| {
            let mut text = String::new();
            File::open(source)
                .ok()?
                .take(MAX_BYTES + 1)
                .read_to_string(&mut text)
                .ok()?;
            if text.len() as u64 > MAX_BYTES {
                return None;
            }
            parse(&text)
        })
    }
}

/// Reading the identifier on Windows, from the registry.
#[cfg(windows)]
mod system {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};

    use super::{ID_BYTES, parse};

    /// The key that holds the identifier.
    const KEY: &str = r"SOFTWARE\Microsoft\Cryptography";

    /// The value that holds it.
    const VALUE: &str = "MachineGuid";

    /// The identifier, from the 64-bit view of the registry also in a
    /// 32-bit program, as only that view holds it; none where the key or
    /// the value is missing, may not be read, or is not text.
    pub(super) fn read() -> Option<[u8; ID_BYTES]> {
        let text: String = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(KEY, KEY_READ | KEY_WOW64_64KEY)
            .ok()?
            .get_value(VALUE)
            .ok()?;
        parse(&text)
    }
}

/// Reading the identifier on macOS: the hardware UUID, as `gethostuuid(3)`
/// gives it.
#[cfg(target_os = "macos")]
mod system {
    use super::{ID_BYTES, parse};

    /// The identifier; none where the system refuses it.
    pub(super) fn read() -> Option<[u8; ID_BYTES]> {
        parse(&machine_uid::get().ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An identifier as `/etc/machine-id` holds it.
    const MACHINE_ID: &str = "4c1d0f2a9b8e47d6a3c5e7f9012b3d4e\n";

    /// The same identifier as a UUID in upper case, as Windows and macOS
    /// write it.
    const MACHINE_UUID: &str = "4C1D0F2A-9B8E-47D6-A3C5-E7F9012B3D4E";

    /// What it is as bytes.
    const MACHINE_BYTES: [u8; ID_BYTES] = [
        0x4c, 0x1d, 0x0f, 0x2a, 0x9b, 0x8e, 0x47, 0xd6, 0xa3, 0xc5, 0xe7, 0xf9, 0x01, 0x2b, 0x3d,
        0x4e,
    ];

    #[test]
    fn an_identifier_is_read_as_the_system_writes_it() {
        assert_eq!(parse(MACHINE_ID), Some(MACHINE_BYTES));
        assert_eq!(parse(MACHINE_ID.trim()), Some(MACHINE_BYTES));
        assert_eq!(parse(&MACHINE_ID.to_uppercase()), Some(MACHINE_BYTES));
        assert_eq!(parse(MACHINE_UUID), Some(MACHINE_BYTES));
        assert_eq!(parse(&format!("  {MACHINE_UUID}\r\n")), Some(MACHINE_BYTES));
    }

    #[test]
    fn what_is_no_identifier_is_none() {
        for text in [
            "",
            " \n",
            "uninitialized\n",
            "00000000000000000000000000000000",
            "00000000-0000-0000-0000-000000000000",
            "4c1d0f2a9b8e47d6a3c5e7f9012b3d4",
            "4c1d0f2a9b8e47d6a3c5e7f9012b3d4e0",
            "4c1d0f2a9b8e47d6a3c5e7f9012b3d4g",
            "+c1d0f2a9b8e47d6a3c5e7f9012b3d4e",
            "4c1d0f2a9b8e47d6a3c5\u{7}7f9012b3d4e",
            "4c1d0f2a-9b8e47d6-a3c5-e7f9012b3d4e",
            "4C1D0F2A-9B8E-47D6-A3C5-E7F9012B3D4-",
            "4c1d0f2a9b8e47d6\n3c5e7f9012b3d4e",
            "4c1d0f2a9b8e47d6a3c5e7f9012b3d\u{e9}",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }

    /// The name of the computer of [`MACHINE_BYTES`]: the first 16 bytes of
    /// HMAC-SHA256 keyed with it over [`APP_ID`], as another implementation
    /// of HMAC computes them.
    const MACHINE_NAME: &str = "cefe0c217c1aef869d1983e504965434";

    #[test]
    fn the_name_of_a_computer_is_derived_and_tells_nothing_of_its_identifier() {
        assert_eq!(derive(&MACHINE_BYTES).as_deref(), Some(MACHINE_NAME));
        assert!(!MACHINE_NAME.contains(MACHINE_ID.trim()));
        let mut other = MACHINE_BYTES;
        other[0] ^= 1;
        assert_ne!(
            derive(&other).as_deref(),
            Some(MACHINE_NAME),
            "another computer"
        );
    }

    #[test]
    fn this_computer_has_one_name_each_time() {
        assert_eq!(id(), id());
        if let Some(name) = id() {
            assert_eq!(name.len(), 2 * DERIVED_BYTES);
        }
    }
}
