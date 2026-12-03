// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one way this crate writes XML: elements with attributes and text,
//! nested by closures, escaped by the XML library.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesStart, BytesText, Event};

/// The version and encoding every document is declared with.
const XML_VERSION: &str = "1.0";
const XML_ENCODING: &str = "UTF-8";

/// An attribute: its name and its value.
pub(crate) type Attribute<'a> = (&'a str, &'a str);

/// The attribute `name` with `value`, if there is a value that is not
/// blank; a blank attribute is left out, as a blank text is.
///
/// | Value              | Attribute    |
/// |--------------------|--------------|
/// | `0088`             | `a="0088"`   |
/// | none               | none         |
/// | empty              | none         |
/// | only spaces        | none         |
pub(crate) fn optional_attribute<'a>(name: &'a str, value: Option<&'a str>) -> Vec<Attribute<'a>> {
    given(value)
        .map(|value| (name, value))
        .into_iter()
        .collect()
}

/// `value`, unless it is blank: a value that is empty or only white space is
/// a value that is not there.
pub(crate) fn given(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.trim().is_empty())
}

/// The characters below the space that XML 1.0 allows: tab, line feed and
/// carriage return.
const ALLOWED_CONTROLS: [char; 3] = ['\t', '\n', '\r'];

/// The first character XML 1.0 allows that is no control character.
const FIRST_PLAIN: char = ' ';

/// The two characters at the end of the first plane that XML 1.0 does not
/// allow, though they are no control characters.
const NONCHARACTERS: [char; 2] = ['\u{FFFE}', '\u{FFFF}'];

/// Refuses a text XML 1.0 cannot hold. Escaping does not help: the standard
/// allows these characters in no form, and a document with one is not XML.
/// The text is not changed to make it fit; what is written is what was
/// given, or nothing.
///
/// | Text                                   | Result                    |
/// |----------------------------------------|---------------------------|
/// | letters, digits, `<`, `&`, any script  | written (escaped where needed) |
/// | tab, line feed, carriage return        | written                   |
/// | any other character below the space, as a form feed or a null | refused |
/// | `U+FFFE`, `U+FFFF`                     | refused                   |
/// | `U+007F`, `U+0085`, a private-use or an unassigned character | written: the standard allows them |
/// | empty                                  | written                   |
fn writable(text: &str) -> std::io::Result<()> {
    let refused = text.chars().find(|character| {
        (*character < FIRST_PLAIN && !ALLOWED_CONTROLS.contains(character))
            || NONCHARACTERS.contains(character)
    });
    match refused {
        None => Ok(()),
        Some(character) => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "a value holds the character U+{:04X}, which XML 1.0 does not allow",
                u32::from(character)
            ),
        )),
    }
}

/// A document being written.
pub(crate) struct Xml {
    writer: Writer<Vec<u8>>,
}

impl Xml {
    /// A document that starts with its XML declaration.
    pub(crate) fn new() -> std::io::Result<Self> {
        let mut writer = Writer::new(Vec::new());
        writer.write_event(Event::Decl(BytesDecl::new(
            XML_VERSION,
            Some(XML_ENCODING),
            None,
        )))?;
        Ok(Self { writer })
    }

