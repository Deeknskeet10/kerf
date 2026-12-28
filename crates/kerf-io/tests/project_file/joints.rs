// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Joints in the project file: format 2
//! (`docs/adr/0012-joints-in-the-document.md`).
//!
//! - A document with joints is written as one exact text, set down here by
//!   hand, and that text reads as the document.
//! - Each way two parts can meet, each kind of value a setting can have,
//!   and the cases that are easy to get wrong (a length below zero, a key
//!   that TOML wants in quotes, a kind of joint this Kerf has never heard
//!   of, several joints, none) are written and read back: the same
//!   document, and the same bytes when written again.
//! - A file of format 1 has no joints. The two that are kept still open,
//!   and one that holds a joint is refused.
//!
//! This crate does not know what any joint cuts, and neither does the
//! file. The kinds here are only keys, and several are made up. Nothing
//! here says that a rail's top end can really meet a leg's right side: a
//! file may hold a joint that does not fit, and `kerf-joints` says so when
//! the project is worked out.

use std::fs;
use std::path::{Path, PathBuf};

use kerf_core::{
    Arrangement, Command, Contents, Document, Face, Joint, JointId, LayerId, Length, MAX_SIZE,
    Meeting, Member, Part, PartId, Placement, Point3, Saw, Setting, SpeciesId, Value,
};
use kerf_io::{from_text, load, to_text};

use super::{DEFAULT_SAW, GOLDEN, golden_document, in_format, kept, mm, plank};

// ---------------------------------------------------------------------------
// The golden text
// ---------------------------------------------------------------------------

/// What follows [`GOLDEN`] in the file of [`joined_document`]: one more
/// part, and then the joints, written out by hand as they must be.
///
/// The lengths, worked out here and not by the program:
///
/// - The Apron is as long as the plank suggests, 600 mm, and stands 90 mm
///   along x and 500 mm up. None of the three is a multiple of 127 mm, so
///   none is on the 1/64 in grid, and each is written in millimetres.
/// - 2 1/2 in is 5/2 x 25,400,000 = 63,500,000 nm.
/// - -1/8 in is -(25,400,000 / 8) = -3,175,000 nm.
/// - 4,294,967,295 is 2^32 - 1, the most a count holds.
///
/// What the text holds, joint by joint:
///
/// - Joint 1 is the layout of the task and of ADR 0012: a corner, so it has
///   an `end`, and one setting of each of the five kinds of value, in an
///   order that is not the alphabet's.
/// - Joint 2 has no settings, so it has no `[joint.set]`, and the next
///   joint follows it directly.
/// - Joint 7 is of a kind no Kerf knows, with the most rules there can be.
///   Three of its keys are not what TOML lets stand bare (a space, a dot, a
///   quote) and are written in double quotes. The fourth is a digit, which
///   TOML does let stand bare.
///
/// The joints are in the document's order, which here is also the order of
/// their numbers. `parts` and `faces` are in the order the meeting names
/// its two members: the part that meets and then the part that receives.
const JOINED: &str = r#"
[[part]]
id = 5
name = "Apron"
stock = "plank"
species = "pine"
layer = 1
length = "600 mm"
at = ["90 mm", "0 in", "500 mm"]
facing = ["+x", "+y"]

[[joint]]
id = 1
kind = "mortise-and-tenon"
rules = 1
meeting = "corner"
parts = [5, 1]
faces = ["top", "right"]
end = "top"

[joint.set]
length = "2 1/2 in"
through = true
fingers = 5
side = { choice = "upper" }
slope = { rise = 1, run = 6 }

[[joint]]
id = 2
kind = "half-lap"
rules = 3
meeting = "cross"
parts = [2, 1]
faces = ["front", "back"]

[[joint]]
id = 7
kind = "wedged thing/v2"
rules = 4294967295
meeting = "butt"
parts = [2, 5]
faces = ["bottom", "left"]

[joint.set]
"shoulder offset" = "-1/8 in"
"pins.count" = 0
"say \"when\"" = false
5 = { choice = "a b" }
"#;

/// The whole text of the file of [`joined_document`].
pub(super) fn joined_text() -> String {
    format!("{GOLDEN}{JOINED}")
}

const LEG: PartId = PartId::new(1);
const RAIL: PartId = PartId::new(2);
const APRON: PartId = PartId::new(5);

fn joint(number: u64, kind: &str, rules: u32, meeting: Meeting) -> Joint {
    Joint {
        id: JointId::new(number),
        kind: kind.to_owned(),
        rules,
        meeting,
        settings: Vec::new(),
    }
}

/// Joint 1 of [`JOINED`].
fn tenon() -> Joint {
    Joint {
        settings: vec![
            Setting::new("length", Value::Length(Length::from_nm(63_500_000))),
            Setting::new("through", Value::Toggle(true)),
            Setting::new("fingers", Value::Count(5)),
            Setting::new("side", Value::Choice("upper".to_owned())),
            Setting::new("slope", Value::Slope { rise: 1, run: 6 }),
        ],
        ..joint(
            1,
            "mortise-and-tenon",
            1,
            Meeting::Corner {
                meets: Member::new(APRON, Face::Top),
                receives: Member::new(LEG, Face::Right),
                end: Face::Top,
            },
        )
    }
}

