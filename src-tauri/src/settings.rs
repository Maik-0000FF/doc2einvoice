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
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::checking::outcome::SyntaxKind;
use crate::file;

/// The name of the file the settings are kept in, in the configuration folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// The whole of a width, in the thousandths a share of it is kept in: the
/// share of the PDF beside the form, in its width or its height.
/// A share is at most this.
pub const SHARE_WHOLE: u16 = 1000;

/// The width the settings window starts at, in CSS pixels, and the least it
/// takes when it is made narrower: wide enough for the list of pages and a
/// label beside its control.
pub const SETTINGS_LEAST_WIDTH: u16 = 880;

/// The size of the interface that makes nothing larger or smaller, in percent.
pub const ZOOM_WHOLE: u16 = 100;

/// The sizes the interface can have, in percent, from the smallest to the
/// largest: steps of 10 up to 200, then of 20.
pub const ZOOM_STEPS: [u16; 18] = [
    50, 60, 70, 80, 90, ZOOM_WHOLE, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200, 220, 240,
];

/// The least seconds a notification stands that goes by itself.
pub const NOTIFICATION_LEAST_SECONDS: u16 = 3;

/// The most seconds such a notification stands.
pub const NOTIFICATION_MOST_SECONDS: u16 = 30;

/// The height the settings window starts at, in CSS pixels, and the least it
/// takes when it is made lower: high enough for most pages without scrolling.
pub const SETTINGS_LEAST_HEIGHT: u16 = 576;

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

/// A colour of the marks on the pages of a PDF: of the highlighter over the
/// values pointed at, or of the frame around those being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MarkColor {
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Pink.
    Pink,
    /// Orange.
    Orange,
}

/// Where the second pane stands beside the first: the PDF beside the form of
/// a draft, the document beside the result of a check. The first takes the
/// rest, on the other side.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PdfPlace {
    /// On the left.
    Left,
    /// On the right: the form is filled in from the left, beside the page.
    #[default]
    Right,
    /// Above.
    Top,
    /// Below.
    Bottom,
}

/// Which of the two panes of a draft is folded to a strip: one at most, so
/// that one of them always shows what it holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PaneFolded {
    /// Neither: both stand open.
    #[default]
    None,
    /// The form.
    Form,
    /// The PDF.
    Pdf,
}

/// Which of the two panes of a check is folded to a strip, one at most.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CheckFolded {
    /// Neither: both stand open.
    #[default]
    None,
    /// The result.
    Result,
    /// The document that was checked; settings name it by its XML, as they
    /// did before its PDF was shown there.
    #[serde(rename = "xml")]
    Document,
}

/// What the document beside the result of a check or beside a draft shows, where
/// the invoice is embedded in a PDF.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CheckView {
    /// The XML: what was checked, and what the findings lead to.
    #[default]
    Xml,
    /// The pages of the PDF.
    Pdf,
    /// Both, to compare them.
    Both,
}

/// What Enter does in a field of the form.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EnterKey {
    /// It takes the value and leaves the focus where it is.
    #[default]
    Take,
    /// It takes the value and moves on to the next field, as programs for
    /// entering data offer.
    MoveOn,
}

/// Whether the history of a draft is saved in its draft file. Whoever is given
/// the file can read earlier values in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HistoryInFile {
    /// Always, without asking.
    Always,
    /// Never: neither in the draft file nor in a backup.
    Never,
    /// It is asked each time a draft with a history is saved.
    #[default]
    Ask,
}

impl HistoryInFile {
    /// Whether a history goes into the draft file; none where that is to be
    /// asked first.
    ///
    /// | Set    | Answered | The draft has a history | Saved with it |
    /// |--------|----------|-------------------------|---------------|
    /// | any    | yes, no  | any                     | as answered   |
    /// | always | nothing  | any                     | yes           |
    /// | never  | nothing  | any                     | no            |
    /// | ask    | nothing  | no                      | yes: nothing  |
    /// |        |          |                         | goes in       |
    /// | ask    | nothing  | yes                     | to be asked   |
    #[must_use]
    pub fn saves(self, answered: Option<bool>, has_history: bool) -> Option<bool> {
        answered.or(match self {
            Self::Always => Some(true),
            Self::Never => Some(false),
            Self::Ask => (!has_history).then_some(true),
        })
    }

