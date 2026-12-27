// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Joints that must not open, and what the user is told about each.
//!
//! The tests take the text of `joints.rs`, which holds three joints, change
//! one thing in it, and read the message. Every message that is Kerf's own
//! for a joint is written out in full here at least once, so that each has
//! been read for plain words.
//!
//! Three readers refuse, as for the rest of the file (`refused.rs`):
//!
//! - The TOML reader, for a key that a joint does not have and for a list
//!   or a number where the layout wants the other.
//! - This crate, for what a joint's table must hold: its keys, two parts,
//!   two faces by their names, an `end` for a corner and for nothing else,
//!   and settings in one of the five forms.
//! - The document, for the rest, in its own words: parts that are not
//!   there, a face that does not suit the meeting, a slope with no run.
//!   This crate adds the line of the joint, and of the setting where the
//!   fault is in one.
//!
//! Nobody refuses a kind of joint. A kind this Kerf does not know is kept.

use kerf_core::{
    Arrangement, Face, JointFault, JointId, Meeting, ModelError, ParseLengthError, PartId,
    TextFault,
};
use kerf_io::{Fault, JointRule, Place, from_text};

use super::joints::{joined_document, joined_text, joined_with};
use super::refused::{fault, in_a, message, toml_fault};

/// What a message says belongs where a joint sets a value.
const SETTING: &str = "a length in double quotes such as \"2 1/2 in\", a whole number, true or \
                       false, a choice such as { choice = \"upper\" } or a slope such as { rise \
                       = 1, run = 6 }";

/// The line numbers in the tests below are counted in the text by eye. The
/// golden text of `main.rs` is its first 49 lines, and after a blank line:
///
/// - The Apron starts on line 51.
/// - Joint 1 starts on line 61, with `kind` on 63, `rules` on 64, `meeting`
///   on 65, `parts` on 66, `faces` on 67 and `end` on 68. Its `[joint.set]`
///   is line 70, with `length` on 71, `through` on 72, `fingers` on 73,
///   `side` on 74 and `slope` on 75.
/// - Joint 2 starts on line 77, with `id` on 78, `kind` on 79, `rules` on
///   80, `meeting` on 81, `parts` on 82 and `faces` on 83.
/// - Joint 7 starts on line 85, with `id` on 86, `kind` on 87, `rules` on
///   88, `meeting` on 89, `parts` on 90 and `faces` on 91. Its
///   `[joint.set]` is line 93, and its four settings are lines 94 to 97.
///
/// They are checked against the text here, so that a change to the text
/// cannot leave the tests below reading the wrong lines.
#[test]
fn the_lines_of_the_text_with_joints_are_where_the_tests_say() {
    let text = joined_text();
    let lines: Vec<&str> = text.lines().collect();
    // Line n of the file is at place n - 1 of the list.
    let line = |number: usize| lines[number - 1];
    assert_eq!(line(49), "turns = [{ about = \"z\", degrees = \"22.5\" }]");
    assert_eq!(line(51), "[[part]]");
    assert_eq!(line(61), "[[joint]]");
    assert_eq!(line(63), "kind = \"mortise-and-tenon\"");
    assert_eq!(line(64), "rules = 1");
    assert_eq!(line(65), "meeting = \"corner\"");
    assert_eq!(line(66), "parts = [5, 1]");
    assert_eq!(line(67), "faces = [\"top\", \"right\"]");
    assert_eq!(line(68), "end = \"top\"");
    assert_eq!(line(70), "[joint.set]");
    assert_eq!(line(71), "length = \"2 1/2 in\"");
    assert_eq!(line(72), "through = true");
    assert_eq!(line(73), "fingers = 5");
    assert_eq!(line(74), "side = { choice = \"upper\" }");
    assert_eq!(line(75), "slope = { rise = 1, run = 6 }");
    assert_eq!(line(77), "[[joint]]");
    assert_eq!(line(78), "id = 2");
    assert_eq!(line(79), "kind = \"half-lap\"");
    assert_eq!(line(80), "rules = 3");
    assert_eq!(line(81), "meeting = \"cross\"");
    assert_eq!(line(82), "parts = [2, 1]");
    assert_eq!(line(83), "faces = [\"front\", \"back\"]");
    assert_eq!(line(85), "[[joint]]");
    assert_eq!(line(86), "id = 7");
    assert_eq!(line(87), "kind = \"wedged thing/v2\"");
    assert_eq!(line(88), "rules = 4294967295");
    assert_eq!(line(89), "meeting = \"butt\"");
    assert_eq!(line(90), "parts = [2, 5]");
    assert_eq!(line(91), "faces = [\"bottom\", \"left\"]");
    assert_eq!(line(93), "[joint.set]");
    assert_eq!(line(94), "\"shoulder offset\" = \"-1/8 in\"");
    assert_eq!(line(97), "5 = { choice = \"a b\" }");
    assert_eq!(lines.len(), 97);
}

// ---------------------------------------------------------------------------
// A file of the wrong format
// ---------------------------------------------------------------------------

/// Joints came with format 2. No Kerf wrote a file of format 1 with a
/// joint in it, so a file that says `kerf = 1` and holds one was put
/// together by hand or by a merge. It is refused, with the line the joint
/// is on, and is not opened as if it had said `kerf = 2`.
#[test]
fn a_file_of_format_1_that_holds_a_joint_is_refused() {
    let old = joined_with("kerf = 2\n", "kerf = 1\n");
    assert_eq!(fault(&old), Fault::JointInFormat1 { line: 61 });
    assert_eq!(
        message(&old),
        "cannot open the project: line 61: the file says `kerf = 1`, and it holds a joint: \
         joints came with format 2, so a file with joints starts with `kerf = 2`"
    );

    // However the joint is written, and before anything is said about what
    // is in it: the second and third are no joint this Kerf could read.
    let start = "kerf = 1\nunits = \"millimetres\"\ndefault_species = \"pine\"\n";
    for (rest, line) in [
        ("\n[[joint]]\nid = 1\n", 5),
        ("joint = []\n", 4),
        ("joint = 5\n", 4),
        ("\n\n[joint.set]\nlength = \"2 in\"\n", 6),
    ] {
        assert_eq!(
            fault(&format!("{start}{rest}")),
            Fault::JointInFormat1 { line },
            "{rest:?}"
        );
    }

    // The same text under its own number opens.
    assert_eq!(from_text(&joined_text()).unwrap(), joined_document());
}

/// A file numbered 3 is from a newer Kerf, joints or no joints, and is
/// refused for that and for nothing in it.
#[test]
fn a_file_of_format_3_is_refused_as_newer_whatever_its_joints() {
    let newer = joined_with("kerf = 2\n", "kerf = 3\n");
    assert_eq!(
        fault(&newer),
        Fault::Newer {
            found: "3".to_owned()
        }
    );
    assert_eq!(
        message(&newer),
        "cannot open the project: a newer Kerf wrote this file: it says `kerf = 3`, and this \
         Kerf reads project files up to `kerf = 2`. Open it with a newer Kerf"
    );
}

