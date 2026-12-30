// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sample woodshed, `samples/woodshed.kerf`: milestone 4's timber
//! sample, a small open-fronted woodshed of the sort a hobbyist with a
//! timber-framing bent builds in a yard, with a sawing trestle standing in
//! front of it, built from the catalogue's stock and joined with the
//! timber joints of milestone 4's groups 4 to 6 (`docs/milestone-4-plan.md`),
//! each where a carpenter would choose it. With the cabinet and the two
//! benches it puts every kind and every named entry of the registry in a
//! sample (`every_joint.rs`).
//!
//! # The design
//!
//! The sizes are written as a carpenter measures them: X along the shed
//! from its left end, Y from its back to its open front, Z up from the
//! ground. The shed is 12 ft long and 5 ft deep on its sleepers, its walls
//! 6 ft from the sills' tops to the plates. Every timber is Douglas fir;
//! the fascia is western red cedar, the usual trim board out of doors.
//!
//! - **Layer "Base".** Three 6x6 sleepers across the shed on the ground,
//!   at its ends and its middle, and two 6x6 sills along it, let down 1 in
//!   onto the sleepers on **cogged joints** (watari ago): the narrow notch
//!   in the sill, the cog on the sleeper. Each sill is two timbers, as a
//!   12 ft 6x6 is heavy to handle and dear: the back one joined on a bolted
//!   **nibbed scarf**, the front one on the **keyed scarf** (kanawa), each
//!   clear of the sleepers and the posts. Two 4x4 floor joists between the
//!   sills, level with their tops, are dropped into them on **drop-in
//!   dovetails** (ari otoshi).
//! - **Layer "Walls".** Four 4x4 corner posts and a middle post in each
//!   long wall stand on the sills on **pegged tenons**, drawbored, and
//!   carry the plates on plain tenons. The front middle post stands on a
//!   foot of its own, the replacement post foot, on a **stub tenon
//!   splice** (ne-tsugi): a repair, made where the foot of a post has
//!   rotted, shown here in a new post as though the foot had been renewed. The back wall
//!   has a 2x4 **nuki** through its three posts, wedged at each. The left
//!   end wall has a 4x4 girt on **tusked tenons** through both posts, which
//!   knock out to take the wall down, and a rail low down on **wedged half
//!   dovetails** (sage-kama). The right end wall has a girt on **wedged
//!   through tenons**, glued for good, and a 4x4 stud from the right
//!   sleeper to the roof joist over it, **housed** into the sleeper's top
//!   and crossing the girt flush on a **shouldered cross lap**.
//! - **Layer "Roof".** Two 4x6 plates on edge on the posts, each in two
//!   timbers joined just past the middle post, not on it: the back one by
//!   a **dovetail splice**, the front one by a **gooseneck splice**, the
//!   seat 4 1/4 to 6 in past the post's side and the timber with the seat
//!   running over the post, as is usual in Japanese framing (mochidashi
//!   tsugi), though the joint is weaker there than over the post. Four
//!   2x6 roof joists across the plates, standing 6 in out past each,
//!   notched over them by 1 in on **cross-lap housings**. A 1x6 cedar
//!   fascia across the joists' front ends, two boards glued on a **finger
//!   splice** over roof joist 3: a trim board that carries nothing, where
//!   the finger splice's weakness does no harm. The roof boards, and the
//!   firring that would give the roof its fall, are not drawn.
//! - **Layer "Trestle".** A sawing trestle in front of the shed: two 4x4
//!   feet on the ground, a 4x4 leg standing on each on a **round tenon**,
//!   and a 4x4 beam on the legs' **round tenons**.
//!
//! Every joint takes its kind's or its entry's own values but one, the one
//! value set: the posts' pegged tenons into the sills go 2 1/2 in
//! ([`SILL_TENON`]). Each sill is notched 1 in from below for the cog right
//! under a post, and the kind's own tenon, 4 1/8 in in the 5 1/2 in sill,
//! would leave 3/8 in of wood between the mortise and the notch; at 2 1/2
//! in, 2 in is left. A pegged tenon is held by its pegs, not by its
//! length. Where the order of a joint's two parts decides where the cut
//! goes, [`planned`] says which is picked first and why.
//!
//! The stock is what a small timber frame takes: 6x6 for what lies on the
//! ground and carries the rest, 4x4 for the posts, girts and rails, 4x6 on
//! edge for the plates, which span between posts, and 2x stock for the
//! nuki and the roof joists. At these sizes no joint warns: the keyed
//! scarf's key and tongues in the 6x6 sills are well over 1/4 in, and
//! the dovetail and gooseneck splices in the 4x6 plates are not slight.
//! Smaller stock was not tried.
//!
//! # Not a plan to build from
//!
//! The woodshed shows the joints; a reader should not copy it as it stands.
//!
//! - The back sill's scarf needs bolts or straps, which Kerf does not draw
//!   or list.
//! - That scarf stands in mid-span to show the joint: a 12 ft 6x6 can be
//!   bought whole.
//! - The floor and roof joists drawn are only some of them: 96 in and 72
//!   in lie between them.
//! - Nothing slanted is a part, so there are no braces, and the frame and
//!   the trestle would rack as drawn.
//! - The plates' tenons are not pegged.
//! - Sleepers on the ground want gravel or pads under them, or a durable
//!   wood.
//! - The key, pegs, tusks and wedges want a hard wood, not the fir
//!   offcuts.
//! - A nuki in Japanese work is a thinner board than this 2x4 (no source
//!   for its size was read).
//!
//! # Where the sizes come from
//!
//! The design's own sizes are in [`build`]. Every stock size is read from
//! `kerf_catalog::Catalog` when the test runs, and nothing in this file's
//! code is a stock size. The figures in the comments are the catalogue's
//! rows as they read on 2026-12-30, each checked that day against the
//! source it cites, PS 20-25, Table 3, page 15 of the file (its checksum
//! the catalogue's):
//!
//! - 6x6: 5 1/2 in square, "Timbers, 5 and 6 thick" and "wide", 1/2 in
//!   off the nominal, the same green or dry.
//! - 4x4 and 4x6: 3 1/2 in thick ("Dimension, thicknesses, nominal 4,
//!   minimum dressed, dry"), 3 1/2 or 5 1/2 in wide (widths 4 and 6).
//! - 2x4 and 2x6: 1 1/2 in thick (nominal 2), 3 1/2 or 5 1/2 in wide.
//! - 1x6: 3/4 in thick ("Boards, thicknesses, nominal 1, minimum dressed,
//!   dry"), 5 1/2 in wide (boards, width 6).
//! - The lengths of the 2x4 and 2x6, 8 to 18 ft by 2 ft, are the Wood
//!   Handbook's (FPL-GTR-282 chapter 6, "Retail Yard Inventory", page 16).
//!   The catalogue lists no lengths for the 4x4, 4x6, 6x6 or 1x6, so their
//!   parts are listed by the running length and not laid out.
//!
//! # Writing the sample afresh
//!
//! ```text
//! KERF_WRITE_SAMPLES=1 cargo test -p kerf-cli --test woodshed
//! ```
//!
//! Do that on purpose, and read the difference before committing it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::OnceLock;

