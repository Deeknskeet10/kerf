// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tusked tenon, the mortise and tenon's entry, worked by hand.
//!
//! A rail 3 1/2 by 2 1/4 in and 10 in long, on edge with its bottom end
//! against the right face of a post 3 1/2 in square and 20 in tall, at
//! x = 1 3/4 in, the rail's upper edge 16 in up. Its tenon is a third of
//! the thinner part, 2 1/4 / 3 = 3/4 in thick (y from -3/8 to 3/8 in), half
//! of 3 1/2 in wide, 1 3/4 in, set back (3 1/2 - 1 3/4) / 2 = 7/8 in from
//! the rail's upper edge: from 13 3/8 to 15 1/8 in up. Tusked, it goes
//! through and stands proud of the far face, at x = -1 3/4 in, far enough
//! to take the tusk. A rail this thick is what a tusk wants: a third of a
//! 3/4 in tenon is a 1/4 in tusk, the thinnest Kerf leaves without a word.
//!
//! The tusk is driven down through the tenon from its upper edge: its
//! taper 1 in 12; its thickness a third of the tenon's, 1/4 in; and where
//! it leaves the tenon's lower edge, 1.1 times the tenon's thickness along
//! the rail (Kerf's own figure), 0.825 in, up to 7/8 in. It stands two
//! thirds of the tenon's width, 1 1/6 in, to the nearest 1/16, 1 3/16 in,
//! past each edge. Its flat face bears on the post's far face; its sloped
//! face widens by 1/12 of the way it goes up, each width to the nearest
//! nanometre:
//!
//! - at its tip, 1 3/16 in below the tenon: 7/8 - (1 3/16)/12 in;
//! - at the tenon's upper edge: 7/8 + (1 3/4)/12 in, 1.0208333 in;
//! - at its head, 1 3/16 in above: 7/8 + (2 15/16)/12 in.
//!
//! The tenon is under 2 in thick, so it is furniture and Woodsmith's 1/2 in
//! is the wood left past the tusk's hole: the tenon stands proud by the
//! tusk's width at its upper edge, rounded up to 1 1/16 in, and 1/2 in
//! more, 1 9/16 in. The tusk's hole through the tenon starts 1/16 in
//! inside the post's far face, so that the tusk bears on the post and not
//! on the end of its hole, and follows the tusk's sloped face beyond.
//!
//! The rail grows 3 1/2 + 1 9/16 = 5 1/16 in, 5 1/16 x 3 1/2 x 2 1/4 =
//! 39.8671875 in3, and keeps the tenon, 5 1/16 x 1 3/4 x 3/4 = 6.64453125
//! in3, less the hole across it: 1/4 in thick, over the tenon's 1 3/4 in,
//! 1/16 in plus the mean of the tusk's widths at the tenon's two edges
//! long. The post loses only the through mortise, 3 1/2 x 1 3/4 x 3/4 =
//! 4.59375 in3. The tusk is a trapezoid 1 3/16 + 1 3/4 + 1 3/16 = 4 1/8 in
//! long, between its tip and head widths, 1/4 in thick.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Length, PartId, Value};
use kerf_geom::{Solid, Stance, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{
    Derived, JointKind, JointState, Level, MortiseAndTenon, Registry, Size, Source, derive,
};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

type CubicInches = f64; // not a length: a volume
type Inches = f64; // not a length: worked by hand, compared through `in3`

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * 16_387.064)
}

/// Nanometres as inches, for the hand arithmetic.
fn inches(nm: i64) -> Inches {
    #[expect(clippy::cast_precision_loss, reason = "a small exact length")]
    let nm = nm as f64; // not a length: worked by hand
    nm / 25_400_000.0
}