/// Joint 2 of [`JOINED`].
fn lap() -> Joint {
    joint(
        2,
        "half-lap",
        3,
        Meeting::Cross {
            one: Member::new(RAIL, Face::Front),
            other: Member::new(LEG, Face::Back),
        },
    )
}

/// Joint 7 of [`JOINED`].
fn wedged() -> Joint {
    Joint {
        settings: vec![
            Setting::new(
                "shoulder offset",
                Value::Length(Length::from_nm(-3_175_000)),
            ),
            Setting::new("pins.count", Value::Count(0)),
            Setting::new("say \"when\"", Value::Toggle(false)),
            Setting::new("5", Value::Choice("a b".to_owned())),
        ],
        ..joint(
            7,
            "wedged thing/v2",
            u32::MAX,
            Meeting::Butt {
                meets: Member::new(RAIL, Face::Bottom),
                receives: Member::new(APRON, Face::Left),
            },
        )
    }
}

/// The golden document with one more part, the Apron, and no joint yet.
fn three_parts() -> Document {
    let mut document = golden_document();
    let apron = Part::of_stock(
        APRON,
        "Apron",
        &plank(&["pine"]),
        SpeciesId::new("pine"),
        LayerId::new(1),
        Placement::at(Point3::new(mm(90), Length::ZERO, mm(500))),
    );
    let add = Command::add_part(&document, apron);
    document.apply(add).unwrap();
    document
}

/// [`three_parts`] with `joints` added one by one, by commands, as the app
/// adds them.
fn joined_by(joints: impl IntoIterator<Item = Joint>) -> Document {
    let mut document = three_parts();
    for joint in joints {
        let add = Command::add_joint(&document, joint);
        document.apply(add).unwrap();
    }
    document
}

/// The document that [`joined_text`] holds.
pub(super) fn joined_document() -> Document {
    joined_by([tenon(), lap(), wedged()])
}

#[test]
fn a_document_with_joints_is_written_as_this_exact_text() {
    assert_eq!(to_text(&joined_document()), joined_text());
}

/// The text reads as the document it was written from: every joint with
/// its two members the right way round, and every setting with its kind of
/// value, in the order the file has them.
#[test]
fn the_text_with_joints_reads_as_the_document_it_was_written_from() {
    let opened = from_text(&joined_text()).unwrap();
    assert_eq!(opened, joined_document());
    assert_eq!(to_text(&opened), joined_text());

    // A few values, read off the text by eye.
    assert_eq!(opened.joints().len(), 3);
    let first = opened.joint(JointId::new(1)).unwrap();
    assert_eq!(first.kind, "mortise-and-tenon");
    assert_eq!(first.rules, 1);
    assert_eq!(first.meeting.arrangement(), Arrangement::Corner);
    assert_eq!(first.meeting.parts(), [APRON, LEG]);
    let keys: Vec<&str> = first
        .settings
        .iter()
        .map(|setting| setting.key.as_str())
        .collect();
    assert_eq!(keys, ["length", "through", "fingers", "side", "slope"]);
    // 2 1/2 in = 63,500,000 nm.
    assert_eq!(
        first.setting("length"),
        Some(&Value::Length(Length::from_nm(63_500_000)))
    );
    assert_eq!(first.setting("fingers"), Some(&Value::Count(5)));
    assert_eq!(
        first.setting("slope"),
        Some(&Value::Slope { rise: 1, run: 6 })
    );
    let last = opened.joint(JointId::new(7)).unwrap();
    assert_eq!(last.rules, 4_294_967_295);
    // -1/8 in = -3,175,000 nm.
    assert_eq!(
        last.setting("shoulder offset"),
        Some(&Value::Length(Length::from_nm(-3_175_000)))
    );
    assert_eq!(last.setting("5"), Some(&Value::Choice("a b".to_owned())));
}

// ---------------------------------------------------------------------------
// Written and read back
// ---------------------------------------------------------------------------

/// `document` written, read back and written again: the text. What is read
/// is the document, and the second writing gives the bytes of the first.
fn there_and_back(document: &Document) -> String {
    let text = to_text(document);
    let opened = match from_text(&text) {
        Ok(opened) => opened,
        Err(error) => panic!("{error}\n{text}"),
    };
    assert_eq!(&opened, document, "{text}");
    assert_eq!(to_text(&opened), text);
    text
}

/// The lines of `text` from its first `[[joint]]` on.
fn joint_lines(text: &str) -> Vec<&str> {
    let from = text
        .find("\n[[joint]]\n")
        .unwrap_or_else(|| panic!("no joint in:\n{text}"));
    text[from + 1..].lines().collect()
}