use kerf_catalog::Catalog;
use kerf_core::{
    Axis, Command, Direction, Document, Layer, LayerId, Length, Orientation, Part, PartId,
    Placement, Point3, Setting, Side, Species, SpeciesId, Square, Stock, StockId, Units, Value,
};
use kerf_joints::{JointState, Registry, derive};

// ---------------------------------------------------------------------------
// Sizes
// ---------------------------------------------------------------------------

/// A length typed as the shop says it: "1 3/4 in".
fn inch(text: &str) -> i64 {
    text.parse::<Length>().unwrap().nm()
}

fn length(nm: i64) -> Length {
    Length::from_nm(nm)
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::builtin().unwrap())
}

fn stock(key: &str) -> Stock {
    catalog().stock(&StockId::new(key)).unwrap().clone()
}

fn species(key: &str) -> Species {
    catalog().species(&SpeciesId::new(key)).unwrap().clone()
}

/// A side of a stock, as the catalogue gives it.
fn side(stock: &Stock, side: Side) -> i64 {
    stock.side(side).fixed().unwrap().nm()
}

// ---------------------------------------------------------------------------
// Placing parts
// ---------------------------------------------------------------------------

/// Whether `(a, b, c)` is X, Y, Z in turn, so that `a` x `b` is `+c`.
fn cyclic(a: Axis, b: Axis, c: Axis) -> bool {
    matches!(
        (a, b, c),
        (Axis::X, Axis::Y, Axis::Z) | (Axis::Y, Axis::Z, Axis::X) | (Axis::Z, Axis::X, Axis::Y)
    )
}

/// The axis that is neither `a` nor `b`.
fn third(a: Axis, b: Axis) -> Axis {
    [Axis::X, Axis::Y, Axis::Z]
        .into_iter()
        .find(|axis| *axis != a && *axis != b)
        .unwrap()
}

fn index(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

/// One part: a box from its lowest corner `min`, its length along
/// `along`, its width the stock's along `across`, and its thickness the
/// stock's along the third axis. A part's own X is its width, its Y its
/// thickness and its Z its length (`docs/adr/0001-frames-and-the-grid.md`),
/// its origin the middle of its bottom end; the thickness runs along `+`
/// or `-` the third axis, whichever makes the length run along `+along`.
struct New<'a> {
    stock: &'a Stock,
    species: &'a Species,
    layer: LayerId,
    min: [i64; 3],
    along: Axis,
    across: Axis,
    length: i64,
}

/// The woodshed, and its parts by name. Each name is used once.
struct Shed {
    document: Document,
    parts: BTreeMap<&'static str, PartId>,
}

impl Shed {
    fn id(&self, name: &str) -> PartId {
        *self
            .parts
            .get(name)
            .unwrap_or_else(|| panic!("no part {name}"))
    }

    fn place(&mut self, name: &'static str, new: New) {
        let thick_axis = third(new.along, new.across);
        let thick = side(new.stock, Side::Thickness);
        let wide = side(new.stock, Side::Width);
        let thickness_direction = if cyclic(new.across, thick_axis, new.along) {
            Direction::plus(thick_axis)
        } else {
            Direction::minus(thick_axis)
        };
        let square = Square::new(Direction::plus(new.across), thickness_direction).unwrap();
        let mut origin = new.min;
        origin[index(new.across)] += wide / 2;
        origin[index(thick_axis)] += thick / 2;
        assert_eq!(wide % 2, 0, "{name}: an odd width");
        assert_eq!(thick % 2, 0, "{name}: an odd thickness");
        let document = &mut self.document;
        let id = document.next_part_id();
        let mut part = Part::of_stock(
            id,
            name,
            new.stock,
            new.species.id.clone(),
            new.layer,
            Placement {
                origin: Point3::new(length(origin[0]), length(origin[1]), length(origin[2])),
                orientation: Orientation::from_square(square),
            },
        );
        part.length = length(new.length);
        let command = Command::place(document, part, new.stock, new.species);
        document.apply(command).unwrap();
        assert!(self.parts.insert(name, id).is_none(), "{name} twice");
    }
}

