// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Going through what stands within an object of a PDF. What an object refers to
//! stands for itself. How deep they stand in each other the library bounds as it
//! reads them.

use lopdf::{Dictionary, Object};

/// Calls `seen` for a dictionary and every one within it, that of a stream
/// included.
pub fn each_dictionary(object: &Object, seen: &mut impl FnMut(&Dictionary)) {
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

/// The same for a dictionary to be changed; that of a stream is left out.
pub fn each_dictionary_mut(object: &mut Object, seen: &mut impl FnMut(&mut Dictionary)) {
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

/// Calls `seen` for every array within an object, itself included, to be changed.
pub fn each_array_mut(object: &mut Object, seen: &mut impl FnMut(&mut Vec<Object>)) {
    match object {
        Object::Array(parts) => {
            seen(parts);
            for part in parts {
                each_array_mut(part, seen);
            }
        }
        Object::Dictionary(dictionary) => {
            for (_, value) in dictionary.iter_mut() {
                each_array_mut(value, seen);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in &mut stream.dict {
                each_array_mut(value, seen);
            }
        }
        _ => {}
    }
}
