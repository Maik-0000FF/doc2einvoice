// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings of the user, kept in the configuration folder of the
//! application. The interface tries a setting out in memory; only what the
//! user keeps (Apply, OK) is written here, whole or not at all.
//!
//! A file is read leniently: a setting missing or not readable takes its
//! default, the others stay; keys this program does not know are passed over,
//! so that a file of a later version still opens.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::file;

/// The name of the file the settings are kept in, in the configuration folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// The largest file of settings that is read; a few hundred bytes are written.
const SETTINGS_FILE_LIMIT_BYTES: u64 = 64 * 1024;

/// The language of the interface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Language {
    /// The language of the system, if the interface has it, else English.
    #[default]
    System,
    /// German.
    German,
    /// English.
    English,
}

/// How numbers and dates are shown and read in the interface. It never
/// changes how the core reads the values of a PDF.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Notation {
    /// As the language of the system writes them.
    #[default]
    #[serde(rename = "automatic")]
    Automatic,
    /// As in Germany: 1.234,50 and 31.12.2026.
    #[serde(rename = "de-DE")]
    GermanGermany,
    /// As in Switzerland: 1'234.50 and 31.12.2026.
    #[serde(rename = "de-CH")]
    GermanSwitzerland,
    /// As in Britain: 1,234.50 and 31/12/2026.
    #[serde(rename = "en-GB")]
    EnglishBritain,
    /// As in the United States: 1,234.50 and 12/31/2026.
    #[serde(rename = "en-US")]
    EnglishUnitedStates,
}

/// Light or dark, or as the system is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Appearance {
    /// As the system is.
    #[default]
    System,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

/// The settings of the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    /// The language of the interface.
    pub language: Language,
    /// How numbers and dates are shown and read.
    pub notation: Notation,
    /// Light, dark or as the system is.
    pub appearance: Appearance,
}

impl Settings {
    /// The settings a file holds, read leniently.
    ///
    /// | The file holds                                | Settings                     |
    /// |-----------------------------------------------|------------------------------|
    /// | every setting, each readable                  | as written                   |
    /// | some settings                                 | those, the others by default |
    /// | a setting of an unknown value                 | that one by default          |
    /// | a key this program does not know              | passed over                  |
    /// | no object (a list, a number, broken JSON)     | all by default               |
    #[must_use]
    pub fn from_json(bytes: &[u8]) -> Self {
        if let Ok(settings) = serde_json::from_slice::<Self>(bytes) {
            return settings;
        }
        let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(bytes) else {
            return Self::default();
        };
        Self {
            language: setting(&map, "language"),
            notation: setting(&map, "notation"),
            appearance: setting(&map, "appearance"),
        }
    }
}

/// One setting of a file, or its default where it is missing or not readable.
fn setting<T: DeserializeOwned + Default>(map: &Map<String, Value>, key: &str) -> T {
    map.get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

/// The settings kept, held while the program runs.
#[derive(Debug)]
pub struct SettingsStore {
    /// Where they are kept; nothing is kept if the folder is unknown.
    file: Option<PathBuf>,
    kept: Mutex<Settings>,
}

impl SettingsStore {
    /// The settings kept in `file`, or the defaults if there are none or
    /// none that can be read.
    #[must_use]
    pub fn load(file: Option<PathBuf>) -> Self {
        let kept = file
            .as_deref()
            .and_then(|path| file::read(path, SETTINGS_FILE_LIMIT_BYTES).ok())
            .map(|read| Settings::from_json(&read.bytes))
            .unwrap_or_default();
        Self {
            file,
            kept: Mutex::new(kept),
        }
    }

    /// The settings kept.
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.kept.lock().map(|kept| *kept).unwrap_or_default()
    }

    /// Keeps the settings: held at once, and written whole.
    ///
    /// # Errors
    ///
    /// The error of writing them. They are held all the same.
    pub fn keep(&self, settings: Settings) -> io::Result<()> {
        if let Ok(mut kept) = self.kept.lock() {
            *kept = settings;
        }
        match &self.file {
            Some(path) => write(path, settings),
            None => Ok(()),
        }
    }
}

fn write(path: &Path, settings: Settings) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(&settings).map_err(io::Error::other)?;
    file::write_whole(path, &json)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn settings_written_are_read_as_they_were() {
        let settings = Settings {
            language: Language::German,
            notation: Notation::GermanSwitzerland,
            appearance: Appearance::Dark,
        };
        let json = serde_json::to_vec(&settings).unwrap_or_default();
        assert_eq!(Settings::from_json(&json), settings);
    }

    #[test]
    fn the_names_in_the_file_are_those_of_the_interface() {
        let json = serde_json::to_string(&Settings::default()).unwrap_or_default();
        assert_eq!(
            json,
            r#"{"language":"system","notation":"automatic","appearance":"system"}"#
        );
    }

    #[test]
    fn a_file_is_read_leniently() {
        let read = |json: &str| Settings::from_json(json.as_bytes());
        assert_eq!(
            read(r#"{"appearance":"dark"}"#),
            Settings {
                appearance: Appearance::Dark,
                ..Settings::default()
            }
        );
        assert_eq!(
            read(r#"{"appearance":"dark","notation":"xx-YY","later":true}"#),
            Settings {
                appearance: Appearance::Dark,
                ..Settings::default()
            }
        );
        for broken in ["", "not json", "[1]", "7", r#"{"language":5}"#] {
            assert_eq!(read(broken), Settings::default(), "{broken}");
        }
    }

    #[test]
    fn settings_kept_are_written_whole_and_read_again() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("config").join(SETTINGS_FILE);
        let store = SettingsStore::load(Some(path.clone()));
        assert_eq!(store.settings(), Settings::default());

        let settings = Settings {
            appearance: Appearance::Light,
            ..Settings::default()
        };
        store.keep(settings)?;
        assert_eq!(SettingsStore::load(Some(path.clone())).settings(), settings);
        assert!(!path.with_extension(file::PENDING_EXTENSION).exists());
        fs::write(&path, b"broken")?;
        assert_eq!(
            SettingsStore::load(Some(path)).settings(),
            Settings::default()
        );
        Ok(())
    }
}
