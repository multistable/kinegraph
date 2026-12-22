// SPDX-License-Identifier: Apache-2.0
//! The description of every field that an author can document is asked, in each of serde's four representations of an enum, and of none that serde writes for the representation: a variant's name, a tag, a content.

use kinegraph_sdk::{Failed, Job, NotAnEffect, StatedFailure, effect};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// What a newtype variant holds.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Inner {
    /// How many.
    count: u32,
}

/// Defines two enums of one representation, with a unit, a newtype and a struct variant: one with every field documented, and one whose struct variant leaves `width` undocumented, its first field, so that it stands where a tag's content would.
macro_rules! represented {
    ($documented:ident, $bare:ident, #[$($representation:tt)*]) => {
        /// A packing, every field documented.
        #[derive(Clone, Serialize, Deserialize, JsonSchema)]
        #[$($representation)*]
        enum $documented {
            /// Loose.
            Loose,
            /// In a crate.
            Crated(Inner),
            /// In a box.
            Boxed {
                /// The box's width.
                width: u32,
                /// The box's height.
                height: u32,
            },
        }

        /// A packing whose box leaves its width undocumented.
        #[derive(Clone, Serialize, Deserialize, JsonSchema)]
        #[$($representation)*]
        enum $bare {
            /// Loose.
            Loose,
            /// In a crate.
            Crated(Inner),
            /// In a box.
            Boxed {
                width: u32,
                /// The box's height.
                height: u32,
            },
        }
    };
}

represented!(External, ExternalBare, #[serde(rename_all = "snake_case")]);
represented!(Internal, InternalBare, #[serde(tag = "kind")]);
represented!(Adjacent, AdjacentBare, #[serde(tag = "kind", content = "data")]);
represented!(Untagged, UntaggedBare, #[serde(untagged)]);

/// An internally tagged packing whose one variant of fields holds one field alone, undocumented: the shape that the schema does not tell from an adjacently tagged enum whose content is `width`.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind")]
enum Lone {
    /// Loose.
    Loose,
    /// In a box.
    Boxed { width: u32 },
}

/// An untagged packing that takes no other field, whose one variant of fields holds one field alone, undocumented: its schema is the one of an externally tagged variant's wrapper, but it stands under `anyOf`, where schemars writes an untagged enum's variants, and an externally tagged one's under `oneOf`.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
enum UntaggedLone {
    /// Loose.
    Loose,
    /// In a box.
    Boxed { width: u32 },
}

/// An internally tagged packing whose one variant of fields holds one field alone, undocumented, beside a newtype variant over a struct: the newtype variant holds its value at its own level, which an adjacently tagged enum never does, so the field is no content.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind")]
enum LoneBesideNewtype {
    /// In a box.
    Boxed { width: u32 },
    /// In a crate.
    Crated(Inner),
}

/// An internally tagged packing of no newtype variant, whose variant of fields holds two, the first undocumented: two fields beside the tag are no content.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind")]
enum InternalPair {
    /// Loose.
    Loose,
    /// In a box.
    Boxed {
        width: u32,
        /// The box's height.
        height: u32,
    },
}

/// A packing flattened into the struct that holds it, beside a field of its own: schemars writes an externally tagged variant's wrapper there open.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Flattened<P> {
    /// A label.
    label: String,
    /// How it is packed.
    #[serde(flatten)]
    packing: P,
}

/// What a kind takes, gives, or says of a failure: a packing.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Packed<P> {
    /// How it is packed.
    packing: P,
}

/// Where the packing stands in a kind: in what it takes, in what it gives, or in a failure's details.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// The configuration.
    Config,
    /// The output of `main`.
    Output,
    /// A stated failure's details.
    Details,
}

/// What a kind takes or gives where the packing stands elsewhere.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Plain {
    /// An order.
    order_id: String,
}

/// Returns the refusal of a kind whose packing, of the type `P`, stands at the place given, or none where a manifest comes.
fn refusal<P>(place: Place, packing: P) -> Option<String>
where
    P: Clone + Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
{
    let plain = Plain {
        order_id: "o".to_owned(),
    };
    let packed = Packed { packing };
    let made: Result<String, NotAnEffect> = match place {
        Place::Config => {
            let handler = |_job: Job, _config: Packed<P>| async {
                Ok::<Plain, Failed>(Plain {
                    order_id: "o".to_owned(),
                })
            };
            effect("shop.pack@1", "Pack.", handler)
                .example(packed, plain)
                .manifest()
        }
        Place::Output => {
            let given = packed.clone();
            let handler = move |_job: Job, _config: Plain| {
                let given = given.clone();
                async move { Ok::<Packed<P>, Failed>(given) }
            };
            effect("shop.pack@1", "Pack.", handler)
                .example(plain, packed)
                .manifest()
        }
        Place::Details => {
            let stated: StatedFailure<Packed<P>> =
                StatedFailure::new("shop.unpacked", "Not packed.");
            let handler = |_job: Job, config: Plain| async { Ok::<Plain, Failed>(config) };
            effect("shop.pack@1", "Pack.", handler)
                .example(plain.clone(), plain)
                .failure(&stated)
                .manifest()
        }
    };
    made.err().map(|refused| refused.to_string())
}