// ---------------------------------------------------------------------------
// Building the shed
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)] // one design, read top to bottom
fn build() -> Shed {
    let fir = species("douglas-fir");
    let cedar = species("western-red-cedar");
    let (s66, s46, s44, s26, s24, b16) = (
        stock("6x6"),
        stock("4x6"),
        stock("4x4"),
        stock("2x6"),
        stock("2x4"),
        stock("1x6"),
    );
    // The catalogue's sizes, read when the test runs.
    let t6 = side(&s66, Side::Thickness); // 5 1/2 in
    let t4 = side(&s44, Side::Thickness); // 3 1/2 in
    let w6 = side(&s46, Side::Width); // 5 1/2 in
    let t2 = side(&s24, Side::Thickness); // 1 1/2 in

    let mut document = Document::empty(Units::FractionalInches, fir.clone(), "Base").unwrap();
    let mut layers = vec![document.layers()[0].id];
    for name in ["Walls", "Roof", "Trestle"] {
        let id = document.next_layer_id();
        document
            .apply(Command::add_layer(&document, Layer::new(id, name)))
            .unwrap();
        layers.push(id);
    }
    let [base, walls, roof, trestle] = layers[..] else {
        unreachable!()
    };
    let mut shed = Shed {
        document,
        parts: BTreeMap::new(),
    };
    let (x, y, z) = (Axis::X, Axis::Y, Axis::Z);
    let at = inch;

    // --- The base -----------------------------------------------------------
    let long = at("144 in");
    let deep = at("60 in");
    let overlap = at("1 in");
    // Sleepers across the shed, at its ends and its middle.
    let middle = long / 2 - t6 / 2;
    for (name, x0) in [
        ("Left sleeper", 0),
        ("Middle sleeper", middle),
        ("Right sleeper", long - t6),
    ] {
        shed.place(
            name,
            New {
                stock: &s66,
                species: &fir,
                layer: base,
                min: [x0, 0, 0],
                along: y,
                across: x,
                length: deep,
            },
        );
    }
    // The sills lie on the sleepers, let down onto them by the overlap.
    let sill_z = t6 - overlap;
    let back_y = at("2 in");
    let front_y = deep - at("2 in") - t6;
    // The back sill in two, scarfed at 8 ft 1 in; the front sill in two,
    // keyed-scarfed at 4 ft 6 in.
    let back_joint = at("97 in");
    let front_joint = at("54 in");
    for (name, x0, x1, y0) in [
        ("Back sill left", 0, back_joint, back_y),
        ("Back sill right", back_joint, long, back_y),
        ("Front sill left", 0, front_joint, front_y),
        ("Front sill right", front_joint, long, front_y),
    ] {
        shed.place(
            name,
            New {
                stock: &s66,
                species: &fir,
                layer: base,
                min: [x0, y0, sill_z],
                along: x,
                across: y,
                length: x1 - x0,
            },
        );
    }
    let sill_top = sill_z + t6;
    // Floor joists between the sills, their tops level with the sills'.
    for (name, centre) in [("Left joist", at("24 in")), ("Right joist", at("120 in"))] {
        shed.place(
            name,
            New {
                stock: &s44,
                species: &fir,
                layer: base,
                min: [centre - t4 / 2, back_y + t6, sill_top - t4],
                along: y,
                across: x,
                length: front_y - back_y - t6,
            },
        );
    }

    // --- The walls ----------------------------------------------------------
    let wall = at("72 in");
    let post_top = sill_top + wall;
    let inset = at("1 in");
    let back_post_y = back_y + (t6 - t4) / 2;
    let front_post_y = front_y + (t6 - t4) / 2;
    let left_x = inset;
    let right_x = long - inset - t4;
    let middle_x = long / 2 - t4 / 2;
    let foot = at("12 in");
    for (name, x0, y0, z0, tall) in [
        ("Back left post", left_x, back_post_y, sill_top, wall),
        ("Back right post", right_x, back_post_y, sill_top, wall),
        ("Front left post", left_x, front_post_y, sill_top, wall),
        ("Front right post", right_x, front_post_y, sill_top, wall),
        ("Back middle post", middle_x, back_post_y, sill_top, wall),
        (
            "Front middle post",
            middle_x,
            front_post_y,
            sill_top + foot,
            wall - foot,
        ),
        (
            "Replacement post foot",
            middle_x,
            front_post_y,
            sill_top,
            foot,
        ),
    ] {
        shed.place(
            name,
            New {
                stock: &s44,
                species: &fir,
                layer: walls,
                min: [x0, y0, z0],
                along: z,
                across: x,
                length: tall,
            },
        );
    }
    // The back wall's nuki, through the three back posts and standing out
    // past the corner posts by 3 in.
    let nuki_z = sill_top + at("36 in");
    shed.place(
        "Nuki",
        New {
            stock: &s24,
            species: &fir,
            layer: walls,
            min: [left_x - at("3 in"), back_post_y + (t4 - t2) / 2, nuki_z],
            along: x,
            across: z,
            length: right_x + t4 + at("3 in") - (left_x - at("3 in")),
        },
    );
    // The end walls: a girt from the back post to the front post, and on
    // the left a rail low down, on the right a stud.
    let girt_z = sill_top + at("48 in");
    let rail_z = sill_top + at("12 in");
    for (name, x0, z0) in [
        ("Left girt", left_x, girt_z),
        ("Right girt", right_x, girt_z),
        ("Left rail", left_x, rail_z),
    ] {
        shed.place(
            name,
            New {
                stock: &s44,
                species: &fir,
                layer: walls,
                min: [x0, back_post_y + t4, z0],
                along: y,
                across: x,
                length: front_post_y - back_post_y - t4,
            },
        );
    }
    // The right end wall's stud, from the right sleeper to the roof joist
    // over it, crossing the girt.
    let stud_y = deep / 2 - t4 / 2;
    let plate_top = post_top + w6;
    let joist_z = plate_top - overlap;
    shed.place(
        "Stud",
        New {
            stock: &s44,
            species: &fir,
            layer: walls,
            min: [right_x, stud_y, t6],
            along: z,
            across: x,
            length: joist_z - t6,
        },
    );

    // --- The roof -----------------------------------------------------------
    // The plates, on edge on the posts, each in two: the back one joined
    // with a dovetail splice and the front one with a gooseneck, each just
    // past the middle post, on the plate it carries.
    let plate_joint = at("78 in");
    for (name, x0, x1, y0) in [
        ("Back plate left", 0, plate_joint, back_post_y),
        ("Back plate right", plate_joint, long, back_post_y),
        ("Front plate left", 0, plate_joint, front_post_y),
        ("Front plate right", plate_joint, long, front_post_y),
    ] {
        shed.place(
            name,
            New {
                stock: &s46,
                species: &fir,
                layer: roof,
                min: [x0, y0, post_top],
                along: x,
                across: z,
                length: x1 - x0,
            },
        );
    }
    // Roof joists across the plates, let down onto them by the overlap,
    // standing out 6 in past each.
    let out = at("6 in");
    let joist_y = back_post_y - out;
    let joist_long = front_post_y + t4 + out - joist_y;
    for (name, centre) in [
        ("Roof joist 1", left_x + t4 / 2),
        ("Roof joist 2", at("36 in")),
        ("Roof joist 3", at("108 in")),
        ("Roof joist 4", right_x + t4 / 2),
    ] {
        shed.place(
            name,
            New {
                stock: &s26,
                species: &fir,
                layer: roof,
                min: [centre - t2 / 2, joist_y, joist_z],
                along: y,
                across: z,
                length: joist_long,
            },
        );
    }
    // The fascia across the roof joists' front ends, in two boards, joined
    // over roof joist 3, at 108 in, so that the splice is backed.
    let fascia_joint = at("108 in");
    for (name, x0, x1) in [
        ("Fascia left", 0, fascia_joint),
        ("Fascia right", fascia_joint, long),
    ] {
        shed.place(
            name,
            New {
                stock: &b16,
                species: &cedar,
                layer: roof,
                min: [x0, joist_y + joist_long, joist_z],
                along: x,
                across: z,
                length: x1 - x0,
            },
        );
    }

    // --- The trestle --------------------------------------------------------
    let trestle_y = deep + at("24 in");
    let foot_long = at("24 in");
    let leg_y = trestle_y + foot_long / 2 - t4 / 2;
    let beam_long = at("36 in");
    let beam_x = long / 2 - beam_long / 2;
    let leg_tall = at("27 in");
    for (name, x0) in [
        ("Trestle left foot", beam_x + at("3 in")),
        ("Trestle right foot", beam_x + beam_long - at("3 in") - t4),
    ] {
        shed.place(
            name,
            New {
                stock: &s44,
                species: &fir,
                layer: trestle,
                min: [x0, trestle_y, 0],
                along: y,
                across: x,
                length: foot_long,
            },
        );
    }
    for (name, x0) in [
        ("Trestle left leg", beam_x + at("3 in")),
        ("Trestle right leg", beam_x + beam_long - at("3 in") - t4),
    ] {
        shed.place(
            name,
            New {
                stock: &s44,
                species: &fir,
                layer: trestle,
                min: [x0, leg_y, t4],
                along: z,
                across: x,
                length: leg_tall,
            },
        );
    }
    shed.place(
        "Trestle beam",
        New {
            stock: &s44,
            species: &fir,
            layer: trestle,
            min: [beam_x, leg_y, t4 + leg_tall],
            along: x,
            across: y,
            length: beam_long,
        },
    );

    join(&mut shed);
    shed
}