/// The lines of the file for one joint, number 4 and of the made-up kind
/// `peg`, between the Rail and the Leg with this meeting.
fn lines_for(meeting: Meeting) -> Vec<String> {
    let text = there_and_back(&joined_by([joint(4, "peg", 1, meeting)]));
    joint_lines(&text).into_iter().map(str::to_owned).collect()
}

/// Each of the five ways two parts can meet has its word, and names its
/// two members in its own order: the part that meets before the part that
/// receives, and one before the other. Only a corner has an `end`.
#[test]
fn each_of_the_five_meetings_is_saved_and_opened() {
    let rail_end = Member::new(RAIL, Face::Top);
    let rail_side = Member::new(RAIL, Face::Back);
    let leg_side = Member::new(LEG, Face::Right);
    let leg_end = Member::new(LEG, Face::Bottom);
    let start = ["[[joint]]", "id = 4", "kind = \"peg\"", "rules = 1"];
    let cases = [
        (
            Meeting::Butt {
                meets: rail_end,
                receives: leg_side,
            },
            vec![
                "meeting = \"butt\"",
                "parts = [2, 1]",
                "faces = [\"top\", \"right\"]",
            ],
        ),
        (
            Meeting::Corner {
                meets: rail_end,
                receives: leg_side,
                end: Face::Bottom,
            },
            vec![
                "meeting = \"corner\"",
                "parts = [2, 1]",
                "faces = [\"top\", \"right\"]",
                "end = \"bottom\"",
            ],
        ),
        (
            Meeting::Cross {
                one: rail_side,
                other: leg_side,
            },
            vec![
                "meeting = \"cross\"",
                "parts = [2, 1]",
                "faces = [\"back\", \"right\"]",
            ],
        ),
        (
            Meeting::Splice {
                one: rail_end,
                other: leg_end,
            },
            vec![
                "meeting = \"splice\"",
                "parts = [2, 1]",
                "faces = [\"top\", \"bottom\"]",
            ],
        ),
        (
            Meeting::EdgeToEdge {
                one: rail_side,
                other: leg_side,
            },
            vec![
                "meeting = \"edge-to-edge\"",
                "parts = [2, 1]",
                "faces = [\"back\", \"right\"]",
            ],
        ),
    ];
    let mut seen = Vec::new();
    for (meeting, rest) in cases {
        let expected: Vec<&str> = start.iter().copied().chain(rest).collect();
        assert_eq!(lines_for(meeting), expected, "{meeting:?}");
        seen.push(meeting.arrangement());
    }
    assert_eq!(seen, Arrangement::ALL, "every way of meeting was written");
}

/// Which part meets and which receives is part of the joint: the other
/// way round is another joint, another text, and reads back as the other.
/// The same holds for the two ends of a corner and for each face.
#[test]
fn the_two_members_and_their_faces_are_kept_the_right_way_round() {
    let one = Meeting::Butt {
        meets: Member::new(RAIL, Face::Top),
        receives: Member::new(LEG, Face::Right),
    };
    let other = Meeting::Butt {
        meets: Member::new(LEG, Face::Top),
        receives: Member::new(RAIL, Face::Right),
    };
    assert_eq!(
        lines_for(one)[4..],
        [
            "meeting = \"butt\"",
            "parts = [2, 1]",
            "faces = [\"top\", \"right\"]"
        ]
    );
    assert_eq!(
        lines_for(other)[4..],
        [
            "meeting = \"butt\"",
            "parts = [1, 2]",
            "faces = [\"top\", \"right\"]"
        ]
    );

    // Every face a part can meet with, against every side that can
    // receive it, at either end: 6 x 4 x 2 = 48 corners, each written with
    // its own three words and read back.
    let sides = [Face::Right, Face::Left, Face::Front, Face::Back];
    let mut corners = 0;
    for meets in Face::ALL {
        for receives in sides {
            for end in [Face::Top, Face::Bottom] {
                let lines = lines_for(Meeting::Corner {
                    meets: Member::new(RAIL, meets),
                    receives: Member::new(LEG, receives),
                    end,
                });
                assert_eq!(
                    lines[6..],
                    [
                        format!("faces = [\"{meets}\", \"{receives}\"]"),
                        format!("end = \"{end}\""),
                    ]
                );
                corners += 1;
            }
        }
    }
    assert_eq!(corners, 48);
}

/// The lines of the file's `[joint.set]` for a joint with these settings.
fn set_lines(settings: Vec<Setting>) -> Vec<String> {
    let joint = Joint {
        settings,
        ..joint(
            4,
            "peg",
            1,
            Meeting::Butt {
                meets: Member::new(RAIL, Face::Top),
                receives: Member::new(LEG, Face::Right),
            },
        )
    };
    let text = there_and_back(&joined_by([joint]));
    let lines = joint_lines(&text);
    assert_eq!(lines[7..9], ["", "[joint.set]"], "{text}");
    lines[9..].iter().map(|line| (*line).to_owned()).collect()
}