fn removed(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

const TUSKED: &str = "a tusked tenon, a thick rail into a post";

fn case(name: &str) -> Document {
    MortiseAndTenon
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

#[test]
fn a_tusk_through_the_proud_tenon_bears_on_the_far_face() {
    let document = case(TUSKED);
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Note),
        "{:?}",
        joint.findings
    );
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.toggle("tusked"), Some(true));
    assert_eq!(values.slope("tusk-taper"), Some((1, 12)));
    assert_eq!(values.length("tusk-thickness"), Some(inches_64(16)));
    assert_eq!(values.length("tusk-width"), Some(inches_64(56)));
    assert_eq!(values.length("tusk-inset"), Some(inches_64(4)));
    assert_eq!(values.length("proud"), Some(inches_64(100)));

    // The widths, each to the nearest nanometre: 7/8 in is 22,225,000 nm;
    // 1 3/16 in is 30,162,500 nm, over 12 2,513,541.67; 2 15/16 in is
    // 74,612,500 nm, over 12 6,217,708.33.
    let at_tip = 22_225_000 - 2_513_542;
    let at_head = 22_225_000 + 6_217_708;
    // The sloped face runs straight from tip to head, 4 1/8 in: at the
    // tenon's lower edge, 1 3/16 in up, and at its upper, 2 15/16 in up.
    let span = inches(at_head - at_tip);
    let (lower, upper) = (
        inches(at_tip) + span * 1.1875 / 4.125,
        inches(at_tip) + span * 2.9375 / 4.125,
    );
    let hole = 0.25 * 1.75 * (0.0625 + (lower + upper) / 2.0);
    assert!(removed(&derived, RAIL).equals(in3(39.867_187_5 - 6.644_531_25 + hole)));
    assert!(removed(&derived, POST).equals(in3(4.593_75)));

    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 1);
    let tusk = &result.accessories[0];
    assert_eq!(tusk.label, "tusk");
    // Listed as it is drawn: a tusk is not cut long and trimmed.
    assert!(!tusk.trimmed);
    assert_eq!(tusk.source, Source::Made);
    assert!(tusk.locks);
    assert_eq!(tusk.within, 0);
    assert_eq!(
        tusk.size,
        Size::Flat {
            width: Length::from_nm(at_head),
            thickness: inches_64(16),
            length: inches_64(264),
        }
    );
    assert_eq!(tusk.travel, inches_64(264));
    // Knocked up and out, the way it widens: the rail's own +X, which is
    // world up.
    assert_eq!(tusk.out, Direction::plus(Axis::X));
    let solid = tusk.solid.as_ref().unwrap();
    let tusk_volume = 0.25 * 4.125 * inches(at_tip + at_head) / 2.0;
    assert!(measure(solid).unwrap().volume.equals(in3(tusk_volume)));
    let rail = Stance::of(&document.part(RAIL).unwrap().placement).unwrap();
    let bounds = rail.solid(solid).unwrap().bounds().unwrap();
    // From the far face, x = -1 3/4 in, out to its head's width; from 1 3/16
    // in below the tenon (13 3/8 - 1 3/16 = 12 3/16 in up) to as far above
    // it (15 1/8 + 1 3/16 = 16 5/16 in up); 1/4 in thick about y = 0.
    assert_eq!(bounds.max.x, inches_64(-112));
    assert_eq!(
        bounds.min.x,
        Length::from_nm(inches_64(-112).nm() - at_head)
    );
    assert_eq!(bounds.min.z, inches_64(780));
    assert_eq!(bounds.max.z, inches_64(1044));
    assert_eq!(bounds.min.y, inches_64(-8));
    assert_eq!(bounds.max.y, inches_64(8));
}

#[test]
fn the_tusked_tenon_is_an_entry() {
    let entry = MortiseAndTenon
        .variants()
        .into_iter()
        .find(|entry| entry.name == "Tusked tenon")
        .unwrap();
    assert_eq!(
        entry.settings,
        vec![
            kerf_core::Setting::new("through", Value::Toggle(true)),
            kerf_core::Setting::new("tusked", Value::Toggle(true)),
        ]
    );
    assert_eq!(MortiseAndTenon.cases()[entry.case].name, TUSKED);
}

/// What a joint says, warnings only, in its own words.
fn warnings(name: &str, settings: &[(&str, Value)]) -> Vec<String> {
    let mut document = case(name);
    if !settings.is_empty() {
        let mut contents = document.contents().clone();
        for (key, value) in settings {
            contents.joints[0]
                .settings
                .push(kerf_core::Setting::new(*key, value.clone()));
        }
        document = Document::new(contents).unwrap();
    }
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    joint
        .findings
        .iter()
        .filter(|finding| finding.level == Level::Warning)
        .map(|finding| finding.says.show(&document))
        .collect()
}

/// The old picture: a rail 1 1/2 in thick, so a tenon of 1/2 in and a tusk
/// a third of it, 1/6 in, down to 1/8 in. Too thin to drive; a tusk of 1/4
/// in at a third of the tenon takes a tenon 3/4 in thick.
#[test]
fn a_tusk_thinner_than_a_quarter_inch_is_warned_about() {
    assert_eq!(
        warnings("a tusked tenon, rail into a post", &[]),
        vec![
            "The tusk is 1/8\" thick, too thin to drive home and knock out again without \
             breaking it: make it at least 1/4\". A tusk is no more than a third of the tenon, \
             so that takes a tenon 3/4\" thick or more: cut the tenon thicker, from thicker \
             stock, or lock it with pegs instead, as Rettie does \"when the tenon is too thin \
             to accommodate a vertical key\"."
                .to_owned()
        ]
    );
}

/// Set 1/2 in thick in the picture's 3/4 in tenon, more than its third.
#[test]
fn a_tusk_thicker_than_a_third_may_split_the_cheeks() {
    assert_eq!(
        warnings(TUSKED, &[("tusk-thickness", Value::Length(inches_64(32)))]),
        vec![
            "The tusk is 1/2\" thick, more than a third of the tenon's 3/4\": \"If the key is \
             too thick, it may split the cheeks of the tenon\" (Rettie). Make it no more than a \
             third."
                .to_owned()
        ]
    );
}