// ---------------------------------------------------------------------------
// What a joint's table must hold
// ---------------------------------------------------------------------------

#[test]
fn a_key_a_joint_must_have_is_named_when_it_is_missing() {
    // Joint 7 starts on line 85.
    for (line, key) in [
        ("id = 7\n", "id"),
        ("kind = \"wedged thing/v2\"\n", "kind"),
        ("rules = 4294967295\n", "rules"),
        ("meeting = \"butt\"\n", "meeting"),
        ("parts = [2, 5]\n", "parts"),
        ("faces = [\"bottom\", \"left\"]\n", "faces"),
    ] {
        let text = joined_with(line, "");
        assert_eq!(
            fault(&text),
            Fault::Missing {
                place: in_a("joint", 85, key),
            }
        );
        assert_eq!(
            message(&text),
            format!("cannot open the project: line 85: this [[joint]] has no `{key}`")
        );
    }
}

/// A corner says which end of the part that receives is at the joint. A
/// joint that says its parts meet at a corner and names no end is refused,
/// with the reason: `end` is a key most joints do not have.
#[test]
fn a_corner_with_no_end_is_refused() {
    // Joint 1 starts on line 61.
    let no_end = joined_with("end = \"top\"\n", "");
    assert_eq!(
        fault(&no_end),
        Fault::CornerWithoutEnd {
            place: in_a("joint", 61, "end"),
        }
    );
    assert_eq!(
        message(&no_end),
        "cannot open the project: line 61: this [[joint]] has no `end`: its `meeting` is \
         \"corner\", and a corner says which end of its second part is at the joint, \"top\" or \
         \"bottom\""
    );
    // Joint 2, which starts on line 77, made a corner by its word alone.
    assert_eq!(
        fault(&joined_with(
            "meeting = \"cross\"\n",
            "meeting = \"corner\"\n"
        )),
        Fault::CornerWithoutEnd {
            place: in_a("joint", 77, "end"),
        }
    );
}

/// Only a corner has an `end`. On a joint of any other meeting the key is
/// refused, and is not dropped without a word: the next save would lose
/// it, and whoever wrote it meant something by it.
#[test]
fn an_end_on_a_joint_that_is_not_a_corner_is_refused() {
    // Joint 1's `end` is on line 68.
    let butt = joined_with("meeting = \"corner\"\n", "meeting = \"butt\"\n");
    assert_eq!(
        fault(&butt),
        Fault::EndWithoutCorner {
            place: in_a("joint", 68, "end"),
            meeting: Arrangement::Butt,
        }
    );
    assert_eq!(
        message(&butt),
        "cannot open the project: line 68: `end` of a [[joint]] is written, and this joint's \
         `meeting` is \"butt\": only a \"corner\" has an `end`"
    );
    for meeting in [
        Arrangement::Butt,
        Arrangement::Cross,
        Arrangement::Splice,
        Arrangement::EdgeToEdge,
    ] {
        let text = joined_with(
            "meeting = \"corner\"\n",
            &format!("meeting = \"{meeting}\"\n"),
        );
        assert_eq!(
            fault(&text),
            Fault::EndWithoutCorner {
                place: in_a("joint", 68, "end"),
                meeting,
            }
        );
    }
    // An `end` added to joint 2, after its `faces` on line 83.
    assert_eq!(
        message(&joined_with(
            "faces = [\"front\", \"back\"]\n",
            "faces = [\"front\", \"back\"]\nend = \"bottom\"\n"
        )),
        "cannot open the project: line 84: `end` of a [[joint]] is written, and this joint's \
         `meeting` is \"cross\": only a \"corner\" has an `end`"
    );
}

#[test]
fn a_meeting_kerf_does_not_know_is_refused_with_the_words_it_takes() {
    let tee = joined_with("meeting = \"cross\"\n", "meeting = \"tee\"\n");
    assert_eq!(
        fault(&tee),
        Fault::NotOneOf {
            place: in_a("joint", 81, "meeting"),
            found: "tee".to_owned(),
            allowed: &["butt", "corner", "cross", "splice", "edge-to-edge"],
        }
    );
    assert_eq!(
        message(&tee),
        "cannot open the project: line 81: `meeting` of a [[joint]] is \"tee\", which Kerf does \
         not know: write \"butt\", \"corner\", \"cross\", \"splice\" or \"edge-to-edge\""
    );
    // A word is taken as it is written: no capitals, no other spelling.
    for word in [
        "Cross",
        "edge to edge",
        "edge_to_edge",
        "panel-in-frame",
        "",
    ] {
        let text = joined_with("meeting = \"cross\"\n", &format!("meeting = \"{word}\"\n"));
        assert!(
            matches!(fault(&text), Fault::NotOneOf { .. }),
            "{word:?}: {}",
            message(&text)
        );
    }
}

#[test]
fn a_face_kerf_does_not_know_is_refused_with_the_words_it_takes() {
    let faces: &[&str] = &["right", "left", "front", "back", "top", "bottom"];
    let rear = joined_with(
        "faces = [\"front\", \"back\"]\n",
        "faces = [\"front\", \"rear\"]\n",
    );
    assert_eq!(
        fault(&rear),
        Fault::NotOneOf {
            place: in_a("joint", 83, "faces"),
            found: "rear".to_owned(),
            allowed: faces,
        }
    );
    assert_eq!(
        message(&rear),
        "cannot open the project: line 83: `faces` of a [[joint]] is \"rear\", which Kerf does \
         not know: write \"right\", \"left\", \"front\", \"back\", \"top\" or \"bottom\""
    );
    // The first of the two as well, and a direction is not a face.
    for written in [
        "[\"Front\", \"back\"]",
        "[\"+x\", \"back\"]",
        "[\"\", \"back\"]",
    ] {
        let text = joined_with(
            "faces = [\"front\", \"back\"]\n",
            &format!("faces = {written}\n"),
        );
        assert!(
            matches!(fault(&text), Fault::NotOneOf { .. }),
            "{written}: {}",
            message(&text)
        );
    }
    // The end of a corner is a face by the same names, and a corner is at
    // one of a part's two ends. So a word that is no face is answered with
    // those two, which are the two that can stand there.
    let up = joined_with("end = \"top\"\n", "end = \"up\"\n");
    assert_eq!(
        fault(&up),
        Fault::NotOneOf {
            place: in_a("joint", 68, "end"),
            found: "up".to_owned(),
            allowed: &["top", "bottom"],
        }
    );
    assert_eq!(
        message(&up),
        "cannot open the project: line 68: `end` of a [[joint]] is \"up\", which Kerf does not \
         know: write \"top\" or \"bottom\""
    );
    // A side is a face, so it reads, and it is the document that refuses
    // it as the end of a corner
    // (`a_joint_that_breaks_a_rule_of_the_document_is_refused_with_that_rule`).
    assert_eq!(
        joint_rule(&joined_with("end = \"top\"\n", "end = \"left\"\n")).rule,
        ModelError::BadJoint {
            joint: JointId::new(1),
            fault: JointFault::WrongFace,
        }
    );
    // The other end reads.
    let bottom = from_text(&joined_with("end = \"top\"\n", "end = \"bottom\"\n")).unwrap();
    assert!(matches!(
        bottom.joint(JointId::new(1)).unwrap().meeting,
        Meeting::Corner {
            end: Face::Bottom,
            ..
        }
    ));
}