/// Each of the five kinds of value has its own form in the file, so that a
/// value says what it is without the kind of joint being known: text is a
/// length, a whole number a count, `true` or `false` a toggle, and a
/// choice and a slope are small tables.
///
/// - 2 1/2 in is 63,500,000 nm, and 12.5 mm is 12,500,000 nm, which is
///   not a whole number of 1/64 in (396,875 nm goes into it 31.49 times).
/// - 4,294,967,295 is the most a count, a rise or a run can be.
#[test]
fn each_of_the_five_kinds_of_value_is_saved_and_opened() {
    assert_eq!(
        set_lines(vec![
            Setting::new("length", Value::Length(Length::from_nm(63_500_000))),
            Setting::new("depth", Value::Length(Length::from_nm(12_500_000))),
            Setting::new("gap", Value::Length(Length::ZERO)),
            Setting::new("fingers", Value::Count(5)),
            Setting::new("none", Value::Count(0)),
            Setting::new("many", Value::Count(u32::MAX)),
            Setting::new("through", Value::Toggle(true)),
            Setting::new("pegged", Value::Toggle(false)),
            Setting::new("side", Value::Choice("upper".to_owned())),
            Setting::new("named", Value::Choice("the \"far\" one".to_owned())),
            Setting::new("slope", Value::Slope { rise: 1, run: 6 }),
            Setting::new(
                "steep",
                Value::Slope {
                    rise: u32::MAX,
                    run: 1
                }
            ),
        ]),
        [
            "length = \"2 1/2 in\"",
            "depth = \"12.5 mm\"",
            "gap = \"0 in\"",
            "fingers = 5",
            "none = 0",
            "many = 4294967295",
            "through = true",
            "pegged = false",
            "side = { choice = \"upper\" }",
            "named = { choice = \"the \\\"far\\\" one\" }",
            "slope = { rise = 1, run = 6 }",
            "steep = { rise = 4294967295, run = 1 }",
        ]
    );
}

/// Text in a setting is a length whatever it looks like: a choice whose
/// word is `2 in`, or `true`, or `5`, is a choice and reads back as one,
/// because a choice is never written as bare text.
#[test]
fn a_choice_that_looks_like_another_kind_of_value_stays_a_choice() {
    assert_eq!(
        set_lines(vec![
            Setting::new("a", Value::Choice("2 in".to_owned())),
            Setting::new("b", Value::Choice("true".to_owned())),
            Setting::new("c", Value::Choice("5".to_owned())),
            Setting::new("d", Value::Choice("{ rise = 1, run = 6 }".to_owned())),
        ]),
        [
            "a = { choice = \"2 in\" }",
            "b = { choice = \"true\" }",
            "c = { choice = \"5\" }",
            "d = { choice = \"{ rise = 1, run = 6 }\" }",
        ]
    );
}

/// A length a joint sets may be below zero, where it is an offset. Its
/// sign is written and read back.
///
/// - -1/8 in is -3,175,000 nm, and -1 1/2 in is -38,100,000 nm.
/// - One nanometre below zero is -0.000001 mm.
/// - The furthest a length may go either way is 2^36 nm =
///   68,719,476,736 nm. 2^36 has no factor of 5 or of 127, and 1/64 in is
///   396,875 nm = 5^5 x 127, so it is written in millimetres:
///   68,719.476736 mm.
#[test]
fn a_length_below_zero_is_saved_and_opened() {
    assert_eq!(MAX_SIZE.nm(), 68_719_476_736);
    assert_eq!(
        set_lines(vec![
            Setting::new("offset", Value::Length(Length::from_nm(-3_175_000))),
            Setting::new("drop", Value::Length(Length::from_nm(-38_100_000))),
            Setting::new("hair", Value::Length(Length::from_nm(-1))),
            Setting::new("far", Value::Length(Length::from_nm(-68_719_476_736))),
            Setting::new("near", Value::Length(MAX_SIZE)),
        ]),
        [
            "offset = \"-1/8 in\"",
            "drop = \"-1 1/2 in\"",
            "hair = \"-0.000001 mm\"",
            "far = \"-68719.476736 mm\"",
            "near = \"68719.476736 mm\"",
        ]
    );
}

