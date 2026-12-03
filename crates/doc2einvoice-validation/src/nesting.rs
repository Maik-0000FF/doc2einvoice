// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a document into a tree, after making sure the tree is not too deep.
//!
//! Everything that works on a document walks its tree, and much of that code
//! calls itself once per level. A document nested tens of thousands of levels
//! deep exhausts the stack of the thread, which ends the whole program; no
//! error can be returned from there. Such a document is therefore refused
//! before anything builds a tree from it.
//!
//! The guard stands at the entrances of this crate that take a document as it
//! comes from outside: [`crate::Validator`], [`crate::Syntax::of`] and
//! [`crate::specification_identifier`]. [`crate::XmlSchema`] and the Schematron
//! interpreter read a document themselves and do not measure its depth; they
//! are meant to be reached through the validator. That is a decision: whoever
//! calls them directly answers for what is passed to them.

use xmlparser::{ElementEnd, Token, Tokenizer};

use crate::error::ValidationError;

/// The deepest nesting of elements a document may have.
///
/// An invoice in UBL or CII is nested about a dozen levels deep. The limit
/// leaves room for any real document and stays far below the depth at which
/// the stack of a thread of the usual size is exhausted, which lies in the
/// thousands.
pub const MAX_NESTING_DEPTH: usize = 256;

/// Reads a document into a tree.
///
/// # Errors
///
/// Returns [`ValidationError::TooDeeplyNested`] if the elements of the
/// document are nested deeper than [`MAX_NESTING_DEPTH`], and
/// [`ValidationError::Malformed`] if it is not well-formed XML.
pub(crate) fn parse(document: &str) -> Result<roxmltree::Document<'_>, ValidationError> {
    refuse_deep_nesting(document)?;
    roxmltree::Document::parse(document)
        .map_err(|error| ValidationError::Malformed(error.to_string()))
}