/// A joint is between two parts, each with one face.
#[test]
fn a_joint_takes_two_parts_and_two_faces() {
    let one = joined_with("parts = [2, 1]\n", "parts = [2]\n");
    assert_eq!(
        fault(&one),
        Fault::WrongCount {
            place: in_a("joint", 82, "parts"),
            things: "parts",
            found: 1,
            wanted: 2,
        }
    );
    assert_eq!(
        message(&one),
        "cannot open the project: line 82: `parts` of a [[joint]] holds 1 parts, and it takes 2"
    );
    assert_eq!(
        message(&joined_with("parts = [2, 1]\n", "parts = [2, 1, 5]\n")),
        "cannot open the project: line 82: `parts` of a [[joint]] holds 3 parts, and it takes 2"
    );
    assert_eq!(
        fault(&joined_with("parts = [2, 1]\n", "parts = []\n")),
        Fault::WrongCount {
            place: in_a("joint", 82, "parts"),
            things: "parts",
            found: 0,
            wanted: 2,
        }
    );

    let three = joined_with(
        "faces = [\"front\", \"back\"]\n",
        "faces = [\"front\", \"back\", \"top\"]\n",
    );
    assert_eq!(
        fault(&three),
        Fault::WrongCount {
            place: in_a("joint", 83, "faces"),
            things: "faces",
            found: 3,
            wanted: 2,
        }
    );
    assert_eq!(
        message(&three),
        "cannot open the project: line 83: `faces` of a [[joint]] holds 3 faces, and it takes 2"
    );
    assert_eq!(
        fault(&joined_with(
            "faces = [\"front\", \"back\"]\n",
            "faces = [\"front\"]\n"
        )),
        Fault::WrongCount {
            place: in_a("joint", 83, "faces"),
            things: "faces",
            found: 1,
            wanted: 2,
        }
    );
}

#[test]
fn a_value_of_the_wrong_kind_in_a_joint_is_named_in_plain_words() {
    assert_eq!(
        message(&joined_with("kind = \"half-lap\"\n", "kind = 5\n")),
        "cannot open the project: line 79: `kind` of a [[joint]] is the number 5, where text in \
         double quotes belongs"
    );
    assert_eq!(
        message(&joined_with("meeting = \"cross\"\n", "meeting = 3\n")),
        "cannot open the project: line 81: `meeting` of a [[joint]] is the number 3, where a \
         word in double quotes belongs"
    );
    assert_eq!(
        message(&joined_with(
            "faces = [\"front\", \"back\"]\n",
            "faces = \"front\"\n"
        )),
        "cannot open the project: line 83: `faces` of a [[joint]] is the text \"front\", where \
         a list of two faces in double quotes belongs"
    );
    assert_eq!(
        message(&joined_with(
            "faces = [\"front\", \"back\"]\n",
            "faces = [1, 2]\n"
        )),
        "cannot open the project: line 83: `faces` of a [[joint]] is a list that holds the \
         number 1, where a list of two faces in double quotes belongs"
    );
    assert_eq!(
        message(&joined_with("end = \"top\"\n", "end = true\n")),
        "cannot open the project: line 68: `end` of a [[joint]] is true, where a word in double \
         quotes belongs"
    );
}

/// Where the layout wants a whole number, a list of them or a table, the
/// TOML reader's own words are passed on with the line, as for a part.
#[test]
fn a_number_or_a_list_of_the_wrong_kind_in_a_joint_is_refused_with_its_line() {
    let cases = [
        (joined_with("id = 7\n", "id = \"seven\"\n"), 86),
        (joined_with("id = 7\n", "id = 7.5\n"), 86),
        (joined_with("parts = [2, 1]\n", "parts = 2\n"), 82),
        (
            joined_with("parts = [2, 1]\n", "parts = [\"2\", \"1\"]\n"),
            82,
        ),
        (joined_with("parts = [2, 1]\n", "parts = [2, 1.0]\n"), 82),
        // A joint's settings are a table.
        (joined_with("rules = 3\n", "rules = 3\nset = 5\n"), 81),
        (
            joined_with("rules = 3\n", "rules = 3\nset = [\"length\"]\n"),
            81,
        ),
        // A second table of joints, after the list of them: TOML itself
        // refuses a name used for both.
        (joined_with("[[joint]]\nid = 2\n", "[joint]\nid = 2\n"), 77),
    ];
    for (text, expected_line) in cases {
        let (line, message) = toml_fault(&text);
        assert_eq!(line, expected_line, "{message}");
    }
    assert_eq!(
        message(&joined_with("id = 7\n", "id = \"seven\"\n")),
        "cannot open the project: line 86, column 6: invalid type: string \"seven\", expected a \
         whole number, 0 or more"
    );
    assert_eq!(
        message(&joined_with("rules = 3\n", "rules = 3\nset = 5\n")),
        "cannot open the project: line 81, column 7: invalid type: integer `5`, expected a \
         table of settings"
    );
    assert_eq!(
        toml_fault(&joined_with("parts = [2, 1]\n", "parts = [2, -1]\n")).0,
        82
    );
}

/// What a message says belongs where the number of a joint's rules is.
const RULES: &str = "a whole number from 1 to 4294967295";