    /// Whether a history goes into a backup: that is never asked, and only
    /// left out where it is never to be saved.
    #[must_use]
    pub const fn in_backups(self) -> bool {
        !matches!(self, Self::Never)
    }
}

/// Where a notification stands in the window: one of nine places, three on
/// each of three lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NotificationPlace {
    /// At the top on the left.
    TopLeft,
    /// At the top in the middle.
    Top,
    /// At the top on the right.
    TopRight,
    /// Halfway down on the left.
    Left,
    /// In the middle of the window.
    Centre,
    /// Halfway down on the right.
    Right,
    /// At the bottom on the left.
    BottomLeft,
    /// At the bottom in the middle.
    Bottom,
    /// At the bottom on the right, out of the way of what is worked on.
    #[default]
    BottomRight,
}

/// The settings of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the settings, turned on and off apart"
)]
pub struct Settings {
    /// The language of the interface.
    pub language: Language,
    /// How numbers and dates are shown and read.
    pub notation: Notation,
    /// Light, dark or as the system is.
    pub appearance: Appearance,
    /// The size of the whole interface in percent, one of [`ZOOM_STEPS`];
    /// it adds to the scaling of the system.
    pub zoom: u16,
    /// Whether the text in fields is set in letters of one width, so that
    /// digits and long numbers line up.
    pub fixed_width: bool,
    /// Whether the values of the row pointed at are highlighted.
    pub mark_fill_shown: bool,
    /// The colour of the highlighter over the values pointed at.
    pub mark_fill: MarkColor,
    /// Whether the values being edited are framed.
    pub mark_frame_shown: bool,
    /// The colour of the frame around the values being edited.
    pub mark_frame: MarkColor,
    /// Where the PDF stands beside the form.
    pub pdf_place: PdfPlace,
    /// The share of the PDF in the width, where it stands left or right of
    /// the form, in thousandths: fine enough that the line does not move
    /// when it is kept; at most [`SHARE_WHOLE`]. The interface holds it
    /// within the bounds the window allows.
    pub pdf_width_share: u16,
    /// The same in the height, where it stands above or below the form:
    /// kept apart, as a window is seldom as high as it is wide.
    pub pdf_height_share: u16,
    /// Which pane of a draft is folded to a strip.
    pub pane_folded: PaneFolded,
    /// Where the document stands beside the result of a check.
    pub check_place: PdfPlace,
    /// The share of the document in the width of a check, in thousandths, while
    /// it stands beside the result.
    pub check_width_share: u16,
    /// The same in the height, while it stands above or below.
    pub check_height_share: u16,
    /// Which pane of a check is folded.
    pub check_folded: CheckFolded,
    /// What the document shows where the invoice is embedded in a PDF.
    pub check_view: CheckView,
    /// The same beside the draft made from such an invoice.
    pub draft_view: CheckView,
    /// The share of the XML in the width of the document, in thousandths, while
    /// the pages of the PDF stand beside it, by a check and by a draft.
    pub check_split_width_share: u16,
    /// The same in the height, while they stand below it.
    pub check_split_height_share: u16,
    /// Whether the origin of values read and entered is marked at their
    /// fields and counted. Values calculated or suggested are marked and
    /// counted whatever is chosen here, as they do not stand in the PDF.
    pub origins_shown: bool,
    /// Whether amounts that differ from what their parts make are pointed
    /// out at their fields and counted.
    pub differences_shown: bool,
    /// Whether the history of a draft is shown in its bar below the form and
    /// the PDF.
    pub history_bar_shown: bool,
    /// Whether the transport of the bar of the history shows its button that
    /// plays the history.
    pub history_play_shown: bool,
    /// What Enter does in a field of the form: by default it takes the
    /// value and leaves the focus where it is.
    pub enter_key: EnterKey,
    /// Whether notifications are shown, such as of a change just undone.
    pub notifications_shown: bool,
    /// Where they stand.
    pub notification_place: NotificationPlace,
    /// How many seconds one stands, between [`NOTIFICATION_LEAST_SECONDS`]
    /// and [`NOTIFICATION_MOST_SECONDS`]; none where it stays until it is
    /// closed.
    pub notification_seconds: Option<u16>,
    /// Whether a draft with changes that are not saved is backed up by
    /// itself, to be recovered after the program ended without asking.
    pub auto_backup: bool,
    /// Whether the history of a draft is saved in its draft file.
    pub history_in_file: HistoryInFile,
    /// The syntax an e-invoice was exported in last, offered the next time.
    pub export_syntax: SyntaxKind,
    /// Whether the user agreed to what is said before the first export.
    pub export_notice_agreed: bool,
    /// The width of the settings window, in CSS pixels, as the user dragged
    /// it; at least [`SETTINGS_LEAST_WIDTH`]. The interface holds it within
    /// the width of the window.
    pub settings_width: u16,
    /// The height of the settings window, in CSS pixels; at least
    /// [`SETTINGS_LEAST_HEIGHT`], held within the height of the window.
    pub settings_height: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            notation: Notation::default(),
            appearance: Appearance::default(),
            zoom: ZOOM_WHOLE,
            fixed_width: false,
            // Both marks shown; the highlighter yellow, as a highlighter is,
            // the frame orange, to stand apart.
            mark_fill_shown: true,
            mark_frame_shown: true,
            mark_fill: MarkColor::Yellow,
            mark_frame: MarkColor::Orange,
            pdf_place: PdfPlace::default(),
            // Half and half: the page and the form it is written out into
            // are read alike.
            pdf_width_share: SHARE_WHOLE / 2,
            pdf_height_share: SHARE_WHOLE / 2,
            pane_folded: PaneFolded::default(),
            check_place: PdfPlace::default(),
            check_width_share: SHARE_WHOLE / 2,
            check_height_share: SHARE_WHOLE / 2,
            check_folded: CheckFolded::default(),
            check_view: CheckView::default(),
            // The pages, as beside every other draft.
            draft_view: CheckView::Pdf,
            check_split_width_share: SHARE_WHOLE / 2,
            check_split_height_share: SHARE_WHOLE / 2,
            // Both on: what is hidden, the user chose to hide.
            origins_shown: true,
            differences_shown: true,
            // On: the bar is part of working with a draft, and it can be
            // switched off.
            history_bar_shown: true,
            history_play_shown: true,
            enter_key: EnterKey::default(),
            notifications_shown: true,
            notification_place: NotificationPlace::default(),
            // Long enough to read it and to reach its button.
            notification_seconds: Some(6),
            // On: a crash should cost no more than the last minutes of work.
            auto_backup: true,
            history_in_file: HistoryInFile::default(),
            export_syntax: SyntaxKind::default(),
            export_notice_agreed: false,
            settings_width: SETTINGS_LEAST_WIDTH,
            settings_height: SETTINGS_LEAST_HEIGHT,
        }
    }
}