/// Every field that an author can document is asked its description in each of serde's representations of an enum, and no property that serde writes for one is.
///
/// Scenario: an enum in each representation, externally tagged, internally tagged, adjacently tagged and untagged, each with a unit, a newtype and a struct variant, and the externally tagged one flattened into a struct too, stands in a kind's configuration, its output and a failure's details: once with every field documented, and once with the struct variant's `width` undocumented; and an internally tagged enum, an untagged one that takes no other field, and an internally tagged one beside a newtype variant, whose one variant of fields holds `width` alone, undocumented, stand in each place, and so does an internally tagged enum of no newtype variant whose variant of fields leaves `width` undocumented beside `height`.
///
/// Expected behavior:
/// - every field documented, a manifest comes, for each representation and place;
/// - `width` undocumented, the kind is refused, and the refusal names `width`, for each representation and place, the untagged enum of one lone field and the internally tagged one beside a newtype variant among them;
/// - the internally tagged enum of one lone field is not refused: its schema is the one of an adjacently tagged enum whose content is `width`, which serde writes and an author cannot document.
#[test]
fn a_field_is_asked_its_description_in_each_representation_of_an_enum() {
    let (height, width) = (1, 2);
    for place in [Place::Config, Place::Output, Place::Details] {
        let documented = [
            refusal(place, External::Boxed { height, width }),
            refusal(place, Internal::Boxed { height, width }),
            refusal(place, Adjacent::Boxed { height, width }),
            refusal(place, Untagged::Boxed { height, width }),
            refusal(
                place,
                Flattened {
                    label: "l".to_owned(),
                    packing: External::Boxed { height, width },
                },
            ),
        ];
        let bare = [
            refusal(place, ExternalBare::Boxed { height, width }),
            refusal(place, InternalBare::Boxed { height, width }),
            refusal(place, AdjacentBare::Boxed { height, width }),
            refusal(place, UntaggedBare::Boxed { height, width }),
            refusal(place, UntaggedLone::Boxed { width }),
            refusal(place, LoneBesideNewtype::Boxed { width }),
            refusal(place, InternalPair::Boxed { width, height }),
            refusal(
                place,
                Flattened {
                    label: "l".to_owned(),
                    packing: ExternalBare::Boxed { height, width },
                },
            ),
        ];
        let lone = refusal(place, Lone::Boxed { width });

        assert_eq!(documented, [None, None, None, None, None], "{place:?}");
        let named: Vec<bool> = (bare.iter())
            .map(|refused| {
                refused
                    .as_ref()
                    .is_some_and(|refused| refused.ends_with("and `width` has none"))
            })
            .collect();
        assert_eq!(named, [true; 8], "{place:?}: {bare:?}");
        assert_eq!(lone, None, "{place:?}");
    }
}

/// A label of one of two forms, whose schema is written by hand: each form requires, first, a text `label` that says nothing of itself and is no tag, since it names no form.
#[derive(Clone, Serialize, Deserialize)]
struct Label {
    /// The label.
    label: String,
    /// A short form.
    short: String,
}

impl JsonSchema for Label {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Label".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A label of one of two forms.",
            "oneOf": [
                {
                    "type": "object",
                    "properties": {
                        "label": {"type": "string"},
                        "short": {"type": "string", "description": "A short form."}
                    },
                    "required": ["label", "short"]
                },
                {
                    "type": "object",
                    "properties": {
                        "label": {"type": "string"},
                        "long": {"type": "string", "description": "A long form."}
                    },
                    "required": ["label", "long"]
                }
            ]
        })
    }
}

/// A property that every variant requires as a text, but not as its variant's name, is no tag, and is asked its description.
///
/// Scenario: a kind gives a packing that is a label, whose schema, written by hand, is `oneOf` two objects, each of which requires, first, a text `label` with no `const` and no description.
///
/// Expected behavior:
/// - the kind is refused, and the refusal names the type that the schema is of, `Packed`, and `label`.
#[test]
fn a_text_that_names_no_variant_is_no_tag() {
    let given = Label {
        label: "l".to_owned(),
        short: "s".to_owned(),
    };

    let refusal = refusal(Place::Output, given);

    assert_eq!(
        refusal.as_deref(),
        Some(
            "shop.pack@1: Packed: every field has a description, a doc comment, and `label` has none"
        )
    );
}