/// Refuses a document whose elements are nested deeper than the limit, and
/// one whose depth cannot be told.
///
/// | Document                                          | Result               |
/// |---------------------------------------------------|----------------------|
/// | elements nested up to the limit                   | accepted             |
/// | elements nested one level deeper                  | refused: too deep    |
/// | many elements next to each other, none deep       | accepted             |
/// | an empty element (`<a/>`) at the limit            | accepted: one level  |
/// | text that looks like tags in a comment, in CDATA  | accepted: it is text |
/// | or in an attribute value                          |                      |
/// | no text at all                                    | accepted: the parser |
/// |                                                   | reports the mistake  |
/// | end tags that do not match their start tags       | accepted: the parser |
/// |                                                   | reports the mistake  |
/// | too deep before a part that cannot be cut         | refused: too deep    |
/// | a part that cannot be cut, shallow before it      | refused: malformed   |
/// | a part the parser reads and this check does not,  | refused: malformed   |
/// | such as `standalone="maybe"`, deep behind it      |                      |
///
/// The text is only cut into its parts here, one after the other; no tree is
/// built and nothing calls itself, so the depth of the document cannot harm
/// this check. Whether the document is well-formed is not decided here, with
/// one exception: where a part cannot be cut, what follows it is not seen,
/// and it may be as deep as it likes. The parser must not be handed that. It
/// reads some of what is refused here, so the document is refused as
/// malformed on the spot.
fn refuse_deep_nesting(document: &str) -> Result<(), ValidationError> {
    let mut depth: usize = 0;

    for token in Tokenizer::from(document) {
        match token {
            Ok(Token::ElementStart { .. }) => {
                depth += 1;
                if depth > MAX_NESTING_DEPTH {
                    return Err(ValidationError::TooDeeplyNested {
                        limit: MAX_NESTING_DEPTH,
                    });
                }
            }
            Ok(Token::ElementEnd {
                end: ElementEnd::Close(..) | ElementEnd::Empty,
                ..
            }) => depth = depth.saturating_sub(1),
            Ok(_) => {}
            Err(error) => return Err(ValidationError::Malformed(error.to_string())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_NESTING_DEPTH, parse, refuse_deep_nesting};
    use crate::error::ValidationError;

    fn nested(levels: usize) -> String {
        format!("{}{}", "<a>".repeat(levels), "</a>".repeat(levels))
    }

    fn is_too_deep(result: &Result<(), ValidationError>) -> bool {
        matches!(
            result,
            Err(ValidationError::TooDeeplyNested {
                limit: MAX_NESTING_DEPTH
            })
        )
    }

    fn is_malformed(result: &Result<(), ValidationError>) -> bool {
        matches!(result, Err(ValidationError::Malformed(_)))
    }

    #[test]
    fn the_limit_itself_is_accepted_and_one_level_more_is_not() {
        assert!(refuse_deep_nesting(&nested(MAX_NESTING_DEPTH)).is_ok());
        assert!(is_too_deep(&refuse_deep_nesting(&nested(
            MAX_NESTING_DEPTH + 1
        ))));
    }

    #[test]
    fn elements_next_to_each_other_are_not_deep() {
        let wide = format!("<a>{}</a>", "<b/><c></c>".repeat(MAX_NESTING_DEPTH * 4));

        assert!(refuse_deep_nesting(&wide).is_ok());
    }

    #[test]
    fn an_empty_element_counts_as_one_level() {
        let at_the_limit = format!(
            "{}<b/>{}",
            "<a>".repeat(MAX_NESTING_DEPTH - 1),
            "</a>".repeat(MAX_NESTING_DEPTH - 1)
        );
        let beyond = format!(
            "{}<b/>{}",
            "<a>".repeat(MAX_NESTING_DEPTH),
            "</a>".repeat(MAX_NESTING_DEPTH)
        );

        assert!(refuse_deep_nesting(&at_the_limit).is_ok());
        assert!(is_too_deep(&refuse_deep_nesting(&beyond)));
    }

    #[test]
    fn what_only_looks_like_tags_is_text() {
        let tags = "<a>".repeat(MAX_NESTING_DEPTH * 2);

        for document in [
            format!("<r><!-- {tags} --></r>"),
            format!("<r><![CDATA[{tags}]]></r>"),
            format!(
                "<r note=\"{}\"/>",
                "&lt;a&gt;".repeat(MAX_NESTING_DEPTH * 2)
            ),
            format!("<r note='{}'/>", ">".repeat(MAX_NESTING_DEPTH * 2)),
        ] {
            assert!(refuse_deep_nesting(&document).is_ok(), "{document:.40}");
        }
    }

    #[test]
    fn what_can_be_cut_is_left_to_the_parser_unless_it_is_too_deep() {
        for document in ["", "<a", "<a><b></a>"] {
            assert!(refuse_deep_nesting(document).is_ok(), "{document}");
        }
        let deep_then_broken = format!("{}<", "<a>".repeat(MAX_NESTING_DEPTH + 1));

        assert!(is_too_deep(&refuse_deep_nesting(&deep_then_broken)));
    }

    #[test]
    fn what_cannot_be_cut_is_refused_as_malformed() {
        for document in ["not XML", "</a></a></a>", "<a><</a>"] {
            assert!(is_malformed(&refuse_deep_nesting(document)), "{document}");
        }
    }

    #[test]
    fn what_the_parser_reads_and_this_check_does_not_is_refused_however_deep_it_goes_on() {
        /// Deep enough to exhaust the stack of a thread if a tree were built.
        const LEVELS: usize = 200_000;
        /// A declaration the parser takes as it is; only `yes` and `no` are allowed.
        const DECLARATION: &str = r#"<?xml version="1.0" standalone="maybe"?>"#;

        for levels in [1, LEVELS] {
            let document = format!("{DECLARATION}{}", nested(levels));

            assert!(
                matches!(parse(&document), Err(ValidationError::Malformed(_))),
                "{levels}"
            );
        }
    }

    #[test]
    fn a_document_far_deeper_than_any_stack_allows_is_refused_and_does_not_crash() {
        /// Deep enough to exhaust the stack of a thread if a tree were built.
        const LEVELS: usize = 200_000;

        assert!(matches!(
            parse(&nested(LEVELS)),
            Err(ValidationError::TooDeeplyNested { .. })
        ));
    }

    #[test]
    fn a_document_at_the_limit_is_read_into_a_tree() -> Result<(), ValidationError> {
        let document = nested(MAX_NESTING_DEPTH);

        assert_eq!(
            parse(&document)?.descendants().count(),
            MAX_NESTING_DEPTH + 1
        );
        Ok(())
    }
}