impl Settings {
    /// Whether every setting stands within its range: the types hold the
    /// others, only a share can be larger than the whole, the settings window
    /// smaller than its least size, and the interface of a size that is no
    /// step.
    #[must_use]
    pub fn in_range(&self) -> bool {
        ZOOM_STEPS.contains(&self.zoom)
            && self.pdf_width_share <= SHARE_WHOLE
            && self.check_width_share <= SHARE_WHOLE
            && self.check_height_share <= SHARE_WHOLE
            && self.check_split_width_share <= SHARE_WHOLE
            && self.check_split_height_share <= SHARE_WHOLE
            && self.pdf_height_share <= SHARE_WHOLE
            && self.settings_width >= SETTINGS_LEAST_WIDTH
            && self.settings_height >= SETTINGS_LEAST_HEIGHT
            && match self.notification_seconds {
                Some(seconds) => {
                    (NOTIFICATION_LEAST_SECONDS..=NOTIFICATION_MOST_SECONDS).contains(&seconds)
                }
                None => true,
            }
    }

    /// The settings a file holds, read leniently.
    ///
    /// | The file holds                                | Settings                     |
    /// |-----------------------------------------------|------------------------------|
    /// | every setting, each readable                  | as written                   |
    /// | some settings                                 | those, the others by default |
    /// | a setting of an unknown value                 | that one by default          |
    /// | a setting outside its range (a share > 1000,  | that one by default          |
    /// | the settings window below its least size, a   |                              |
    /// | size of the interface that is no step)        |                              |
    /// | a key this program does not know              | passed over                  |
    /// | no object (a list, a number, broken JSON)     | all by default               |
    #[must_use]
    pub fn from_json(bytes: &[u8]) -> Self {
        let defaults = Self::default();
        let (Ok(Value::Object(file)), Ok(Value::Object(mut read))) = (
            serde_json::from_slice::<Value>(bytes),
            serde_json::to_value(defaults),
        ) else {
            return defaults;
        };
        // The file is laid over the defaults setting by setting; a setting is
        // taken only if the settings can still be read with it. So no setting
        // is named here, and each one added is read the same way.
        for (key, value) in file {
            if !read.contains_key(&key) {
                continue;
            }
            let mut tried = read.clone();
            tried.insert(key, value);
            if serde_json::from_value::<Self>(Value::Object(tried.clone()))
                .is_ok_and(|settings| settings.in_range())
            {
                read = tried;
            }
        }
        serde_json::from_value(Value::Object(read)).unwrap_or(defaults)
    }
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
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the settings: written whole, and held once they are written, so
    /// that the core never holds what the disk does not.
    ///
    /// | Settings                               | Afterwards                           |
    /// |----------------------------------------|--------------------------------------|
    /// | in range, written                      | on the disk and held                 |
    /// | outside their range                    | refused; those kept before stay      |
    /// | in range, but writing fails            | the error; those kept before stay, held and on the disk |
    /// | two at the same time                   | one after the other: the one that came last is on the disk and held, never one on the disk and the other held |
    /// | after a thread failed while keeping    | kept all the same                    |
    ///
    /// Writing and holding happen under one lock. Two calls that overlap
    /// would otherwise write beside the same place at once, and the older
    /// settings could be the ones that stay.
    ///
    /// # Errors
    ///
    /// Settings outside their range are refused; the error of writing them.
    /// The settings kept before stay then.
    pub fn keep(&self, settings: Settings) -> io::Result<()> {
        if !settings.in_range() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a setting stands outside its range",
            ));
        }
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(path) = &self.file {
            write(path, settings)?;
        }
        *kept = settings;
        Ok(())
    }
}