/// The picture's tenon stood 1 1/4 in proud: its hole reaches 1.0208 in
/// past the far face, leaving 0.2292 in, under Woodsmith's 1/2 in. Kerf
/// prints the wood left rounded down to 1/64 in, 14/64 = 7/32 in.
#[test]
fn furniture_leaves_half_an_inch_past_the_tusk() {
    assert_eq!(
        warnings(TUSKED, &[("proud", Value::Length(inches_64(80)))]),
        vec![
            "Only 7/32\" of the tenon is left past the tusk's hole. In furniture, with a tenon \
             under 2\" thick, Woodsmith leaves at least 1/2\" of solid wood beyond it, so that \
             driving the tusk does not split the end off: let the tenon stand further proud."
                .to_owned()
        ]
    );
}

/// A tenon 2 3/8 in thick in a timber frame: the tenon stands proud by the
/// tusk's reach rounded up to 1/16 in and the TFEC's 10 in beyond the keys,
/// so the default says nothing; set 2 in proud, it is warned about.
#[test]
fn a_timber_tenon_runs_ten_inches_past_the_tusk() {
    let name = "a tusked and pegged tenon in a heavy timber, a steep taper";
    let document = case(name);
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("thickness"), Some(inches_64(152)));
    // The tusk 1.1 x 2 3/8 = 2.6125 in, up to 2 5/8 in wide where it leaves
    // the far edge; the tenon half of 9 29/64 in wide, 4 11/16 in, so at
    // its near edge 2 5/8 + 4 11/16 / 6 = 3.40625 in, up to 3 7/16 in; and
    // 10 in more: 13 7/16 in.
    assert_eq!(values.length("tusk-width"), Some(inches_64(168)));
    assert_eq!(values.length("proud"), Some(inches_64(860)));
    let said = warnings(name, &[]);
    assert!(
        said.iter().all(|words| !words.contains("past the tusk")),
        "{said:?}"
    );
    let said = warnings(name, &[("proud", Value::Length(inches_64(256)))]);
    assert!(
        said.iter().any(|words| words
            == "Only 19/32\" of the tenon is left past the tusk's hole. In a timber frame, \
                with a tenon 2\" thick or more, the Timber Frame Engineering Council asks for \
                at least 10\" of tenon beyond the keys, to prevent it splitting: let the tenon \
                stand further proud."),
        "{said:?}"
    );
}

/// A tenon laid flat takes its tusk lying flat, which Rettie calls less
/// secure.
#[test]
fn a_tusk_lying_flat_is_warned_about() {
    let said = warnings(
        "a tusked tenon laid flat, in odd sizes, driven from the other edge",
        &[],
    );
    assert!(
        said.iter().any(|words| words
            == "The tenon lies flat, so the tusk through its edges lies flat too. Rettie keeps \
                a horizontal wedge for a tenon too thin for an upright one, \"although this is \
                usually a less secure configuration\": turn the rail on edge if you can."),
        "{said:?}"
    );
}

/// A rail 100 in wide with its tenon set 98 in wide, more than 2.15 m,
/// under a tusk tapered 4294967295 in 1, the steepest slope a setting
/// holds: across the tenon and the two thirds of it the tusk stands past,
/// 98 + 65 5/16 in, about 4.15 x 10^9 nm, the taper widens the tusk by
/// some 1.78 x 10^19 nm, past the reach of 64 bits (about 9.22 x 10^18).
/// Working out the tenon's proud default must not overflow: the taper is
/// kept out before the kind sees it, a slope's rise above 4096.
#[test]
fn a_tusk_too_steep_to_work_out_is_refused() {
    let rail = kerf_joints::made_up::stock("rail", inches_64(6400), inches_64(144));
    let post = kerf_joints::made_up::stock("post", inches_64(256), inches_64(256));
    let parts = kerf_joints::made_up::rail_and_post(
        &rail,
        &post,
        inches_64(1536),
        inches_64(7680),
        inches_64(7040),
        false,
    );
    let document = kerf_joints::made_up::joined(
        &MortiseAndTenon,
        vec![rail, post],
        parts,
        vec![
            kerf_core::Setting::new("through", Value::Toggle(true)),
            kerf_core::Setting::new("tusked", Value::Toggle(true)),
            kerf_core::Setting::new("width", Value::Length(inches_64(6272))),
            kerf_core::Setting::new(
                "tusk-taper",
                Value::Slope {
                    rise: u32::MAX,
                    run: 1,
                },
            ),
        ],
    )
    .unwrap();
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    let JointState::DoesNotFit(why) = &joint.state else {
        panic!("{:?}", joint.findings);
    };
    assert_eq!(
        why.show(&document),
        "The setting \"Tusk taper\" is 4294967295 in 1, and Kerf takes a slope's rise and run \
         up to 4096 each. Set it within that."
    );
}