// ---------------------------------------------------------------------------
// Joining it
// ---------------------------------------------------------------------------

/// One joint: the two parts, the kind by its key, the named entry it is
/// made from if any, and anything set beyond the entry's settings.
struct Planned {
    parts: [&'static str; 2],
    kind: &'static str,
    entry: Option<&'static str>,
    set: Vec<Setting>,
}

fn joint(parts: [&'static str; 2], kind: &'static str) -> Planned {
    Planned {
        parts,
        kind,
        entry: None,
        set: Vec::new(),
    }
}

fn entry(parts: [&'static str; 2], kind: &'static str, entry: &'static str) -> Planned {
    Planned {
        parts,
        kind,
        entry: Some(entry),
        set: Vec::new(),
    }
}

/// How far a post's pegged tenon goes into a sill: 2 1/2 in, the one
/// value set in the shed. The sill is notched 1 in from below for the cog
/// right under the post, and the kind's own tenon, three quarters of the
/// 5 1/2 in sill, 4 1/8, would leave 3/8 in between the mortise and the
/// notch; at 2 1/2 in, 5 1/2 - 1 - 2 1/2 = 2 in is left. The pegs hold it.
const SILL_TENON: &str = "2 1/2 in";

/// A post's pegged tenon into a sill, its length [`SILL_TENON`].
fn sill_tenon(parts: [&'static str; 2]) -> Planned {
    Planned {
        set: vec![Setting {
            key: "length".to_owned(),
            value: Value::Length(SILL_TENON.parse().unwrap()),
        }],
        ..entry(parts, "mortise-and-tenon", "Pegged tenon")
    }
}

/// Every joint of the shed, by its parts' keys. Where the order of the
/// two parts decides where the cut goes, the comment says which goes
/// first and why. Every joint takes its kind's or its entry's own values
/// but the sill tenons' length ([`SILL_TENON`]).
fn planned() -> Vec<Planned> {
    let mut all = Vec::new();
    // The sills on the sleepers: a cogged joint (watari ago) at each
    // crossing, the sill picked first, so that the narrow notch is cut in
    // the sill, which is carried, and the cog is left standing on the
    // sleeper, which carries it, as Fidler has it.
    for (sill, sleeper) in [
        ("Back sill left", "Left sleeper"),
        ("Back sill left", "Middle sleeper"),
        ("Back sill right", "Right sleeper"),
        ("Front sill left", "Left sleeper"),
        ("Front sill right", "Middle sleeper"),
        ("Front sill right", "Right sleeper"),
    ] {
        all.push(entry([sill, sleeper], "half-lap", "Cogged joint"));
    }
    // Each sill is two timbers. The back one is joined by a nibbed scarf,
    // bolted (its default for a timber), clear of the sleepers and the
    // posts; the front one by the keyed scarf, the kanawa, which locks
    // itself with its key and needs no bolts.
    all.push(entry(
        ["Back sill right", "Back sill left"],
        "scarf",
        "Nibbed scarf",
    ));
    all.push(joint(["Front sill right", "Front sill left"], "kanawa"));
    // Floor joists between the sills, level with their tops, dropped into
    // them on dovetails (ari otoshi), the joist picked first: it is the
    // beam whose end is cut to the tail.
    for (joist, sill) in [
        ("Left joist", "Back sill left"),
        ("Left joist", "Front sill left"),
        ("Right joist", "Back sill right"),
        ("Right joist", "Front sill right"),
    ] {
        all.push(joint([joist, sill], "drop-in-dovetail"));
    }
    // The posts: pegged (drawbored) tenons into the sills, where a post
    // must not lift, and plain tenons into the plates, which the roof's
    // weight holds down. The post is picked first: it is the tenon. The
    // tenons into the sills are 2 1/2 in long ([`SILL_TENON`]).
    for (post, sill, plate) in [
        ("Back left post", "Back sill left", "Back plate left"),
        ("Back right post", "Back sill right", "Back plate right"),
        ("Front left post", "Front sill left", "Front plate left"),
        ("Front right post", "Front sill right", "Front plate right"),
        ("Back middle post", "Back sill left", "Back plate left"),
    ] {
        all.push(sill_tenon([post, sill]));
        all.push(joint([post, plate], "mortise-and-tenon"));
    }
    // The front middle post stands on a foot of its own, the replacement
    // post foot, as if the foot, where a post rots first, had been renewed
    // (ne-tsugi, a repair, shown here in a new post): the foot pegged
    // into the sill as the other posts are, and the post set on it with a
    // stub tenon splice, which keeps the two in line while the post's
    // weight presses them together. The foot is picked first, so that it
    // grows the tongue and the mortise is in the post above, opening
    // downwards, where it does not hold water.
    all.push(sill_tenon(["Replacement post foot", "Front sill right"]));
    all.push(joint(
        ["Replacement post foot", "Front middle post"],
        "stub-tenon-splice",
    ));
    all.push(joint(
        ["Front middle post", "Front plate left"],
        "mortise-and-tenon",
    ));
    // Each plate is two timbers, joined just past the middle post, not on
    // it: the back one by a dovetail splice, the front one by a gooseneck,
    // the joint line 4 1/4 in past the post's side and the seat reaching
    // to 6 in past it. The timber with the seat runs on over the post, as
    // is usual in Japanese framing (mochidashi tsugi), though the joint is
    // weaker there than it would be over the post. The right timber is
    // picked first, so that it grows the dovetail or the gooseneck and the
    // left one, which runs over the middle post, grows the seat.
    all.push(joint(
        ["Back plate right", "Back plate left"],
        "dovetail-splice",
    ));
    all.push(joint(
        ["Front plate right", "Front plate left"],
        "gooseneck-splice",
    ));
    // The back wall: a nuki through its three posts, wedged at each.
    for post in ["Back left post", "Back middle post", "Back right post"] {
        all.push(joint(["Nuki", post], "nuki"));
    }
    // The left end wall: a girt through both posts on tusked tenons, which
    // can be knocked out to take the wall down, and a rail low down on
    // wedged half dovetails (sage-kama). The girt and the rail are picked
    // first: they are the tenons.
    for post in ["Back left post", "Front left post"] {
        all.push(entry(
            ["Left girt", post],
            "mortise-and-tenon",
            "Tusked tenon",
        ));
        all.push(joint(["Left rail", post], "wedged-half-dovetail"));
    }
    // The right end wall: a girt through both posts on wedged through
    // tenons, glued and wedged for good, and a stud from the sleeper to
    // the roof joist over it, crossing the girt flush on a shouldered
    // cross lap and housed into the sleeper's top.
    for post in ["Back right post", "Front right post"] {
        all.push(entry(
            ["Right girt", post],
            "mortise-and-tenon",
            "Wedged through tenon",
        ));
    }
    all.push(entry(
        ["Stud", "Right girt"],
        "half-lap",
        "Shouldered cross lap",
    ));
    all.push(joint(["Stud", "Right sleeper"], "housed"));
    // The roof joists notched over the plates, the joist picked first so
    // that it takes the notch and the plate is not cut: a cross-lap
    // housing, the carpenter's notching of a joist on a wall plate.
    for (joist, back, front) in [
        ("Roof joist 1", "Back plate left", "Front plate left"),
        ("Roof joist 2", "Back plate left", "Front plate left"),
        ("Roof joist 3", "Back plate right", "Front plate right"),
        ("Roof joist 4", "Back plate right", "Front plate right"),
    ] {
        all.push(entry([joist, back], "half-lap", "Cross-lap housing"));
        all.push(entry([joist, front], "half-lap", "Cross-lap housing"));
    }
    // The fascia, a trim board that carries nothing, of two boards glued
    // end to end on a finger splice over roof joist 3.
    all.push(joint(["Fascia right", "Fascia left"], "finger-splice"));
    // The trestle: each leg on round tenons into its foot and into the
    // beam, as a chair's leg goes into its seat. The leg is picked first:
    // it is the tenon.
    for (leg, foot) in [
        ("Trestle left leg", "Trestle left foot"),
        ("Trestle right leg", "Trestle right foot"),
    ] {
        all.push(joint([leg, foot], "round-tenon"));
        all.push(joint([leg, "Trestle beam"], "round-tenon"));
    }
    all
}

fn join(shed: &mut Shed) {
    let registry = Registry::builtin();
    for plan in planned() {
        let kind = registry.kind(plan.kind).unwrap();
        let [one, other] = plan.parts.map(|name| shed.id(name));
        let document = &mut shed.document;
        let meeting = kerf_joints::detect(document, one, other)
            .unwrap_or_else(|why| panic!("{:?}: {}", plan.parts, why.show(document)));
        let place = plan.entry.map(|name| {
            kind.variants()
                .iter()
                .position(|variant| variant.name == name)
                .unwrap_or_else(|| panic!("{} has no entry {name}", plan.kind))
        });
        let mut joint = kerf_joints::new_joint_as(document, kind, place, meeting);
        for setting in plan.set {
            joint = joint.with_setting(&setting.key, Some(setting.value));
        }
        let command = Command::add_joint(document, joint);
        document.apply(command).unwrap();
    }
}

// ---------------------------------------------------------------------------
// The file in the repository
// ---------------------------------------------------------------------------

const WRITE: &str = "KERF_WRITE_SAMPLES";

fn sample() -> &'static Path {
    static SAMPLE: OnceLock<PathBuf> = OnceLock::new();
    SAMPLE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let file = root.join("samples").join("woodshed.kerf");
        if std::env::var_os(WRITE).is_some_and(|value| value == "1") {
            kerf_io::save(&file, &build().document).unwrap();
        }
        file
    })
}

fn kerf_cli(arguments: &[&std::ffi::OsStr]) -> std::process::Output {
    Process::new(env!("CARGO_BIN_EXE_kerf-cli"))
        .args(arguments)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn every_joint_fits() {
    let shed = build();
    let document = &shed.document;
    let derived = derive(document, &Registry::builtin());
    let mut wrong = Vec::new();
    for joint in document.joints() {
        let worked = &derived.joints[&joint.id];
        if let JointState::DoesNotFit(why) = &worked.state {
            wrong.push(format!(
                "{} {}: {}",
                joint.id,
                joint.kind,
                why.show(document)
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_saved_sample_is_the_shed_built_here() {
    let built = build().document;
    let how_to_write = format!(
        "{} is not the woodshed this test builds. If the design, the catalogue or the file \
         format changed on purpose, write the sample afresh and read the difference: {WRITE}=1 \
         cargo test -p kerf-cli --test woodshed",
        sample().display()
    );
    let opened = kerf_io::load(sample()).unwrap_or_else(|error| panic!("{error}. {how_to_write}"));
    assert!(opened == built, "{how_to_write}");
    let bytes = fs::read(sample()).unwrap();
    assert!(
        bytes == kerf_io::to_text(&built).as_bytes(),
        "{how_to_write}"
    );
}

#[test]
fn validate_finds_nothing_to_warn_about_in_the_sample() {
    let output = kerf_cli(&["validate".as_ref(), "--strict".as_ref(), sample().as_ref()]);
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{printed}{complained}");
    assert_eq!(complained, "");
    assert!(!printed.contains("warning: "), "{printed}");
    assert_eq!(printed.lines().last(), Some("no warnings"), "{printed}");
}

/// No two finished parts share space, and every pair could be measured.
#[test]
fn no_two_finished_parts_run_into_each_other() {
    let shed = build();
    let document = &shed.document;
    let derived = derive(document, &Registry::builtin());
    let found = kerf_joints::clashes(document, &derived);
    assert_eq!(found.found, [], "{:?}", found.found);
    assert_eq!(found.unmeasured, [], "{:?}", found.unmeasured);
    assert_eq!(found.left_out, 0);
}

/// Every stock and every species the saved shed holds is the built-in
/// catalogue's of the same key, field for field, its source line too.
#[test]
fn the_shed_holds_the_catalogues_stock_and_species_as_offered_today() {
    let document = kerf_io::load(sample()).unwrap();
    for stock in document.all_stock() {
        assert_eq!(Some(stock), catalog().stock(&stock.id), "{}", stock.id);
    }
    for species in document.all_species() {
        assert_eq!(
            Some(species),
            catalog().species(&species.id),
            "{}",
            species.id
        );
    }
}

/// `shot` draws the saved file with all 36 parts in the picture.
#[test]
fn the_sample_is_drawn_with_every_part() {
    let folder = std::env::temp_dir().join(format!("kerf-cli-woodshed-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let picture = folder.join("woodshed.png");
    let output = kerf_cli(&["shot".as_ref(), sample().as_ref(), picture.as_ref()]);
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{complained}");
    let starts_with = format!(
        "wrote {}: 36 parts of {}, 1280 x 720, drawn by ",
        picture.display(),
        sample().display()
    );
    assert!(printed.starts_with(&starts_with), "{printed}");
    fs::remove_dir_all(&folder).unwrap();
}

/// What the lists say to cut, to buy and to make, read from the rows they
/// print, against figures worked by hand.
///
/// - **The posts**: each stands 72 in between the sill and the plate. The
///   tenon into the sill is set to 2 1/2 in ([`SILL_TENON`]); the one into
///   the 5 1/2 in plate on edge is the kind's own, three quarters of the
///   depth to the 1/16 below, 4 1/8, under five times the tenon's 1 1/8 in.
///   So 72 + 2 1/2 + 4 1/8 = 78 5/8 for each of the five whole posts. The
///   replacement post foot, 12 in, takes the 2 1/2 in tenon into the sill
///   and the stub tenon splice's 1 3/4 in tongue: 12 + 2 1/2 + 1 3/4 = 16
///   1/4.
/// - **The back sill**, scarfed: a bolted scarf in a softwood is 6 times
///   the depth across its slope, which runs across the 6x6's width, 5 1/2
///   in: 33 in, half of it on each timber. So the left timber, 97 in
///   stored, is cut 97 + 16 1/2 = 113 1/2, and the right, 47 in, 63 1/2.
/// - **The front sill**, keyed-scarfed: the kanawa is twice the timbers'
///   depth along its key long, 2 x 5 1/2 = 11 in, half on each: 54 + 5 1/2
///   = 59 1/2 and 90 + 5 1/2 = 95 1/2.
/// - **The back plate**, dovetail-spliced: on a plate 3 1/2 in across the
///   shape (the 4x6's thickness, on edge), the dovetail is half that long,
///   1 3/4, and so is its seat: 78 + 1 3/4 = 79 3/4 for the left timber,
///   which grows the seat, and 66 + 1 3/4 = 67 3/4 for the right.
/// - **The front plate**, gooseneck-spliced: the gooseneck is the whole 3
///   1/2 long and its seat half, 1 3/4: 66 + 3 1/2 = 69 1/2 for the right
///   timber, 78 + 1 3/4 = 79 3/4 for the left.
/// - **The fascia**, finger-spliced over roof joist 3 at 108 in: 5 1/2 /
///   3/4 = 7.33, so 7 fingers, 2 x 5 1/2 / 7 = 1.571 long, 1 9/16 to the
///   nearest 1/16, half on each board, 25/32: 108 + 25/32 = 108 25/32 for
///   the left board and 36 + 25/32 = 36 25/32 for the right.
/// - **The 4x4 to buy**: the stud 81 3/4, the five whole posts 5 x 78 5/8,
///   the front middle post 64 1/8, the girts 57 7/8 and 54 1/4, the floor
///   joists 2 x 51 1/2, the rail 50 1/2, the trestle beam 36, its legs 2 x
///   32 1/4 and feet 2 x 24, and the replacement post foot 16 1/4: 969 3/8
///   in in 18 pieces (the 979 1/8 of the kind's own tenons less 6 x 1 5/8),
///   and with the 17 saw cuts of 1/8 between them 969 3/8 + 2 1/8 = 971
///   1/2.
/// - **Also make**: a key for the kanawa, 1; two pegs in each of the six
///   pegged tenons, 12; a tusk at each end of the left girt, 2; two wedges
///   in each wedged through tenon of the right girt, 4; a wedge over each
///   end of the left rail, 2; a wedge at each of the nuki's three posts,
///   3. Nothing to buy: the scarf's bolts are not drawn.
/// - **The three rows of wedges**, worked from each kind's rules:
///   - The right girt's wedged through tenons: the flare starts three
///     quarters of the way through the 3 1/2 in post, 2 5/8 in, and leans
///     1 in 19, so it opens 2 5/8 / 19 = 0.138 in, and the wedge's head is
///     that and the 1/8 in kerf, 0.263 in, ~17/64; as wide as the tenon is
///     thick, a third of 3 1/2 to the 1/16 below, 1 1/8; as long as the
///     flare and 1 in, 3 5/8: `~17/64" x 1 1/8" x 3 5/8"`.
///   - The left rail's wedged half dovetails: the tenon goes half way into
///     the 3 1/2 in post, 1 3/4; its drop is three tenths of the rail's 3
///     1/2 in, 1.05, 1 1/16 to the nearest 1/16; the wedge's head is the
///     drop and the taper of 1 in 5 over the 1 3/4, 0.35: 1.4125 in, ~1
///     13/32; as thick as the tenon, 1 1/8; as long as the tenon and 1 in,
///     2 3/4: `1 1/8" x ~1 13/32" x 2 3/4"`.
///   - The nuki's: the notch is an eighth of the nuki's 3 1/2 in, 7/16, the
///     room over it 1/16 more, 1/2; the wedge thickens 1 in 12 across the
///     post's 3 1/2 in, 0.292, to 0.792 in, ~51/64; as wide as the nuki is
///     thick, 1 1/2; as long as the post is wide and 1 in, 4 1/2: `~51/64" x
///     1 1/2" x 4 1/2"`.
/// - **The pegs**: a third of the 4x4 post's 3 1/2 in to the 1/16 below is the
///   tenon's 1 1/8 in, half of that to the 1/16 below the peg's 9/16 in
///   diameter, and the sill's 5 1/2 in and 1 in its length, 6 1/2.
/// - **The tusk's** thickness is a third of the girt's 1 1/8 in tenon, 3/8.
///   Its width at the back, ~1 1/2, its length, 4 1/8, and the key's whole
///   size, ~11/16 x 1 1/8 x 6 1/2, are held as the list printed them in
///   the round that made the sample, not worked here from the kinds' rules.
/// - **The tusk is not to trim**: it is driven through the tenon's end and
///   left standing out on both sides, so that it can be knocked back out
///   to take the wall down; sawn off flush, there would be nothing to
///   strike.
#[test]
fn the_lists_say_what_the_hand_figures_say() {
    use kerf_io::shop::{Scope, cut_list, plan, shopping_list, table};
    let document = kerf_io::load(sample()).unwrap();
    let derived = derive(&document, &Registry::builtin());
    let list = cut_list(&document, &derived, &Scope::Project);
    let cut = table::cut_list(&document, &list);
    let column = |table: &table::Table, heading: &str| {
        table
            .columns
            .iter()
            .position(|column| column.heading == heading)
            .unwrap_or_else(|| panic!("no column {heading}"))
    };
    let (names, length) = (column(&cut, "Names"), column(&cut, "Length to cut"));
    // A part's name as the row's Names cell says it, its count after it in
    // brackets where it has one: "Back plate left (1), Front plate left (1)".
    let named = |cell: &str, name: &str| {
        cell.split(", ").any(|each| {
            each == name
                || each
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with(" ("))
        })
    };
    let to_cut = |name: &str| {
        let rows: Vec<&Vec<String>> = cut
            .groups
            .iter()
            .flat_map(|group| &group.rows)
            .filter(|row| named(&row[names], name))
            .collect();
        assert_eq!(rows.len(), 1, "{name} on {} rows", rows.len());
        rows[0][length].clone()
    };
    for (name, printed) in [
        ("Back left post", "78 5/8\""),
        ("Back right post", "78 5/8\""),
        ("Front left post", "78 5/8\""),
        ("Front right post", "78 5/8\""),
        ("Back middle post", "78 5/8\""),
        ("Replacement post foot", "16 1/4\""),
        ("Back sill left", "113 1/2\""),
        ("Back sill right", "63 1/2\""),
        ("Front sill left", "59 1/2\""),
        ("Front sill right", "95 1/2\""),
        ("Back plate left", "79 3/4\""),
        ("Back plate right", "67 3/4\""),
        ("Front plate left", "79 3/4\""),
        ("Front plate right", "69 1/2\""),
        ("Fascia left", "108 25/32\""),
        ("Fascia right", "36 25/32\""),
    ] {
        assert_eq!(to_cut(name), printed, "{name}");
    }
    let made = plan(&document, &derived, &Scope::Project);
    let shopping = shopping_list(&document, &made);
    let buy = table::shopping_list(&document, &made, &shopping);
    let (stock, what) = (column(&buy, "Stock"), column(&buy, "Buy"));
    let fours: Vec<&String> = buy
        .groups
        .iter()
        .flat_map(|group| &group.rows)
        .filter(|row| row[stock] == "4x4")
        .map(|row| &row[what])
        .collect();
    assert_eq!(
        fours,
        ["18 pieces, 969 3/8\" in all (971 1/2\" with the 17 cuts between them)"]
    );
    // What to make, as its rows print: quantity, what and size. Compared
    // as a set, so that the order the list gives them in is not taken
    // from the list itself.
    let extra = cut.extra.as_ref().unwrap();
    let mut listed: Vec<[&str; 3]> = extra
        .rows
        .iter()
        .map(|row| [row[0].as_str(), row[1].as_str(), row[2].as_str()])
        .collect();
    let mut by_hand = vec![
        ["1", "Key, to trim", "~11/16\" x 1 1/8\" x 6 1/2\""],
        ["12", "Pegs, to trim", "9/16\" diameter, 6 1/2\" long"],
        ["2", "Tusks", "3/8\" x ~1 1/2\" x 4 1/8\""],
        ["4", "Wedges, to trim", "~17/64\" x 1 1/8\" x 3 5/8\""],
        ["2", "Wedges, to trim", "1 1/8\" x ~1 13/32\" x 2 3/4\""],
        ["3", "Wedges, to trim", "~51/64\" x 1 1/2\" x 4 1/2\""],
    ];
    listed.sort_unstable();
    by_hand.sort_unstable();
    assert_eq!(listed, by_hand);
    assert!(shopping.hardware.is_empty());
}