/// The number of a kind's rules starts at 1, and is at most 4,294,967,295:
/// 2^32 - 1. One more does not fit, and no Kerf wrote rules 0: a kind's
/// first rules are numbered 1 (ADR 0012). So 0 is refused, and is not read
/// as whatever rules the kind has now.
#[test]
fn rules_outside_1_to_what_a_count_holds_are_refused() {
    let past = joined_with("rules = 4294967295\n", "rules = 4294967296\n");
    assert_eq!(
        fault(&past),
        Fault::BadRules {
            place: in_a("joint", 88, "rules"),
            found: "4294967296".to_owned(),
        }
    );
    assert_eq!(
        message(&past),
        "cannot open the project: line 88: `rules` of a [[joint]] is 4294967296, and a joint's \
         rules are numbered with a whole number from 1 to 4294967295"
    );
    let none = joined_with("rules = 3\n", "rules = 0\n");
    assert_eq!(
        fault(&none),
        Fault::BadRules {
            place: in_a("joint", 80, "rules"),
            found: "0".to_owned(),
        }
    );
    assert_eq!(
        message(&none),
        "cannot open the project: line 80: `rules` of a [[joint]] is 0, and a joint's rules are \
         numbered with a whole number from 1 to 4294967295"
    );
    // Below zero, the largest number 64 bits hold, which a part's number
    // may be, and numbers past what any number type holds.
    let fifty_nines = "9".repeat(50);
    for number in [
        "-3",
        "-9223372036854775809",
        "18446744073709551615",
        "18446744073709551616",
        fifty_nines.as_str(),
    ] {
        assert_eq!(
            fault(&joined_with(
                "rules = 4294967295\n",
                &format!("rules = {number}\n")
            )),
            Fault::BadRules {
                place: in_a("joint", 88, "rules"),
                found: number.to_owned(),
            },
            "{number}"
        );
    }
    // The first rules and the last read.
    for (number, rules) in [("1", 1), ("4294967295", u32::MAX)] {
        let read = from_text(&joined_with("rules = 3\n", &format!("rules = {number}\n"))).unwrap();
        assert_eq!(read.joint(JointId::new(2)).unwrap().rules, rules);
    }
    // A number of the wrong kind is named in plain words.
    for (written, found) in [
        ("\"three\"", "the text \"three\""),
        ("true", "true"),
        ("3.0", "the number 3.0"),
    ] {
        assert_eq!(
            fault(&joined_with("rules = 3\n", &format!("rules = {written}\n"))),
            Fault::WrongKind {
                place: in_a("joint", 80, "rules"),
                found: found.to_owned(),
                wanted: RULES,
            },
            "{written}"
        );
    }
    assert_eq!(
        message(&joined_with("rules = 3\n", "rules = \"three\"\n")),
        "cannot open the project: line 80: `rules` of a [[joint]] is the text \"three\", where a \
         whole number from 1 to 4294967295 belongs"
    );
}

/// The joints are a list of tables, one `[[joint]]` each. A single
/// `[joint]`, or a `[joint.set]` with no `[[joint]]` before it, makes them
/// one table instead. That is refused in Kerf's words, with the line and
/// with what to write.
#[test]
fn joints_written_as_one_table_are_refused_with_what_to_write() {
    let joint = "\n[[joint]]\nid = 1\nkind = \"half-lap\"\nrules = 1\nmeeting = \"cross\"\nparts = \
                 [2, 1]\nfaces = [\"front\", \"back\"]\n";
    // The golden text is 49 lines, so the table after a blank line is on
    // line 51.
    let single = format!("{}{}", super::GOLDEN, joint.replace("[[joint]]", "[joint]"));
    assert_eq!(
        fault(&single),
        Fault::NotAList {
            line: 51,
            list: "joint",
            found: "a single table",
        }
    );
    assert_eq!(
        message(&single),
        "cannot open the project: line 51: `joint` is a single table, and a project's joints are \
         a list of tables: write [[joint]] for each joint, and its [joint.set] after it"
    );
    let set_alone = format!("{}\n[joint.set]\nlength = \"2 in\"\n", super::GOLDEN);
    assert_eq!(
        fault(&set_alone),
        Fault::NotAList {
            line: 51,
            list: "joint",
            found: "a single table",
        }
    );
    // A value of another kind, where the list belongs.
    let five = super::GOLDEN.replace(
        "default_species = \"pine\"\n",
        "default_species = \"pine\"\njoint = 5\n",
    );
    assert_eq!(
        message(&five),
        "cannot open the project: line 4: `joint` is a whole number, and a project's joints are a \
         list of tables: write [[joint]] for each joint, and its [joint.set] after it"
    );
    // The same text as a list opens.
    assert!(from_text(&format!("{}{joint}", super::GOLDEN)).is_ok());
}

/// A misspelt key is refused, not skipped, in a joint as in every other
/// table. The table of settings is the one place where any key is taken:
/// those keys are the kind of joint's, not Kerf's.
#[test]
fn a_key_a_joint_does_not_have_is_refused() {
    let glue = joined_with("rules = 3\n", "rules = 3\nglue = true\n");
    assert_eq!(
        message(&glue),
        "cannot open the project: line 81, column 1: unknown field `glue`, expected one of \
         `id`, `kind`, `rules`, `meeting`, `parts`, `faces`, `end`, `set`"
    );
    // A setting written into the joint's own table is such a key.
    let (line, said) = toml_fault(&joined_with(
        "rules = 3\n",
        "rules = 3\nlength = \"2 in\"\n",
    ));
    assert_eq!(line, 81);
    assert!(said.starts_with("unknown field `length`, "), "{said}");
    // In the table of settings the same key is a setting, of a count.
    let set = from_text(&joined_with("fingers = 5\n", "fingers = 5\nglue = 1\n")).unwrap();
    assert_eq!(
        set.joint(JointId::new(1)).unwrap().setting("glue"),
        Some(&kerf_core::Value::Count(1))
    );
}

// ---------------------------------------------------------------------------
// What a joint sets
// ---------------------------------------------------------------------------

/// A value says what it is by its form, and there are five forms. Anything
/// else is refused, with the five written out. `fingers` is on line 73.
#[test]
fn a_setting_of_no_known_form_is_refused_with_the_forms_there_are() {
    let half = joined_with("fingers = 5\n", "fingers = 2.5\n");
    assert_eq!(
        fault(&half),
        Fault::WrongKind {
            place: in_a("joint", 73, "set.fingers"),
            found: "the number 2.5".to_owned(),
            wanted: SETTING,
        }
    );
    assert_eq!(
        message(&half),
        "cannot open the project: line 73: `set.fingers` of a [[joint]] is the number 2.5, \
         where a length in double quotes such as \"2 1/2 in\", a whole number, true or false, a \
         choice such as { choice = \"upper\" } or a slope such as { rise = 1, run = 6 } belongs"
    );
    for (written, found) in [
        ("2026-12-27", "the date or time 2026-12-27"),
        ("[5]", "a list"),
        ("[]", "a list"),
        ("inf", "the number inf"),
        // A small table is a choice or a slope, and nothing near either.
        ("{}", "a table that is neither a choice nor a slope"),
        (
            "{ chioce = \"upper\" }",
            "a table that is neither a choice nor a slope",
        ),
        (
            "{ choice = \"upper\", rise = 1 }",
            "a table that is neither a choice nor a slope",
        ),
        (
            "{ choice = \"upper\", other = \"lower\" }",
            "a table that is neither a choice nor a slope",
        ),
        (
            "{ rise = 1 }",
            "a table that is neither a choice nor a slope",
        ),
        (
            "{ run = 6 }",
            "a table that is neither a choice nor a slope",
        ),
        (
            "{ rise = 1, run = 6, pitch = 2 }",
            "a table that is neither a choice nor a slope",
        ),
        (
            "{ about = \"z\", degrees = \"9.5\" }",
            "a table that is neither a choice nor a slope",
        ),
    ] {
        assert_eq!(
            fault(&joined_with(
                "fingers = 5\n",
                &format!("fingers = {written}\n")
            )),
            Fault::WrongKind {
                place: in_a("joint", 73, "set.fingers"),
                found: found.to_owned(),
                wanted: SETTING,
            },
            "{written}"
        );
    }
    assert_eq!(
        message(&joined_with("fingers = 5\n", "fingers = { rise = 1 }\n")),
        "cannot open the project: line 73: `set.fingers` of a [[joint]] is a table that is \
         neither a choice nor a slope, where a length in double quotes such as \"2 1/2 in\", a \
         whole number, true or false, a choice such as { choice = \"upper\" } or a slope such \
         as { rise = 1, run = 6 } belongs"
    );
}