fn write(path: &Path, settings: Settings) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(&settings).map_err(io::Error::other)?;
    file::write_whole(path, &json)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::Map;

    use super::*;

    #[test]
    fn settings_written_are_read_as_they_were() {
        let settings = Settings {
            language: Language::German,
            notation: Notation::GermanSwitzerland,
            appearance: Appearance::Dark,
            zoom: 150,
            fixed_width: true,
            mark_fill_shown: false,
            mark_fill: MarkColor::Pink,
            mark_frame_shown: true,
            mark_frame: MarkColor::Green,
            pdf_place: PdfPlace::Bottom,
            pdf_width_share: 550,
            pdf_height_share: 450,
            pane_folded: PaneFolded::Pdf,
            check_place: PdfPlace::Top,
            check_width_share: 400,
            check_height_share: 300,
            check_folded: CheckFolded::Document,
            check_view: CheckView::Both,
            draft_view: CheckView::Xml,
            check_split_width_share: 600,
            check_split_height_share: 350,
            origins_shown: false,
            differences_shown: false,
            history_bar_shown: false,
            history_play_shown: false,
            enter_key: EnterKey::MoveOn,
            notifications_shown: false,
            notification_place: NotificationPlace::TopLeft,
            notification_seconds: None,
            auto_backup: false,
            history_in_file: HistoryInFile::Never,
            export_syntax: SyntaxKind::Cii,
            export_notice_agreed: true,
            settings_width: 1200,
            settings_height: 800,
        };
        let json = serde_json::to_vec(&settings).unwrap_or_default();
        assert_eq!(Settings::from_json(&json), settings);
    }

    // The table of `HistoryInFile::saves`, row by row, and what a backup holds.
    #[test]
    fn a_history_is_saved_as_answered_else_as_set() {
        use HistoryInFile::{Always, Ask, Never};
        for set in [Always, Never, Ask] {
            for has_history in [true, false] {
                assert_eq!(set.saves(Some(true), has_history), Some(true));
                assert_eq!(set.saves(Some(false), has_history), Some(false));
            }
        }
        for has_history in [true, false] {
            assert_eq!(Always.saves(None, has_history), Some(true));
            assert_eq!(Never.saves(None, has_history), Some(false));
        }
        assert_eq!(Ask.saves(None, false), Some(true));
        assert_eq!(Ask.saves(None, true), None);
        assert_eq!(
            [Always, Never, Ask].map(HistoryInFile::in_backups),
            [true, false, true]
        );
    }

    #[test]
    fn a_size_of_the_interface_that_is_no_step_is_the_whole() {
        for (text, zoom) in [
            (r#"{"zoom":50}"#, 50),
            (r#"{"zoom":240}"#, 240),
            (r#"{"zoom":0}"#, ZOOM_WHOLE),
            (r#"{"zoom":105}"#, ZOOM_WHOLE),
            (r#"{"zoom":260}"#, ZOOM_WHOLE),
            (r#"{"zoom":-50}"#, ZOOM_WHOLE),
            (r#"{"zoom":1.5}"#, ZOOM_WHOLE),
            (r#"{"zoom":"150"}"#, ZOOM_WHOLE),
        ] {
            assert_eq!(Settings::from_json(text.as_bytes()).zoom, zoom, "{text}");
        }
    }

    /// The file the defaults are written to, next to the bindings: the
    /// interface takes them from there, so that a default is set once.
    const DEFAULTS_FILE: &str = "settings-defaults.json";

    /// The file the ranges of the settings are written to, next to the
    /// bindings, so that the interface counts in the same whole.
    const RANGES_FILE: &str = "settings-ranges.json";

    #[test]
    fn the_ranges_are_written_for_the_interface() -> io::Result<()> {
        let ranges = serde_json::json!({
            "shareWhole": SHARE_WHOLE,
            "zoomWhole": ZOOM_WHOLE,
            "zoomSteps": ZOOM_STEPS,
            "settingsLeastWidth": SETTINGS_LEAST_WIDTH,
            "settingsLeastHeight": SETTINGS_LEAST_HEIGHT,
            "notificationLeastSeconds": NOTIFICATION_LEAST_SECONDS,
            "notificationMostSeconds": NOTIFICATION_MOST_SECONDS,
        });
        let text = serde_json::to_string_pretty(&ranges).map_err(io::Error::other)?;
        crate::file::write_beside_bindings(RANGES_FILE, &format!("{text}\n"))
    }

    #[test]
    fn the_defaults_are_written_for_the_interface() -> io::Result<()> {
        let defaults =
            serde_json::to_string_pretty(&Settings::default()).map_err(io::Error::other)?;
        crate::file::write_beside_bindings(DEFAULTS_FILE, &format!("{defaults}\n"))
    }

    #[test]
    fn the_names_in_the_file_are_those_of_the_interface() {
        let json = serde_json::to_string(&Settings::default()).unwrap_or_default();
        assert_eq!(
            json,
            r#"{"language":"system","notation":"automatic","appearance":"system","zoom":100,"fixedWidth":false,"markFillShown":true,"markFill":"yellow","markFrameShown":true,"markFrame":"orange","pdfPlace":"right","pdfWidthShare":500,"pdfHeightShare":500,"paneFolded":"none","checkPlace":"right","checkWidthShare":500,"checkHeightShare":500,"checkFolded":"none","checkView":"xml","draftView":"pdf","checkSplitWidthShare":500,"checkSplitHeightShare":500,"originsShown":true,"differencesShown":true,"historyBarShown":true,"historyPlayShown":true,"enterKey":"take","notificationsShown":true,"notificationPlace":"bottomRight","notificationSeconds":6,"autoBackup":true,"historyInFile":"ask","exportSyntax":"ubl","exportNoticeAgreed":false,"settingsWidth":880,"settingsHeight":576}"#
        );
    }

    #[test]
    fn a_file_that_names_the_document_by_its_xml_reads_it_as_the_document() {
        let read = Settings::from_json(br#"{"appearance":"dark","checkFolded":"xml"}"#);
        assert_eq!(read.check_folded, CheckFolded::Document);
        assert_eq!(read.check_view, CheckView::Xml);
        assert_eq!(read.draft_view, CheckView::Pdf);
    }

    #[test]
    fn a_file_written_before_enter_moved_on_reads_enter_as_taking() {
        let read = Settings::from_json(br#"{"appearance":"dark","originsShown":false}"#);
        assert_eq!(read.enter_key, EnterKey::Take);
        assert_eq!(Settings::default().enter_key, EnterKey::Take);
        assert_eq!(
            Settings::from_json(br#"{"enterKey":"moveOn"}"#).enter_key,
            EnterKey::MoveOn
        );
    }

    #[test]
    fn a_file_written_before_the_four_places_takes_the_arrangement_by_default() {
        let read = Settings::from_json(br#"{"pdfSide":"left","pdfShare":400}"#);
        assert_eq!(read, Settings::default());
        assert_eq!(read.pdf_place, PdfPlace::Right);
        assert_eq!(read.pdf_width_share, SHARE_WHOLE / 2);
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
        assert_eq!(
            read(r#"{"language":"german","appearance":[1]}"#),
            Settings {
                language: Language::German,
                ..Settings::default()
            }
        );
        assert_eq!(
            read(r#"{"pdfWidthShare":-3,"markFill":"blue"}"#),
            Settings {
                mark_fill: MarkColor::Blue,
                ..Settings::default()
            }
        );
        assert_eq!(
            read(r#"{"pdfHeightShare":5000,"markFill":"blue"}"#),
            Settings {
                mark_fill: MarkColor::Blue,
                ..Settings::default()
            }
        );
        assert_eq!(
            read(r#"{"settingsWidth":400,"settingsHeight":900}"#),
            Settings {
                settings_height: 900,
                ..Settings::default()
            }
        );
        for out_of_range in [0, 2, 31] {
            assert_eq!(
                read(&format!(r#"{{"notificationSeconds":{out_of_range}}}"#)),
                Settings::default()
            );
        }
        assert_eq!(
            read(r#"{"notificationSeconds":null}"#).notification_seconds,
            None
        );
        for broken in ["", "not json", "[1]", "7", "null", r#"{"language":5}"#] {
            assert_eq!(read(broken), Settings::default(), "{broken}");
        }
    }

    /// Every setting is read on its own: one not readable takes its default,
    /// all others stay. Walks the keys the type itself writes, so a setting
    /// added later is covered without a list of keys to keep.
    #[test]
    fn each_setting_not_readable_spoils_no_other() -> serde_json::Result<()> {
        let chosen = Settings {
            language: Language::German,
            notation: Notation::GermanSwitzerland,
            appearance: Appearance::Dark,
            zoom: 150,
            fixed_width: true,
            mark_fill_shown: false,
            mark_fill: MarkColor::Green,
            mark_frame_shown: false,
            mark_frame: MarkColor::Blue,
            pdf_place: PdfPlace::Top,
            pdf_width_share: 600,
            pdf_height_share: 300,
            pane_folded: PaneFolded::Form,
            check_place: PdfPlace::Left,
            check_width_share: 700,
            check_height_share: 200,
            check_folded: CheckFolded::Result,
            check_view: CheckView::Pdf,
            draft_view: CheckView::Both,
            check_split_width_share: 450,
            check_split_height_share: 250,
            origins_shown: false,
            differences_shown: false,
            history_bar_shown: false,
            history_play_shown: false,
            enter_key: EnterKey::MoveOn,
            notifications_shown: false,
            notification_place: NotificationPlace::TopLeft,
            notification_seconds: None,
            auto_backup: false,
            history_in_file: HistoryInFile::Never,
            export_syntax: SyntaxKind::Cii,
            export_notice_agreed: true,
            settings_width: 1000,
            settings_height: 700,
        };
        let written: Map<String, Value> = serde_json::from_value(serde_json::to_value(chosen)?)?;
        let defaults: Map<String, Value> =
            serde_json::from_value(serde_json::to_value(Settings::default())?)?;
        for key in defaults.keys() {
            let mut broken = written.clone();
            broken.insert(key.clone(), Value::from("no such value"));
            let mut expected = written.clone();
            expected.insert(key.clone(), defaults[key].clone());
            let read = Settings::from_json(&serde_json::to_vec(&broken)?);
            let expected: Settings = serde_json::from_value(Value::Object(expected))?;
            assert_eq!(read, expected, "{key}");
            assert_ne!(read, Settings::default(), "{key}");
        }
        Ok(())
    }

    #[test]
    fn settings_kept_at_the_same_time_leave_the_disk_and_the_store_alike() -> io::Result<()> {
        /// How often each of the two threads keeps its settings.
        const ROUNDS: usize = 50;

        let folder = tempfile::tempdir()?;
        let path = folder.path().join(SETTINGS_FILE);
        let store = SettingsStore::load(Some(path.clone()));
        std::thread::scope(|scope| {
            for appearance in [Appearance::Light, Appearance::Dark] {
                let store = &store;
                scope.spawn(move || {
                    for _ in 0..ROUNDS {
                        let _kept = store.keep(Settings {
                            appearance,
                            ..Settings::default()
                        });
                    }
                });
            }
        });

        let held = store.settings();
        assert_ne!(held, Settings::default());
        assert_eq!(SettingsStore::load(Some(path)).settings(), held);
        assert!(file::left_pending(folder.path())?.is_empty());
        Ok(())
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
        assert!(file::left_pending(&folder.path().join("config"))?.is_empty());
        // A setting outside its range is refused, and not held.
        let wide = Settings {
            pdf_width_share: SHARE_WHOLE + 1,
            ..Settings::default()
        };
        assert_eq!(
            store.keep(wide).map_err(|error| error.kind()),
            Err(io::ErrorKind::InvalidInput)
        );
        assert_eq!(store.settings(), settings);

        // A setting not written is not held either.
        let blocked = folder.path().join("blocked");
        fs::write(&blocked, b"a file, no folder")?;
        let store = SettingsStore::load(Some(blocked.join(SETTINGS_FILE)));
        assert!(store.keep(settings).is_err());
        assert_eq!(store.settings(), Settings::default());

        fs::write(&path, b"broken")?;
        assert_eq!(
            SettingsStore::load(Some(path)).settings(),
            Settings::default()
        );
        Ok(())
    }
}