/// A setting's key is any sound text. TOML lets a key stand bare when it
/// is made of the letters a to z and A to Z, digits, `-` and `_`. Any
/// other key is written in double quotes, with what TOML asks to be
/// escaped: a space inside, a dot (which would otherwise start a table), a
/// quote, a backslash, a sign TOML gives a meaning to, a letter with an
/// accent, and a letter from another script.
#[test]
fn a_setting_key_that_toml_wants_in_quotes_is_saved_and_opened() {
    let keys = [
        // Bare.
        ("length", "length"),
        ("shoulder-offset", "shoulder-offset"),
        ("tail_angle", "tail_angle"),
        ("Tenon2", "Tenon2"),
        ("5", "5"),
        ("-", "-"),
        ("_", "_"),
        ("true", "true"),
        ("inf", "inf"),
        ("1e3", "1e3"),
        ("2026-12-27", "2026-12-27"),
        ("choice", "choice"),
        ("set", "set"),
        // In double quotes.
        ("shoulder offset", "\"shoulder offset\""),
        ("pins.count", "\"pins.count\""),
        ("say \"when\"", "\"say \\\"when\\\"\""),
        ("back\\slash", "\"back\\\\slash\""),
        ("a=b", "\"a=b\""),
        ("#1", "\"#1\""),
        ("[x]", "\"[x]\""),
        ("{x}", "\"{x}\""),
        ("it's", "\"it's\""),
        ("1.5", "\"1.5\""),
        ("+1", "\"+1\""),
        ("a,b", "\"a,b\""),
        ("\u{e9}paulement", "\"\u{e9}paulement\""),
        ("\u{6728}", "\"\u{6728}\""),
        ("\u{1fa9a}", "\"\u{1fa9a}\""),
    ];
    let settings = keys
        .iter()
        .enumerate()
        .map(|(count, (key, _))| Setting::new(*key, Value::Count(u32::try_from(count).unwrap())))
        .collect();
    let expected: Vec<String> = keys
        .iter()
        .enumerate()
        .map(|(count, (_, written))| format!("{written} = {count}"))
        .collect();
    assert_eq!(set_lines(settings), expected);
}

/// The longest key a document takes, 200 characters, and one made only of
/// characters that need escaping, are written on one line and read back.
#[test]
fn a_long_key_and_a_key_of_quotes_are_saved_and_opened() {
    let long = "k".repeat(200);
    let quotes = "\"".repeat(200);
    let lines = set_lines(vec![
        Setting::new(long.clone(), Value::Toggle(true)),
        Setting::new(quotes, Value::Toggle(false)),
    ]);
    assert_eq!(lines[0], format!("{long} = true"));
    assert_eq!(lines[1], format!("\"{}\" = false", "\\\"".repeat(200)));
}

/// A joint of a kind this Kerf has never heard of is kept as it is: its
/// key, its rules, its meeting and every setting. This crate knows no
/// kind at all, so every joint here is such a joint, and this one has a
/// key that no kind will ever have.
#[test]
fn a_joint_of_a_kind_no_kerf_knows_is_saved_and_opened_as_it_was() {
    let unknown = Joint {
        settings: vec![
            Setting::new("warp factor", Value::Count(9)),
            Setting::new("engage", Value::Toggle(true)),
            Setting::new("heading", Value::Slope { rise: 3, run: 4 }),
            Setting::new("mode", Value::Choice("no such mode".to_owned())),
            Setting::new("reach", Value::Length(mm(-7))),
        ],
        ..joint(
            11,
            "no such joint \u{1fa9a} from Kerf 9",
            77,
            Meeting::Splice {
                one: Member::new(RAIL, Face::Top),
                other: Member::new(APRON, Face::Bottom),
            },
        )
    };
    let document = joined_by([unknown.clone()]);
    let text = there_and_back(&document);
    assert_eq!(
        joint_lines(&text),
        [
            "[[joint]]",
            "id = 11",
            "kind = \"no such joint \u{1fa9a} from Kerf 9\"",
            "rules = 77",
            "meeting = \"splice\"",
            "parts = [2, 5]",
            "faces = [\"top\", \"bottom\"]",
            "",
            "[joint.set]",
            "\"warp factor\" = 9",
            "engage = true",
            "heading = { rise = 3, run = 4 }",
            "mode = { choice = \"no such mode\" }",
            "reach = \"-7 mm\"",
        ]
    );
    assert_eq!(from_text(&text).unwrap().joints(), [unknown]);
}

/// Several joints are written in the document's order, which is not the
/// order of their numbers, and read back in it.
#[test]
fn several_joints_are_saved_and_opened_in_the_documents_order() {
    let pairs = [(RAIL, LEG), (APRON, LEG), (APRON, RAIL)];
    let joints: Vec<Joint> = [9, 3, 5]
        .into_iter()
        .zip(pairs)
        .map(|(number, (meets, receives))| {
            joint(
                number,
                "peg",
                1,
                Meeting::Butt {
                    meets: Member::new(meets, Face::Top),
                    receives: Member::new(receives, Face::Front),
                },
            )
        })
        .collect();
    let document = joined_by(joints);
    let text = there_and_back(&document);
    let numbers: Vec<&str> = joint_lines(&text)
        .into_iter()
        .filter(|line| line.starts_with("id = "))
        .collect();
    assert_eq!(numbers, ["id = 9", "id = 3", "id = 5"]);
    let read: Vec<u64> = from_text(&text)
        .unwrap()
        .joints()
        .iter()
        .map(|joint| joint.id.get())
        .collect();
    assert_eq!(read, [9, 3, 5]);
}

