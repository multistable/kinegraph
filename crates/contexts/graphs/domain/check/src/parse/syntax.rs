// SPDX-License-Identifier: Apache-2.0
//! The sentence of each error of the parser, in words of ours, true of every text where the
//! parser stops so. Every kind is matched by its name, so a kind that a later parser adds stops
//! the build here, and no finding ever says what the parser would.

use graphs::Rule;
use jsonc_parser::ParseStringErrorKind as Text;
use jsonc_parser::errors::ParseErrorKind as Kind;

use crate::scan;

/// Returns the rule and the sentence of a finding where the parser stopped with `kind`: the file
/// nests past its bound, writes half of a surrogate pair alone in a `\u` escape, or is not JSON.
pub(crate) fn message(kind: &Kind) -> (Rule, String) {
    let wrong = match kind {
        // The pass refuses a file at the bracket that opens its 257th level, no later than the
        // place where the parser meets its own bound of 512, so the parser's bound never
        // decides; were it to, the file nests past the bound all the same.
        Kind::NestingDepthExceeded => return (Rule::OutOfBounds, scan::too_deep()),
        Kind::BareDecimalPointNumbersNotAllowed => {
            "a number has no digit before or after its decimal point"
        }
        Kind::CommentsNotAllowed => "it holds a comment, and JSON has none",
        Kind::ExpectedColonAfterObjectKey => "a key is not followed by a colon",
        Kind::ExpectedObjectValue => "a key has no value after its colon",
        Kind::ExpectedDigit => "a number lacks a digit where JSON writes one",
        Kind::ExpectedDigitFollowingNegativeSign => "a minus sign is not followed by a digit",
        Kind::ExpectedPlusMinusOrDigitInNumberLiteral => "the exponent of a number has no digit",
        Kind::ExpectedStringObjectProperty => "a key is not a text in double quotes",
        Kind::HexadecimalNumbersNotAllowed => "a number is written in hexadecimal",
        Kind::ExpectedComma => {
            "a value follows an item or a member with no comma between them, as the digits \
             after a number's leading 0 do"
        }
        Kind::MultipleRootJsonValues => "something follows the one value that it holds",
        Kind::NonFiniteNumbersNotAllowed => "a number is written as Infinity or NaN",
        Kind::SingleQuotedStringsNotAllowed => "a text is in single quotes",
        Kind::String(
            Text::InvalidEscapeInSingleQuoteString
            | Text::InvalidEscapeInDoubleQuoteString
            | Text::InvalidEscape
            | Text::ExpectedTwoHexDigits,
        ) => "a text holds an escape that JSON does not write",
        Kind::String(Text::ExpectedFourHexDigits) => {
            "a \\u escape is not followed by four hexadecimal digits"
        }
        // RFC 8259's grammar writes such an escape, so the file is not said to be other than
        // JSON: it is refused as `serde_json` refuses it, since no Unicode text can hold it.
        Kind::String(Text::InvalidUnicodeEscapeSequence(_)) => {
            let message = "A text in the file holds a \\u escape that writes half of a surrogate \
                           pair alone, which no Unicode text can hold.";
            return (Rule::NotUnicode, message.to_owned());
        }
        Kind::String(Text::UnterminatedStringLiteral) => "a text has no closing double quote",
        Kind::TrailingCommasNotAllowed => "a comma follows the last item of a list or an object",
        Kind::UnaryPlusNumbersNotAllowed => "a number opens with a plus sign",
        Kind::UnexpectedCloseBrace => "a closing brace stands where no object can close",
        Kind::UnexpectedCloseBracket => "a closing bracket stands where no list can close",
        Kind::UnexpectedColon => "a colon follows no key",
        Kind::UnexpectedComma => "a comma follows no item",
        Kind::UnexpectedWord => {
            "a word stands where a value should, and JSON's words are true, false and null"
        }
        Kind::UnexpectedToken => {
            "it writes what JSON does not, such as a word but true, false and null"
        }
        Kind::UnexpectedTokenInObject => {
            "something stands in an object where a key, a comma or its closing brace belongs"
        }
        Kind::UnterminatedArray => "a list is never closed",
        Kind::UnterminatedCommentBlock => "a comment is never closed, and JSON has no comments",
        Kind::UnterminatedObject => "an object is never closed",
    };
    (Rule::NotJson, format!("The file is not JSON: {wrong}."))
}