/// What is inside a choice or a slope is named with a dot, as the key of
/// any small table is. `side` is on line 74 and `slope` on line 75.
#[test]
fn what_is_inside_a_choice_or_a_slope_is_of_its_kind() {
    let number = joined_with("side = { choice = \"upper\" }\n", "side = { choice = 5 }\n");
    assert_eq!(
        fault(&number),
        Fault::WrongKind {
            place: in_a("joint", 74, "set.side.choice"),
            found: "the number 5".to_owned(),
            wanted: "text in double quotes",
        }
    );
    assert_eq!(
        message(&number),
        "cannot open the project: line 74: `set.side.choice` of a [[joint]] is the number 5, \
         where text in double quotes belongs"
    );

    let text = joined_with(
        "slope = { rise = 1, run = 6 }\n",
        "slope = { rise = \"1\", run = 6 }\n",
    );
    assert_eq!(
        fault(&text),
        Fault::WrongKind {
            place: in_a("joint", 75, "set.slope.rise"),
            found: "the text \"1\"".to_owned(),
            wanted: "a whole number",
        }
    );
    assert_eq!(
        message(&text),
        "cannot open the project: line 75: `set.slope.rise` of a [[joint]] is the text \"1\", \
         where a whole number belongs"
    );
    assert_eq!(
        fault(&joined_with(
            "slope = { rise = 1, run = 6 }\n",
            "slope = { rise = 1, run = 6.0 }\n"
        )),
        Fault::WrongKind {
            place: in_a("joint", 75, "set.slope.run"),
            found: "the number 6.0".to_owned(),
            wanted: "a whole number",
        }
    );
}

/// A count, a rise and a run are whole numbers from 0 to 4,294,967,295,
/// which is 2^32 - 1. A number outside that does not fit and is refused:
/// it is not cut down to the nearest that does.
#[test]
fn a_count_that_does_not_fit_is_refused() {
    let past = joined_with("fingers = 5\n", "fingers = 4294967296\n");
    assert_eq!(
        fault(&past),
        Fault::BadCount {
            place: in_a("joint", 73, "set.fingers"),
            found: "4294967296".to_owned(),
        }
    );
    assert_eq!(
        message(&past),
        "cannot open the project: line 73: `set.fingers` of a [[joint]] is 4294967296, and a \
         count here is a whole number from 0 to 4294967295"
    );
    let below = joined_with("fingers = 5\n", "fingers = -1\n");
    assert_eq!(
        fault(&below),
        Fault::BadCount {
            place: in_a("joint", 73, "set.fingers"),
            found: "-1".to_owned(),
        }
    );
    assert_eq!(
        message(&below),
        "cannot open the project: line 73: `set.fingers` of a [[joint]] is -1, and a count here \
         is a whole number from 0 to 4294967295"
    );
    // The largest and the smallest numbers a TOML file is promised to hold:
    // 2^63 - 1 and -2^63.
    for number in ["9223372036854775807", "-9223372036854775808"] {
        assert_eq!(
            fault(&joined_with(
                "fingers = 5\n",
                &format!("fingers = {number}\n")
            )),
            Fault::BadCount {
                place: in_a("joint", 73, "set.fingers"),
                found: number.to_owned(),
            }
        );
    }
    // The largest that does fit, and nothing, are counts.
    for (number, count) in [("4294967295", u32::MAX), ("0", 0), ("+7", 7), ("0b101", 5)] {
        let read = from_text(&joined_with(
            "fingers = 5\n",
            &format!("fingers = {number}\n"),
        ))
        .unwrap();
        assert_eq!(
            read.joint(JointId::new(1)).unwrap().setting("fingers"),
            Some(&kerf_core::Value::Count(count)),
            "{number}"
        );
    }

    // The rise and the run of a slope, each named by its own key.
    let run = joined_with(
        "slope = { rise = 1, run = 6 }\n",
        "slope = { rise = 1, run = -6 }\n",
    );
    assert_eq!(
        fault(&run),
        Fault::BadCount {
            place: in_a("joint", 75, "set.slope.run"),
            found: "-6".to_owned(),
        }
    );
    assert_eq!(
        message(&run),
        "cannot open the project: line 75: `set.slope.run` of a [[joint]] is -6, and a count \
         here is a whole number from 0 to 4294967295"
    );
    assert_eq!(
        fault(&joined_with(
            "slope = { rise = 1, run = 6 }\n",
            "slope = { rise = 4294967296, run = 6 }\n"
        )),
        Fault::BadCount {
            place: in_a("joint", 75, "set.slope.rise"),
            found: "4294967296".to_owned(),
        }
    );
}