/// A joint's number and the numbers of its parts may be anything 64 bits
/// hold, as a part's own number may. 18,446,744,073,709,551,615 is the
/// largest.
#[test]
fn the_largest_numbers_of_a_joint_and_its_parts_are_saved_and_opened() {
    let mut contents = three_parts().contents().clone();
    contents.parts[0].id = PartId::new(u64::MAX);
    contents.joints.push(joint(
        u64::MAX,
        "peg",
        u32::MAX,
        Meeting::Butt {
            meets: Member::new(RAIL, Face::Top),
            receives: Member::new(PartId::new(u64::MAX), Face::Right),
        },
    ));
    let text = there_and_back(&Document::new(contents).unwrap());
    assert_eq!(
        joint_lines(&text)[..6],
        [
            "[[joint]]",
            "id = 18446744073709551615",
            "kind = \"peg\"",
            "rules = 4294967295",
            "meeting = \"butt\"",
            "parts = [2, 18446744073709551615]",
        ]
    );
}

/// A project with no joints has no `joint` in its file at all, and the
/// file ends with its last part.
#[test]
fn a_project_with_no_joints_is_saved_and_opened() {
    let document = three_parts();
    assert!(document.joints().is_empty());
    let text = there_and_back(&document);
    assert!(!text.contains("joint"), "{text}");
    assert!(text.ends_with("facing = [\"+x\", \"+y\"]\n"), "{text}");
    assert_eq!(
        text,
        format!("{GOLDEN}{}", &JOINED[..JOINED.find("\n[[joint]]").unwrap()])
    );
    assert_eq!(to_text(&golden_document()), GOLDEN);
}

/// Taking a joint away takes its table and its settings out of the file
/// and leaves every other line as it was. Undone, the bytes are back.
#[test]
fn removing_a_joint_takes_out_its_lines_and_no_others() {
    let mut document = joined_document();
    let undo = document
        .apply(Command::RemoveJoint(JointId::new(2)))
        .unwrap();
    let without = to_text(&document);
    let lap = "\n[[joint]]\nid = 2\nkind = \"half-lap\"\nrules = 3\nmeeting = \"cross\"\nparts = \
               [2, 1]\nfaces = [\"front\", \"back\"]\n";
    assert_eq!(joined_text().matches(lap).count(), 1);
    assert_eq!(without, joined_text().replacen(lap, "", 1));
    assert_eq!(from_text(&without).unwrap(), document);

    document.apply(undo).unwrap();
    assert_eq!(to_text(&document), joined_text());
}

/// Setting one parameter adds one line, and clearing it takes the line
/// out again: the file changes where the project changed.
#[test]
fn changing_one_setting_changes_one_line() {
    let mut document = joined_document();
    let deeper = tenon().with_setting("length", Some(Value::Length(mm(60))));
    document.apply(Command::ReplaceJoint(deeper)).unwrap();
    assert_eq!(
        to_text(&document),
        joined_text().replacen("length = \"2 1/2 in\"\n", "length = \"60 mm\"\n", 1)
    );

    let blind = tenon().with_setting("through", None);
    document.apply(Command::ReplaceJoint(blind)).unwrap();
    assert_eq!(
        to_text(&document),
        joined_text().replacen("through = true\n", "", 1)
    );
    assert_eq!(from_text(&to_text(&document)).unwrap(), document);
}

// ---------------------------------------------------------------------------
// Written by hand
// ---------------------------------------------------------------------------

/// [`joined_text`] with `from`, which it holds exactly once, replaced by
/// `to`.
pub(super) fn joined_with(from: &str, to: &str) -> String {
    let text = joined_text();
    assert_eq!(
        text.matches(from).count(),
        1,
        "{from:?} must be in the text exactly once"
    );
    text.replacen(from, to, 1)
}

/// What a person may write by hand and Kerf would write otherwise: the
/// settings inside the joint's own table, on one line or with dots, a
/// choice or a slope with dots, a length in its other spelling, a number
/// in another base, a key in quotes that did not need them. It all reads
/// as the same document and is written back in Kerf's one form.
#[test]
fn joints_written_by_hand_in_another_form_read_and_are_written_in_kerfs() {
    let settings = "\n[joint.set]\nlength = \"2 1/2 in\"\nthrough = true\nfingers = 5\nside = { \
                    choice = \"upper\" }\nslope = { rise = 1, run = 6 }\n";
    for by_hand in [
        // The table on one line, inside the joint's own.
        "set = { length = \"2 1/2 in\", through = true, fingers = 5, side = { choice = \
         \"upper\" }, slope = { rise = 1, run = 6 } }\n",
        // With dots.
        "set.length = \"2 1/2 in\"\nset.through = true\nset.fingers = 5\nset.side.choice = \
         \"upper\"\nset.slope.rise = 1\nset.slope.run = 6\n",
        // 2.5 x 25.4 = 63.5, so 63.5 mm is 2 1/2 in. 0x5 is 5. The run
        // before the rise. Keys in quotes.
        "\n[joint.set]\n\"length\" = \"63.5 mm\"\n'through' = true   # right through\nfingers = \
         0x5\nside = {choice=\"upper\"}\nslope = { run = 6, rise = 1 }\n",
        // A table for each small table.
        "\n[joint.set]\nlength = \"2.5 in\"\nthrough = true\nfingers = 5\n[joint.set.side]\n\
         choice = \"upper\"\n[joint.set.slope]\nrise = 1\nrun = 6\n",
    ] {
        let read = match from_text(&joined_with(settings, by_hand)) {
            Ok(read) => read,
            Err(error) => panic!("{error}\n{by_hand}"),
        };
        assert_eq!(read, joined_document(), "{by_hand}");
        assert_eq!(to_text(&read), joined_text(), "{by_hand}");
    }
}