    /// An element whose content `body` writes, if that content is not
    /// empty. No element is ever written empty: a value that is blank is a
    /// value that is not there.
    ///
    /// | Content `body` writes        | Written             |
    /// |------------------------------|---------------------|
    /// | `<b>1</b>`                   | `<a><b>1</b></a>`   |
    /// | nothing, or only blank texts | nothing             |
    pub(crate) fn element(
        &mut self,
        name: &str,
        attributes: &[Attribute<'_>],
        body: impl FnOnce(&mut Self) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let content = Self::content(body)?;
        if content.is_empty() {
            return Ok(());
        }
        self.wrap(name, attributes, &content)
    }

    /// An element that stands for one value and holds a fixed code beside
    /// it, as a reference with its type code: written only if the value is
    /// given. `body` writes the content and is handed the value.
    ///
    /// Without this, the fixed code alone would be content enough for
    /// [`Xml::element`] to write the element, and the document would hold a
    /// reference to nothing.
    ///
    /// | Value              | Written                         |
    /// |--------------------|---------------------------------|
    /// | `4711`             | the element, as `body` writes it |
    /// | none               | nothing                         |
    /// | empty, only spaces | nothing: not the code alone     |
    pub(crate) fn element_of(
        &mut self,
        value: Option<&str>,
        name: &str,
        attributes: &[Attribute<'_>],
        body: impl FnOnce(&mut Self, &str) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        match given(value) {
            Some(value) => self.element(name, attributes, |xml| body(xml, value)),
            None => Ok(()),
        }
    }

    /// An element the XML Schema requires, written even if it is empty.
    pub(crate) fn required_element(
        &mut self,
        name: &str,
        attributes: &[Attribute<'_>],
        body: impl FnOnce(&mut Self) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let content = Self::content(body)?;
        self.wrap(name, attributes, &content)
    }

    /// What `body` writes, as XML not yet placed in the document.
    fn content(body: impl FnOnce(&mut Self) -> std::io::Result<()>) -> std::io::Result<Vec<u8>> {
        let mut inner = Self {
            writer: Writer::new(Vec::new()),
        };
        body(&mut inner)?;
        Ok(inner.finish())
    }

    /// The element `name` around `content`, which is written XML already.
    fn wrap(
        &mut self,
        name: &str,
        attributes: &[Attribute<'_>],
        content: &[u8],
    ) -> std::io::Result<()> {
        for (_, value) in attributes {
            writable(value)?;
        }
        let start = BytesStart::new(name).with_attributes(attributes.iter().copied());
        let end = start.to_end().into_owned();
        self.writer.write_event(Event::Start(start))?;
        self.writer.get_mut().extend_from_slice(content);
        self.writer.write_event(Event::End(end))
    }

    /// An element that holds only `text`, if the text is not blank.
    ///
    /// | Text                       | Written        |
    /// |----------------------------|----------------|
    /// | `a`                        | `<x>a</x>`     |
    /// | ` a `                      | `<x> a </x>`   |
    /// | empty                      | nothing        |
    /// | only spaces or line breaks | nothing        |
    /// | a character XML 1.0 does not allow, in the text or in an attribute | an error: nothing is written of it |
    pub(crate) fn text(
        &mut self,
        name: &str,
        attributes: &[Attribute<'_>],
        text: &str,
    ) -> std::io::Result<()> {
        if given(Some(text)).is_none() {
            return Ok(());
        }
        writable(text)?;
        self.element(name, attributes, |xml| {
            xml.writer.write_event(Event::Text(BytesText::new(text)))
        })
    }

    /// An element that holds `text`, if there is any.
    pub(crate) fn optional_text(&mut self, name: &str, text: Option<&str>) -> std::io::Result<()> {
        match text {
            Some(text) => self.text(name, &[], text),
            None => Ok(()),
        }
    }

    /// The document as UTF-8.
    pub(crate) fn finish(self) -> Vec<u8> {
        self.writer.into_inner()
    }
}

#[cfg(test)]
mod tests {
    use super::{Xml, writable};

    fn written_xml(build: impl FnOnce(&mut Xml) -> std::io::Result<()>) -> String {
        let mut xml = Xml::new().unwrap_or_else(|error| unreachable!("{error}"));
        build(&mut xml).unwrap_or_else(|error| unreachable!("{error}"));
        String::from_utf8(xml.finish()).unwrap_or_else(|error| unreachable!("{error}"))
    }

    #[test]
    fn text_and_attributes_are_escaped() {
        let document = written_xml(|xml| xml.text("a", &[("b", "x\"<&")], "1 < 2 & 3"));
        assert!(
            document.ends_with(r#"<a b="x&quot;&lt;&amp;">1 &lt; 2 &amp; 3</a>"#),
            "{document}"
        );
    }

    #[test]
    fn what_xml_cannot_hold_is_refused_and_everything_else_written() {
        for text in [
            "a\u{0}b",
            "\u{1}",
            "a\u{C}",
            "\u{1F}",
            "\u{FFFE}",
            "x\u{FFFF}",
        ] {
            assert!(writable(text).is_err(), "{text:?}");
            let mut xml = Xml::new().unwrap_or_else(|error| unreachable!("{error}"));
            assert!(xml.text("x", &[], text).is_err(), "{text:?}");
            assert!(xml.text("x", &[("a", text)], "1").is_err(), "{text:?}");
        }
        for text in [
            "",
            "a\tb\nc\rd",
            "ä €",
            "\u{7F}",
            "\u{85}",
            "\u{E000}",
            "\u{10FFFF}",
            "<&>",
        ] {
            assert!(writable(text).is_ok(), "{text:?}");
        }
        let document = written_xml(|xml| xml.text("x", &[("a", "1\t2")], "a\nb"));
        assert!(document.contains("a\nb"), "{document}");
    }

    #[test]
    fn blank_texts_follow_their_table() {
        for (text, written) in [
            ("a", "<x>a</x>"),
            (" a ", "<x> a </x>"),
            ("", ""),
            ("  \n\t", ""),
        ] {
            let document = written_xml(|xml| xml.text("x", &[], text));
            assert!(
                document.ends_with(&format!("?>{written}")),
                "{text:?}: {document}"
            );
        }
    }

    #[test]
    fn an_element_of_a_value_is_not_written_for_its_fixed_code_alone() {
        let reference = |value: Option<&str>| {
            written_xml(|xml| {
                xml.element_of(value, "ref", &[], |xml, value| {
                    xml.text("id", &[], value)?;
                    xml.text("type", &[], "50")
                })
            })
        };
        assert!(reference(Some("4711")).ends_with("<ref><id>4711</id><type>50</type></ref>"));
        for blank in [None, Some(""), Some("  \n")] {
            assert!(reference(blank).ends_with("?>"), "{blank:?}");
        }
    }

    #[test]
    fn an_element_with_only_blank_content_is_not_written() {
        let document =
            written_xml(|xml| xml.element("a", &[("b", "c")], |xml| xml.text("x", &[], " ")));
        assert!(document.ends_with("?>"), "{document}");
    }

    #[test]
    fn a_required_element_is_written_even_if_empty() {
        let document = written_xml(|xml| xml.required_element("a", &[], |_| Ok(())));
        assert!(document.ends_with("?><a></a>"), "{document}");
    }

    #[test]
    fn optional_attributes_follow_their_table() {
        assert_eq!(
            super::optional_attribute("a", Some("0088")),
            [("a", "0088")]
        );
        for value in [None, Some(""), Some("  ")] {
            assert!(
                super::optional_attribute("a", value).is_empty(),
                "{value:?}"
            );
        }
    }

    #[test]
    fn elements_nest_and_close_in_order() {
        let document = written_xml(|xml| {
            xml.element("a", &[], |xml| {
                xml.optional_text("b", Some("1"))?;
                xml.optional_text("c", None)
            })
        });
        assert!(
            document.starts_with(r#"<?xml version="1.0" encoding="UTF-8"?>"#),
            "{document}"
        );
        assert!(document.ends_with("<a><b>1</b></a>"), "{document}");
    }
}