/// Numbers with more digits than a number type holds: each is refused in
/// Kerf's words, with the line and the range a number there takes, and none
/// is a panic. The TOML reader's own words for these ("u64 value was too
/// large", "integer number overflowed") say nothing of what to write.
#[test]
fn very_long_numbers_in_a_joint_are_refused_with_their_range() {
    let fifty_nines = "9".repeat(50);
    // One past what 64 bits hold with a sign, one past what they hold
    // without, far past both, and one below what they hold with a sign.
    for number in [
        "9223372036854775808",
        "18446744073709551616",
        fifty_nines.as_str(),
        "-9223372036854775809",
    ] {
        // A count a joint sets, and a rise of a slope.
        assert_eq!(
            fault(&joined_with(
                "fingers = 5\n",
                &format!("fingers = {number}\n")
            )),
            Fault::BadCount {
                place: in_a("joint", 73, "set.fingers"),
                found: number.to_owned(),
            },
            "{number}"
        );
        assert_eq!(
            fault(&joined_with(
                "slope = { rise = 1, run = 6 }\n",
                &format!("slope = {{ rise = {number}, run = 6 }}\n"),
            )),
            Fault::BadCount {
                place: in_a("joint", 75, "set.slope.rise"),
                found: number.to_owned(),
            },
            "{number}"
        );
        // The number of a joint or of a part may be anything 64 bits hold,
        // so the first of the four reads: as a joint's number it is one
        // nobody else has, and as a part's it is one no part has.
        let as_id = joined_with("id = 7\n", &format!("id = {number}\n"));
        let as_part = joined_with("parts = [2, 1]\n", &format!("parts = [2, {number}]\n"));
        if number == "9223372036854775808" {
            assert_eq!(
                from_text(&as_id).unwrap().joints()[2].id,
                JointId::new(9_223_372_036_854_775_808)
            );
            assert_eq!(
                joint_rule(&as_part).rule,
                ModelError::NoSuchPart(PartId::new(9_223_372_036_854_775_808))
            );
        } else {
            assert_eq!(
                fault(&as_id),
                Fault::BadNumber {
                    place: in_a("joint", 86, "id"),
                    found: number.to_owned(),
                },
                "{number}"
            );
            assert_eq!(
                fault(&as_part),
                Fault::BadNumber {
                    place: in_a("joint", 82, "parts"),
                    found: number.to_owned(),
                },
                "{number}"
            );
        }
    }
    assert_eq!(
        message(&joined_with(
            "fingers = 5\n",
            "fingers = 18446744073709551616\n"
        )),
        "cannot open the project: line 73: `set.fingers` of a [[joint]] is 18446744073709551616, \
         and a count here is a whole number from 0 to 4294967295"
    );
    assert_eq!(
        message(&joined_with(
            "parts = [2, 1]\n",
            "parts = [2, 18446744073709551616]\n"
        )),
        "cannot open the project: line 82: `parts` of a [[joint]] is 18446744073709551616, and a \
         number here is a whole number from 0 to 18446744073709551615"
    );
}

/// Text in a setting is a length, in the exact form lengths have anywhere
/// in the file. Text that is not one is refused with the length reader's
/// reason. Whoever wrote it may have meant a choice, which looks like text
/// and is written as a small table, so the message says how.
#[test]
fn text_in_a_setting_that_is_not_a_length_is_refused_with_the_reason() {
    let upper = joined_with("side = { choice = \"upper\" }\n", "side = \"upper\"\n");
    assert_eq!(
        fault(&upper),
        Fault::SettingNotALength {
            place: in_a("joint", 74, "set.side"),
            error: ParseLengthError::MissingUnit("upper".to_owned()),
        }
    );
    assert_eq!(
        message(&upper),
        "cannot open the project: line 74: `set.side` of a [[joint]] is not a length: \"upper\" \
         has no unit: write a number, one space, then \"in\" or \"mm\". Text in a setting is a \
         length, and a choice is written as a small table such as { choice = \"upper\" }"
    );

    let wrong = |written: &str, error: ParseLengthError| {
        assert_eq!(
            fault(&joined_with(
                "length = \"2 1/2 in\"\n",
                &format!("length = \"{written}\"\n")
            )),
            Fault::SettingNotALength {
                place: in_a("joint", 71, "set.length"),
                error,
            },
            "{written:?}"
        );
    };
    wrong("2 1/2", ParseLengthError::MissingUnit("2 1/2".to_owned()));
    wrong("60mm", ParseLengthError::MissingUnit("60mm".to_owned()));
    wrong("3 m", ParseLengthError::UnknownUnit("3 m".to_owned()));
    // 1/3 in is 25,400,000 / 3 nm: between two nanometres.
    wrong(
        "1/3 in",
        ParseLengthError::NotWholeNanometres("1/3 in".to_owned()),
    );
    wrong(
        "99999999999999999999 mm",
        ParseLengthError::TooLarge("99999999999999999999 mm".to_owned()),
    );
    for written in [
        "", " 2 in", "2 in ", "+2 in", "--2 in", "- 2 in", "true", "5",
    ] {
        let text = joined_with(
            "length = \"2 1/2 in\"\n",
            &format!("length = \"{written}\"\n"),
        );
        assert!(
            matches!(fault(&text), Fault::SettingNotALength { .. }),
            "{written:?}: {}",
            message(&text)
        );
    }

    // A page of digits is not shown back whole: 60 characters and a mark
    // that there was more.
    let page = format!("{} mm", "1".repeat(5000));
    assert_eq!(
        fault(&joined_with(
            "length = \"2 1/2 in\"\n",
            &format!("length = \"{page}\"\n")
        )),
        Fault::SettingNotALength {
            place: in_a("joint", 71, "set.length"),
            error: ParseLengthError::BadNumber(format!("{}\u{2026}", "1".repeat(60))),
        }
    );
}

/// A setting is named in a message as the file writes its key: in double
/// quotes where TOML wants them. A key of any length is cut short.
#[test]
fn a_setting_is_named_by_its_key_as_the_file_writes_it() {
    // Line 94.
    let snug = joined_with(
        "\"shoulder offset\" = \"-1/8 in\"\n",
        "\"shoulder offset\" = \"snug\"\n",
    );
    assert_eq!(
        message(&snug),
        "cannot open the project: line 94: `set.\"shoulder offset\"` of a [[joint]] is not a \
         length: \"snug\" has no unit: write a number, one space, then \"in\" or \"mm\". Text \
         in a setting is a length, and a choice is written as a small table such as { choice = \
         \"upper\" }"
    );
    // Line 96: a key with quotes of its own.
    assert_eq!(
        message(&joined_with(
            "\"say \\\"when\\\"\" = false\n",
            "\"say \\\"when\\\"\" = 0.5\n"
        )),
        format!(
            "cannot open the project: line 96: `set.\"say \\\"when\\\"\"` of a [[joint]] is the \
             number 0.5, where {SETTING} belongs"
        )
    );
    // A key of five thousand letters: sixty of them and a mark that there
    // were more, in double quotes because the mark is no letter.
    let long = "k".repeat(5000);
    let text = joined_with("fingers = 5\n", &format!("{long} = 1.5\n"));
    let Fault::WrongKind { place, .. } = fault(&text) else {
        panic!("{}", message(&text));
    };
    assert_eq!(place.line, 73);
    assert_eq!(place.key, format!("set.\"{}\u{2026}\"", "k".repeat(60)));
}

// ---------------------------------------------------------------------------
// Joints that read, and a document that is not in order
// ---------------------------------------------------------------------------

fn bad_joint(number: u64, fault: JointFault) -> ModelError {
    ModelError::BadJoint {
        joint: JointId::new(number),
        fault,
    }
}

/// The rule of the document that a joint in `text` breaks, with the joint's
/// line and number and, where the fault is in what it sets, the setting's
/// place.
pub(super) fn joint_rule(text: &str) -> JointRule {
    match fault(text) {
        Fault::JointRule(rule) => *rule,
        other => panic!("expected a joint to break a rule of the document, and got {other:?}"),
    }
}

/// A joint's rule, as the test expects it to be refused.
fn broken(line: usize, joint: u64, setting: Option<Place>, rule: ModelError) -> JointRule {
    JointRule {
        line,
        joint: JointId::new(joint),
        setting,
        rule,
    }
}