/// The settings are kept in the order the file has them, not the order of
/// the alphabet, wherever in the file each is written.
#[test]
fn settings_are_read_in_the_order_the_file_has_them() {
    let settings = "\n[joint.set]\nlength = \"2 1/2 in\"\nthrough = true\nfingers = 5\nside = { \
                    choice = \"upper\" }\nslope = { rise = 1, run = 6 }\n";
    let keys_of = |by_hand: &str| -> Vec<String> {
        let read = from_text(&joined_with(settings, by_hand)).unwrap();
        read.joint(JointId::new(1))
            .unwrap()
            .settings
            .iter()
            .map(|setting| setting.key.clone())
            .collect()
    };
    assert_eq!(
        keys_of("\n[joint.set]\nzebra = 1\napple = 2\nmango = 3\n\"Apple\" = 4\n10 = 5\n9 = 6\n"),
        ["zebra", "apple", "mango", "Apple", "10", "9"]
    );
    assert_eq!(
        keys_of("set = { zebra = 1, apple = 2, mango = 3 }\n"),
        ["zebra", "apple", "mango"]
    );
    assert_eq!(
        keys_of("set.zebra = 1\nset.apple.choice = \"x\"\nset.mango = 3\n"),
        ["zebra", "apple", "mango"]
    );
    // An empty table of settings is no settings.
    assert_eq!(keys_of("\n[joint.set]\n"), Vec::<String>::new());
    assert_eq!(keys_of("set = {}\n"), Vec::<String>::new());
}

/// The joints may stand anywhere in the file: before the parts they name,
/// and as a list on one line.
#[test]
fn joints_written_before_the_parts_read_the_same() {
    let text = joined_text();
    let (before, joints) = text.split_at(text.find("\n[[joint]]").unwrap());
    let (top, tables) = before.split_at(before.find("\n[[species]]").unwrap());
    let moved = format!("{top}{joints}{tables}");
    assert_ne!(moved, text);
    let read = from_text(&moved).unwrap();
    assert_eq!(read, joined_document());
    assert_eq!(to_text(&read), text);

    let one_line = format!(
        "{top}\njoint = [{{ id = 2, kind = \"half-lap\", rules = 3, meeting = \"cross\", parts = \
         [2, 1], faces = [\"front\", \"back\"] }}]\n{tables}"
    );
    assert_eq!(from_text(&one_line).unwrap(), joined_by([lap()]));
}

// ---------------------------------------------------------------------------
// Files of format 1
// ---------------------------------------------------------------------------

/// A file of format 1 has no joints, and nothing else about it changed
/// with format 2: it opens as the same document, and saved again it is
/// the same bytes but for the number on its first line and the saw's two
/// lines, which came with format 3.
#[test]
fn a_file_of_format_1_opens_and_is_saved_in_the_newest_format() {
    let old = in_format(GOLDEN, 1);
    let opened = from_text(&old).unwrap();
    assert_eq!(opened, golden_document());
    assert!(opened.joints().is_empty());
    assert_eq!(to_text(&opened), GOLDEN);
}

/// The sample workbench that is kept in the repository, in `samples` at
/// its root: this crate's folder is two below that.
fn sample_workbench() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("samples")
        .join("workbench.kerf")
}

