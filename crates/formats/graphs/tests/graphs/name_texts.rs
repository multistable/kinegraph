// SPDX-License-Identifier: Apache-2.0
//! The texts that are a workflow's name, a name in a document, a kind's name, a kind's version, a kind with its version and an error type, and those that are not (document §1, §2, manifest §1, errors §2). The tests of each type's `written` and the schemas' read the same lists, so that a judge and its pattern count alike.

/// The texts of one form: those that are of it, and those that are not.
pub(crate) struct Texts {
    /// Texts that are of the form.
    pub(crate) admitted: Vec<String>,
    /// Texts that are not of it.
    pub(crate) refused: Vec<String>,
}

/// Returns each text as one that is owned.
fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// A workflow's name. Admitted: one letter, one digit, one group of both, three groups, and 63 characters, the most, in one group and in two. Refused: an empty text; a hyphen alone, at the start, at the end, or two together; a capital; an underscore, a dot or a space; a letter that is not ASCII; a line feed at its end; and 64 characters, in one group and in two.
pub(crate) fn workflow_names() -> Texts {
    let mut admitted = owned(&["a", "2", "refund2", "refund-by-2"]);
    admitted.extend(["x".repeat(63), format!("{}-y", "x".repeat(61))]);
    let mut refused = owned(&[
        "",
        "-",
        "-refund",
        "refund-",
        "refund--2",
        "Refund",
        "refund_2",
        "refund.2",
        "refund 2",
        "r\u{e9}fund",
        "refund\n",
    ]);
    refused.extend(["x".repeat(64), format!("{}-y", "x".repeat(62))]);
    Texts { admitted, refused }
}

/// A name in a document. Admitted: one letter, one digit, an underscore alone and a hyphen alone; letters of both cases with digits, `_` and `-`; and 63 characters, the most. Refused: an empty text; a dot, a space, an `@`; a letter that is not ASCII; a line feed at its end; and 64 characters.
pub(crate) fn names_in_a_document() -> Texts {
    let mut admitted = owned(&["a", "2", "_", "-", "Fetch_order-2"]);
    admitted.push("x".repeat(63));
    let mut refused = owned(&[
        "",
        "fetch.order",
        "fetch order",
        "fetch@1",
        "f\u{e9}tch",
        "fetch\n",
    ]);
    refused.push("x".repeat(64));
    Texts { admitted, refused }
}

/// A kind's name. Admitted: kinegraph's own, with a hyphen, an underscore, a digit and a capital; with a namespace, with dots and a capital after it; and 128 characters, the most, with no namespace and after one. Refused: an empty text; a namespace or a rest that is empty; a namespace that opens with a capital, a digit or an underscore, or holds a hyphen; a space; a version beside it, with a namespace and with none; a letter that is not ASCII; a line feed at its end; and 129 characters, with no namespace and after one.
pub(crate) fn kind_names() -> Texts {
    let mut admitted = owned(&[
        "transform",
        "on-start_2",
        "A",
        "shop.refund",
        "shop.refund.v2",
        "s_1.R-e.fund",
    ]);
    admitted.extend(["x".repeat(128), format!("a.{}", "x".repeat(128))]);
    let mut refused = owned(&[
        "",
        ".",
        "shop.",
        ".refund",
        "Shop.refund",
        "1shop.refund",
        "_shop.refund",
        "s-hop.refund",
        "shop refund",
        "shop.re fund",
        "shop.refund@1",
        "transform@1",
        "shop.r\u{e9}fund",
        "transform\n",
    ]);
    refused.extend(["x".repeat(129), format!("a.{}", "x".repeat(129))]);
    Texts { admitted, refused }
}

/// A kind's version. Admitted: one digit; dots, a hyphen and an underscore; and 64 characters, the most. Refused: an empty text; a space; an `@`; a letter that is not ASCII; a line feed at its end; and 65 characters.
pub(crate) fn kind_versions() -> Texts {
    let mut admitted = owned(&["1", "1.0-rc", "v_2"]);
    admitted.push("x".repeat(64));
    let mut refused = owned(&["", "1 0", "1@2", "\u{e9}", "1\n"]);
    refused.push("x".repeat(65));
    Texts { admitted, refused }
}

/// A kind with its version. Admitted: one of kinegraph's own; one with a namespace; dots on both sides; and the longest of each side. Refused: an empty text; no `@`; nothing before it or after it; two of them; a name or a version that is not one; a letter that is not ASCII, on each side; a line feed at its end; and a side that is one character too long.
pub(crate) fn kinds_and_versions() -> Texts {
    let mut admitted = owned(&["transform@1", "shop.refund@1", "shop.refund.v2@1.0-rc"]);
    admitted.push(format!("{}@{}", "x".repeat(128), "y".repeat(64)));
    let mut refused = owned(&[
        "",
        "shop.refund",
        "@1",
        "shop.refund@",
        "shop.refund@1@2",
        "Shop.refund@1",
        "shop.refund@1 0",
        "shop.r\u{e9}fund@1",
        "shop.refund@\u{e9}",
        "shop.refund@1\n",
    ]);
    refused.extend([
        format!("{}@1", "x".repeat(129)),
        format!("shop.refund@{}", "y".repeat(65)),
    ]);
    Texts { admitted, refused }
}

/// An error type. Admitted: two parts; three; digits and underscores after a part's first letter. Refused: an empty text; one part; a part that is empty, at the end, at the start or between two dots; a part that opens with a capital, a digit or an underscore, or holds a capital, a hyphen or a space; a letter that is not ASCII; and a line feed at its end.
pub(crate) fn error_types() -> Texts {
    let admitted = owned(&["shop.busy", "attempt.lost", "a.b.c", "a1.b_2"]);
    let refused = owned(&[
        "",
        "busy",
        "shop.",
        ".busy",
        "shop..busy",
        "Shop.busy",
        "shop.Busy",
        "shop.1busy",
        "_shop.busy",
        "shop.bu-sy",
        "shop.too busy",
        "caf\u{e9}.busy",
        "shop.busy\n",
    ]);
    Texts { admitted, refused }
}