/// A joint whose every value reads may still break a rule of the document.
/// It is refused by `Document::new`, in the document's own words, and the
/// message says which joint it is and on which line it starts: the
/// document's words name the joint by its number or not at all, and the
/// number alone does not say where in the file to look.
///
/// Joint 1 starts on line 61, joint 2 on line 77 and joint 7 on line 85.
#[test]
fn a_joint_that_breaks_a_rule_of_the_document_is_refused_with_its_line() {
    // A part the file does not hold.
    let no_part = joined_with("parts = [2, 1]\n", "parts = [2, 9]\n");
    assert_eq!(
        joint_rule(&no_part),
        broken(77, 2, None, ModelError::NoSuchPart(PartId::new(9)))
    );
    assert_eq!(
        message(&no_part),
        "cannot open the project: line 77: in this [[joint]], joint 2: part 9 is not in the \
         project"
    );

    // One part, twice.
    let one_part = joined_with("parts = [2, 1]\n", "parts = [2, 2]\n");
    assert_eq!(
        joint_rule(&one_part),
        broken(77, 2, None, bad_joint(2, JointFault::OnePart))
    );
    assert_eq!(
        message(&one_part),
        "cannot open the project: line 77: in this [[joint]], joint 2: joint 2 is not in order: \
         a joint needs two different parts"
    );

    // A share of a crossing is cut from a side, and `top` is an end.
    let wrong_face = joined_with(
        "faces = [\"front\", \"back\"]\n",
        "faces = [\"front\", \"top\"]\n",
    );
    assert_eq!(
        joint_rule(&wrong_face),
        broken(77, 2, None, bad_joint(2, JointFault::WrongFace))
    );
    assert_eq!(
        message(&wrong_face),
        "cannot open the project: line 77: in this [[joint]], joint 2: joint 2 is not in order: \
         a face it names does not suit the way it says the parts meet"
    );
    // The end of a corner is an end, and `left` is a side.
    assert_eq!(
        joint_rule(&joined_with("end = \"top\"\n", "end = \"left\"\n")),
        broken(61, 1, None, bad_joint(1, JointFault::WrongFace))
    );
    // A splice is between two ends, and joint 2 names two sides.
    assert_eq!(
        joint_rule(&joined_with(
            "meeting = \"cross\"\n",
            "meeting = \"splice\"\n"
        )),
        broken(77, 2, None, bad_joint(2, JointFault::WrongFace))
    );

    // Joint 7 between the Leg and the Rail, which joint 2 joins already.
    // It is the later of the two that is refused.
    let twice = joined_with("parts = [2, 5]\n", "parts = [1, 2]\n");
    assert_eq!(
        joint_rule(&twice),
        broken(
            85,
            7,
            None,
            ModelError::AlreadyJoined {
                one: PartId::new(1),
                other: PartId::new(2),
                by: JointId::new(2),
            }
        )
    );
    assert_eq!(
        message(&twice),
        "cannot open the project: line 85: in this [[joint]], joint 7: part 1 and part 2 are \
         already joined, by joint 2"
    );

    // Two joints with one number: the second of them, on line 85, is the
    // one refused.
    let same_number = joined_with("id = 7\n", "id = 1\n");
    assert_eq!(
        joint_rule(&same_number),
        broken(85, 1, None, ModelError::DuplicateJoint(JointId::new(1)))
    );
    assert_eq!(
        message(&same_number),
        "cannot open the project: line 85: in this [[joint]], joint 1: joint 1 is already in the \
         project"
    );

    // A slope with no run, on line 75: the setting is named, with its line.
    let flat = joined_with(
        "slope = { rise = 1, run = 6 }\n",
        "slope = { rise = 1, run = 0 }\n",
    );
    assert_eq!(
        joint_rule(&flat),
        broken(
            61,
            1,
            Some(in_a("joint", 75, "set.slope")),
            bad_joint(1, JointFault::NoSlope("slope".to_owned()))
        )
    );
    assert_eq!(
        message(&flat),
        "cannot open the project: line 75: `set.slope` of the [[joint]] on line 61, joint 1: \
         joint 1 is not in order: its \"slope\" is a slope, which needs a rise and a run of more \
         than nothing"
    );

    // A length one nanometre past the furthest a document takes, either
    // way: 2^36 nm is 68,719,476,736 nm, so 68,719,476,737 nm, which is
    // 68,719.476737 mm. `length` is on line 71.
    for written in ["68719.476737 mm", "-68719.476737 mm"] {
        let far = joined_with(
            "length = \"2 1/2 in\"\n",
            &format!("length = \"{written}\"\n"),
        );
        assert_eq!(
            joint_rule(&far),
            broken(
                61,
                1,
                Some(in_a("joint", 71, "set.length")),
                bad_joint(1, JointFault::LengthOutOfRange("length".to_owned()))
            ),
            "{written}"
        );
    }
    assert_eq!(
        message(&joined_with(
            "length = \"2 1/2 in\"\n",
            "length = \"68719.476737 mm\"\n"
        )),
        "cannot open the project: line 71: `set.length` of the [[joint]] on line 61, joint 1: \
         joint 1 is not in order: its \"length\" is a length beyond what a project can hold"
    );
    // A parameter set twice cannot come from a file: TOML refuses a key
    // written twice in one table before the document sees it.
}

/// A kind, a key and a choice are sound text: not empty, and with no space
/// at either end. The document's words say which text is at fault and not
/// where, so the message names the joint and, for a key or a choice, the
/// setting with its line.
#[test]
fn unsound_text_in_a_joint_is_refused_with_its_line() {
    // Joint 2's `kind` is on line 79, so joint 2 is named.
    for (to, fault) in [
        ("kind = \"\"\n", TextFault::Empty),
        ("kind = \" half-lap\"\n", TextFault::SpaceAtAnEnd),
    ] {
        assert_eq!(
            joint_rule(&joined_with("kind = \"half-lap\"\n", to)),
            broken(
                77,
                2,
                None,
                ModelError::BadText {
                    what: "a joint's kind",
                    fault
                }
            ),
            "{to}"
        );
    }
    assert_eq!(
        message(&joined_with("kind = \"half-lap\"\n", "kind = \"\"\n")),
        "cannot open the project: line 77: in this [[joint]], joint 2: a joint's kind cannot be \
         empty"
    );

    // Joint 7's first setting is on line 94, and its key is the file's own
    // text, so it is named as the file writes it.
    for (to, key, fault) in [
        (
            "\"shoulder offset \" = ",
            "set.\"shoulder offset \"",
            TextFault::SpaceAtAnEnd,
        ),
        ("\"\" = ", "set.\"\"", TextFault::Empty),
        (
            "\"shoulder\\noffset\" = ",
            // As the writer writes a line break in a key.
            "set.\"shoulder\\u000Aoffset\"",
            TextFault::ControlCharacter,
        ),
    ] {
        assert_eq!(
            joint_rule(&joined_with("\"shoulder offset\" = ", to)),
            broken(
                85,
                7,
                Some(in_a("joint", 94, key)),
                ModelError::BadText {
                    what: "a setting's key",
                    fault
                }
            ),
            "{to}"
        );
    }
    assert_eq!(
        message(&joined_with("\"shoulder offset\" = ", "\"\" = ")),
        "cannot open the project: line 94: `set.\"\"` of the [[joint]] on line 85, joint 7: a \
         setting's key cannot be empty"
    );

    // Joint 1's `side` is on line 74.
    let empty_choice = joined_with("{ choice = \"upper\" }", "{ choice = \"\" }");
    assert_eq!(
        joint_rule(&empty_choice),
        broken(
            61,
            1,
            Some(in_a("joint", 74, "set.side")),
            ModelError::BadText {
                what: "a setting's choice",
                fault: TextFault::Empty
            }
        )
    );
    assert_eq!(
        message(&empty_choice),
        "cannot open the project: line 74: `set.side` of the [[joint]] on line 61, joint 1: a \
         setting's choice cannot be empty"
    );
}