/// `tests/files/workbench-format-1.kerf` is the sample workbench as the
/// last Kerf of format 1 wrote it and shipped it. It opens, through the
/// step from format 1, as the document that today's sample holds with its
/// joints left aside, and from the line after `kerf = 1` on, the old file
/// is the new one's first bytes: the step changes the number and nothing
/// else.
///
/// The joints are left aside because milestone 2 gave the sample its 20
/// (`crates/kerf-cli/tests/workbench.rs`), which a file of format 1 cannot
/// hold. They are written after everything else, so all the new file adds
/// is its `[[joint]]` tables, at its end.
#[test]
fn the_kept_workbench_of_format_1_opens_as_the_sample_of_today() {
    let old_file = kept("workbench-format-1.kerf");
    let old = load(&old_file).unwrap();
    let new = load(&sample_workbench()).unwrap();
    assert!(!new.joints().is_empty(), "the sample has its joints");
    let mut unjoined = contents_of(&new);
    unjoined.joints.clear();
    let unjoined = Document::new(unjoined).unwrap();
    assert_eq!(old, unjoined);

    // A few values, read off the kept file by eye: fifteen parts in two
    // layers, cut from three kinds of stock, and no joint.
    assert_eq!(old.parts().len(), 15);
    assert_eq!(old.layers().len(), 2);
    assert_eq!(old.all_stock().len(), 3);
    assert!(old.joints().is_empty());
    assert_eq!(old.part(PartId::new(15)).unwrap().name, "Top");

    let whole = fs::read_to_string(&old_file).unwrap();
    let (notes, written) = whole.split_at(whole.find("\nkerf = ").unwrap() + 1);
    assert!(
        notes
            .lines()
            .all(|line| line.is_empty() || line.starts_with('#')),
        "only comment lines come before the `kerf` line"
    );
    let after_the_number = written
        .strip_prefix("kerf = 1\n")
        .expect("the kept file is of format 1");
    let sample = fs::read_to_string(sample_workbench()).unwrap();
    // The sample is of format 3, and holds the saw's two lines, which came
    // with format 3 and which a file of format 1 lacks.
    let without_saw = sample.replacen(DEFAULT_SAW, "", 1);
    let joints = without_saw
        .strip_prefix("kerf = 3\n")
        .expect("the sample is of format 3")
        .strip_prefix(after_the_number)
        .expect("the sample is the kept file and then its joints");
    assert!(joints.starts_with("\n[[joint]]\n"), "{joints}");
    assert_eq!(
        joints.matches("\n[[joint]]\n").count(),
        new.joints().len(),
        "nothing but the joints is added"
    );
    // Saved by this Kerf, the old project is the new sample, joints aside,
    // byte for byte.
    assert_eq!(to_text(&old), to_text(&unjoined));
    assert_eq!(format!("{}{joints}", to_text(&old)), sample);
}

/// `tests/files/workbench-format-2.kerf` is the sample workbench as the
/// last Kerf of format 2 wrote it. It opens, through the step from format
/// 2, as the document today's sample holds: the same parts, stock and
/// joints, and the saw a new project starts with, which is the sample's
/// too. From the line after `kerf = 2` on, the old file is the new sample
/// without the saw's two lines.
#[test]
fn the_kept_workbench_of_format_2_opens_as_the_sample_of_today() {
    let old_file = kept("workbench-format-2.kerf");
    let old = load(&old_file).unwrap();
    let new = load(&sample_workbench()).unwrap();
    assert_eq!(old.saw(), Saw::default());
    assert_eq!(old, new);

    // A few values, read off the kept file by eye: fifteen parts and the
    // twenty joints milestone 2 gave them, in two layers, cut from three
    // kinds of stock, none with a rough thickness.
    assert_eq!(old.parts().len(), 15);
    assert_eq!(old.joints().len(), 20);
    assert_eq!(old.layers().len(), 2);
    assert_eq!(old.all_stock().len(), 3);
    assert!(
        old.all_stock()
            .iter()
            .all(|stock| stock.rough_thickness.is_none())
    );

    let whole = fs::read_to_string(&old_file).unwrap();
    let (notes, written) = whole.split_at(whole.find("\nkerf = ").unwrap() + 1);
    assert!(
        notes
            .lines()
            .all(|line| line.is_empty() || line.starts_with('#')),
        "only comment lines come before the `kerf` line"
    );
    let after_the_number = written
        .strip_prefix("kerf = 2\n")
        .expect("the kept file is of format 2");
    let sample = fs::read_to_string(sample_workbench()).unwrap();
    assert_eq!(
        sample
            .replacen(DEFAULT_SAW, "", 1)
            .strip_prefix("kerf = 3\n"),
        Some(after_the_number)
    );
    assert_eq!(to_text(&old), sample);
}

/// What a document is made of, for a test that changes one thing.
fn contents_of(document: &Document) -> Contents {
    document.contents().clone()
}

/// Opening a file of format 1 and adding a joint gives a file of format 2
/// that holds it: the old project is carried forward, not left behind.
#[test]
fn a_project_from_format_1_takes_joints_once_it_is_open() {
    let old = in_format(GOLDEN, 1);
    let mut contents = contents_of(&from_text(&old).unwrap());
    contents.joints.push(lap());
    let document = Document::new(contents).unwrap();
    let text = there_and_back(&document);
    assert!(text.starts_with("kerf = 3\n"));
    assert_eq!(
        text,
        format!(
            "{GOLDEN}\n[[joint]]\nid = 2\nkind = \"half-lap\"\nrules = 3\nmeeting = \
             \"cross\"\nparts = [2, 1]\nfaces = [\"front\", \"back\"]\n"
        )
    );
}