/// Of two joints that break a rule, the one that comes first in the file is
/// named, whichever rule the document checks first.
#[test]
fn of_two_joints_at_fault_the_first_in_the_file_is_named() {
    // Joint 2 names a part that is not there, and joint 7 takes joint 1's
    // number. The document checks the numbers of all its joints before it
    // looks at any one joint's parts, and the file is read from the top.
    let text = joined_with("parts = [2, 1]\n", "parts = [2, 9]\n").replace("id = 7\n", "id = 1\n");
    assert_eq!(
        joint_rule(&text),
        broken(77, 2, None, ModelError::NoSuchPart(PartId::new(9)))
    );
}

/// A rule of the document that no joint breaks is told as before, in the
/// document's words alone: a part named twice is not a joint's fault, even
/// in a file with joints.
#[test]
fn a_rule_no_joint_breaks_is_told_without_a_joint() {
    let text = joined_with(
        "name = \"Apron\"\nstock = \"plank\"\n",
        "name = \"Apron\"\nstock = \"beam\"\n",
    );
    assert_eq!(
        fault(&text),
        Fault::Model(ModelError::NoSuchStock(kerf_core::StockId::new("beam")))
    );
}

/// A file may hold a joint whose parts do not stand the way it says, or
/// whose kind and settings mean nothing to this Kerf. That is a joint that
/// does not fit, which `kerf-joints` reports when the project is worked
/// out, and not a file that does not open (ADR 0012, "Consequences").
#[test]
fn a_joint_that_cannot_fit_still_opens() {
    // The Rail's bottom end against the Apron's left side, and now also
    // spliced end to end with it under another number: not possible in
    // wood, and no rule of the document.
    let text = joined_with(
        "meeting = \"butt\"\nparts = [2, 5]\nfaces = [\"bottom\", \"left\"]\n",
        "meeting = \"splice\"\nparts = [2, 5]\nfaces = [\"bottom\", \"bottom\"]\n",
    );
    let opened = from_text(&text).unwrap();
    assert_eq!(
        opened.joint(JointId::new(7)).unwrap().meeting.arrangement(),
        Arrangement::Splice
    );
    // A kind of nothing but signs, with rules numbered past any a kind has.
    // (Rules numbered 0 are no joint at all, and are refused:
    // `rules_outside_1_to_what_a_count_holds_are_refused`.)
    let text = joined_with(
        "kind = \"half-lap\"\nrules = 3\n",
        "kind = \"?!\"\nrules = 9000\n",
    );
    let opened = from_text(&text).unwrap();
    let joint = opened.joint(JointId::new(2)).unwrap();
    assert_eq!((joint.kind.as_str(), joint.rules), ("?!", 9000));
}

// ---------------------------------------------------------------------------
// Damage
// ---------------------------------------------------------------------------

/// Every line of a joint's own table must be there, apart from the lines
/// of what it sets: the text with any other line taken out does not open.
/// A setting that is taken out is a parameter left to be worked out, and
/// the rest of the joint stands.
///
/// A heading that is taken out leaves its keys in the table before. A
/// `[[joint]]` then gives that table a key twice, or gives the settings
/// before it a `kind` that is text and no length. A `[joint.set]` gives its
/// joint keys that no joint has.
#[test]
fn the_text_with_joints_with_any_one_line_taken_out_opens_only_without_a_setting() {
    let text = joined_text();
    let lines: Vec<&str> = text.lines().collect();
    let mut opened = Vec::new();
    for taken_out in 0..lines.len() {
        let mut shorter = String::new();
        for (number, line) in lines.iter().enumerate() {
            if number != taken_out {
                shorter.push_str(line);
                shorter.push('\n');
            }
        }
        if from_text(&shorter).is_ok() {
            opened.push(lines[taken_out]);
        }
    }
    assert_eq!(
        opened,
        [
            // In the golden text, as `refused.rs` has it: five blank
            // lines, the Rail's own width and its turn.
            "",
            "",
            "",
            "",
            "",
            "width = \"70 mm\"",
            "turns = [{ about = \"z\", degrees = \"22.5\" }]",
            // The blank lines before the Apron, joint 1 and its settings.
            "",
            "",
            "",
            "length = \"2 1/2 in\"",
            "through = true",
            "fingers = 5",
            "side = { choice = \"upper\" }",
            "slope = { rise = 1, run = 6 }",
            // The blank lines before joint 2, joint 7 and its settings.
            "",
            "",
            "",
            "\"shoulder offset\" = \"-1/8 in\"",
            "\"pins.count\" = 0",
            "\"say \\\"when\\\"\" = false",
            "5 = { choice = \"a b\" }",
        ]
    );
}

/// Whatever is thrown at the reader, it answers with a document or an error
/// and does not panic: the joints of the text cut short at every byte, and
/// with every byte in turn replaced by one that is likely to hurt.
#[test]
fn damaged_joints_are_refused_and_never_panic() {
    let text = joined_text();
    assert!(text.is_ascii());
    let joints = text.find("\n[[joint]]").unwrap();
    for cut in joints..text.len() {
        let _ = from_text(&text[..cut]);
    }
    for at in joints..text.len() {
        for byte in [
            "\"", "\\", "[", "]", "{", "}", "=", ".", ",", "\n", "9", "-", "#", "\u{0}", "\u{e9}",
        ] {
            let mut damaged = String::with_capacity(text.len() + 2);
            damaged.push_str(&text[..at]);
            damaged.push_str(byte);
            damaged.push_str(&text[at + 1..]);
            // Either answer is fine. A panic is not.
            let _ = from_text(&damaged);
        }
    }
}
