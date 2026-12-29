// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sample cabinet, `samples/cabinet.kerf`: milestone 4's casework
//! sample, a small floor cabinet with a drawer over a door, built from the
//! catalogue's stock and joined with the joints of milestone 4's first
//! three groups (`docs/milestone-4-plan.md`), each where a woodworker would
//! choose it.
//!
//! # The design
//!
//! The sizes below are written as a maker measures them: X across the
//! cabinet from its left side, Y from its front to its back, and Z up from
//! the floor. Each part is then turned half round about the upright line
//! through the middle of the case, so that in the file the front faces +Y,
//! the side `kerf-cli shot` looks from (`Cabinet::turn`). The case is 20 in
//! wide, its sides 12 in deep and 30 in tall, and it stands on a base 3 1/2
//! in tall. Every solid part is 4/4 cherry; the back, the door's panel and
//! the drawer's bottom are 1/4 plywood, and the drawer's sides and back
//! 1/2 plywood.
//!
//! - **Layer "Case".** Two sides; a top between them at their top ends,
//!   **through-dovetailed** to both, the classic carcase corner, which
//!   nothing but its shape holds against the sides spreading. A bottom
//!   between them, raised so that its top face is level with the face
//!   frame's bottom rail, on **pocket screws** driven from its underside,
//!   where the base hides them. A shelf behind the door, set back 1 in
//!   from the front edges of the sides, in a **stopped dado** in each side,
//!   which stops with the shelf and does not show. The back, 1/4 plywood,
//!   in a **rabbet** along the back edge of each side, the usual way to
//!   house a back; the top, the bottom, the shelf and the web frame stop at
//!   its front face, and it is nailed to them.
//! - **Layer "Web frame".** A frame lying flat under the drawer, its top
//!   face 1/16 in above the face frame's middle rail so that the drawer
//!   front clears the rail. Its front rail is slid into each side in a
//!   **sliding dovetail**, run out at the front and stopped behind the
//!   rail, which ties the sides together at the front as the top does at
//!   the top. Its two runners, which the drawer's sides run on, are
//!   **bridled** into the front rail at the frame's front corners, and
//!   join the back rail on shop-made **loose tenons**, left unglued in the
//!   back rail so that the sides can move across their width; the back rail
//!   is held by them alone. A muntin across the middle of the frame is
//!   joined to both rails with a **tee bridle**.
//! - **Layer "Face frame".** Two stiles on the front edges of the sides,
//!   flush with their outer faces, held with **biscuits**, which line the
//!   stile up on the edge while the glue sets. A top rail and a bottom rail
//!   between them, joined to the stiles with corner **half laps**, a broad
//!   glued face at each corner, and a middle rail between the drawer and
//!   the door on a bought **loose tenon**, a Domino, at each end, since a
//!   lap there would show its end grain on the front. Each rail is glued
//!   with a **butt** joint to the edge of the case part behind it: the case
//!   top, the web frame's front rail and the case bottom.
//! - **Layer "Door".** A frame and panel door, inset in its opening with
//!   1/16 in all round. Its rails are joined to its stiles with a
//!   **haunched tenon** at each corner. The panel, 1/4 plywood, is drawn
//!   the size of the frame's opening and joined to each of the four members
//!   with a **groove**, the **panel in a groove**. The stiles' grooves run
//!   out through both ends, the way a groove is cut on the table saw, and
//!   the rails' haunches fill their ends.
//! - **Layer "Drawer".** An inset drawer running on the web frame's
//!   runners. A solid front with **half-blind dovetails** to the sides,
//!   which show only on the sides; a back standing on the bottom,
//!   **box-jointed** to the sides, quick to cut with a jig and out of
//!   sight; and a bottom of 1/4 plywood in a **groove** in each side and in
//!   the front, which slides in under the back. The front's groove is a
//!   **stopped groove**: the bottom stops short of the front's ends, so the
//!   groove stops just past it, behind the sides, and does not show at the
//!   front's ends.
//! - **Layer "Top".** A top of two boards, **tongued and grooved** and
//!   glued, overhanging the face frame and the sides by 3/4 in and flush at
//!   the back. It rests on the case top and is screwed up through it.
//! - **Layer "Base".** A base under the case, flush with its sides and its
//!   back and with the face frame's front. Its front corners are **splined
//!   miters**, which show no end grain; its back corners, against the wall,
//!   are **doweled**.
//!
//! Every joint takes the kind's own values, with three exceptions, each
//! set where the joint is planned ([`planned`]) and said why there:
//!
//! - The door stiles' grooves: both stops set to nothing, so that the
//!   groove runs out through the stile's ends where the haunches fill it.
//!   Left to itself the groove stops just past the panel's ends, which is
//!   the other way a shop works, with no haunch to fill anything.
//! - The face frame's laps: "Lap on the other face", so that each stile
//!   keeps its back half, which the biscuits holding it to the side are
//!   cut into. The kind's own face for these parts puts the rail's lap
//!   where the end biscuit sits, and Kerf finds the two running into each
//!   other.
//! - The drawer's half-blind dovetails: half pins 1/2 in wide, not 1/4,
//!   so that the bottom's groove falls in the half pin at the foot of each
//!   corner. With 1/4 in half pins the groove falls in a tail; the side's
//!   groove is not cut through the tail it carries into the front, and the
//!   bottom's corner and the side's tail run into each other.
//!
//! # Where the sizes come from
//!
//! The design's own sizes are at [`Design`]. Every stock size is read from
//! `kerf_catalog::Catalog` when the test runs, and nothing in this file's
//! code is a stock size. The figures in the comments are the catalogue's
//! rows as they read on 2026-12-28:
//!
//! - 4/4 hardwood, surfaced: 13/16 in (`hardwood.toml`: FPL-GTR-282
//!   chapter 6, Table 6-4, page 6, row "Rough 1 in, surfaced"). Its width
//!   is the part's own.
//! - 1/4 plywood, sanded: 5.95 mm at the least, drawn at that
//!   (`sheet.toml`: PS 1-22, Table 10, page 44, row "1/4 performance
//!   category, sanded grades").
//! - 1/2 plywood, sanded: 12.30 mm at the least (the same table, row "1/2
//!   performance category, sanded grades").
//!
//! # Writing the sample afresh
//!
//! ```text
//! KERF_WRITE_SAMPLES=1 cargo test -p kerf-cli --test cabinet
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
    Axis, Command, Direction, Document, Layer, LayerId, Length, Meeting, Orientation, Part, PartId,
    Placement, Point3, Setting, Side, Sizing, Square, Stock, StockId, Units, Value,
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

/// The sizes that are the design's choice. None is a stock size. All are
/// in nanometres, as a `Length` holds them.
struct Design {
    /// The case across, outside the sides: 20 in.
    width: i64,
    /// A side from its front edge to its back edge: 12 in.
    depth: i64,
    /// A side from its foot to its top: 30 in.
    height: i64,
    /// The base, from the floor to the case: 3 1/2 in.
    base: i64,
    /// A face-frame stile across: 1 3/4 in.
    stile: i64,
    /// A face-frame rail across: 1 1/2 in.
    rail: i64,
    /// The drawer's opening, between the top and middle rails: 5 in.
    drawer_opening: i64,
    /// Round an inset door or drawer front, and the web frame above the
    /// middle rail: 1/16 in.
    gap: i64,
    /// The web frame's rails and runners across: 2 1/2 in.
    web: i64,
    /// The web frame's muntin across: 2 in.
    muntin: i64,
    /// The shelf, from the floor of the case up to its underside: 11 in
    /// above the side's foot.
    shelf_up: i64,
    /// How far the shelf is set back from the front edge of the sides: 1 in.
    shelf_back: i64,
    /// A door stile across: 2 in.
    door_stile: i64,
    /// A door rail across: 2 1/4 in.
    door_rail: i64,
    /// The drawer's sides, from front to back: 10 1/2 in.
    drawer_depth: i64,
    /// The drawer's sides, from bottom edge to top edge: 4 1/4 in.
    drawer_side: i64,
    /// The drawer bottom's underside above the sides' bottom edges: 1/4 in.
    bottom_up: i64,
    /// The drawer's back, from the bottom up: 3 1/2 in.
    drawer_back: i64,
    /// The top's overhang past the face frame and the sides: 3/4 in.
    overhang: i64,
}

fn design() -> Design {
    Design {
        width: inch("20 in"),
        depth: inch("12 in"),
        height: inch("30 in"),
        base: inch("3 1/2 in"),
        stile: inch("1 3/4 in"),
        rail: inch("1 1/2 in"),
        drawer_opening: inch("5 in"),
        gap: inch("1/16 in"),
        web: inch("2 1/2 in"),
        muntin: inch("2 in"),
        shelf_up: inch("11 in"),
        shelf_back: inch("1 in"),
        door_stile: inch("2 in"),
        door_rail: inch("2 1/4 in"),
        drawer_depth: inch("10 1/2 in"),
        drawer_side: inch("4 1/4 in"),
        bottom_up: inch("1/4 in"),
        drawer_back: inch("3 1/2 in"),
        overhang: inch("3/4 in"),
    }
}

/// The stock the cabinet is cut from, as the catalogue lists it, and the
/// thicknesses it comes at.
struct Wood {
    solid: Stock,
    thin: Stock,
    half: Stock,
    /// 4/4 hardwood through its thickness: 13/16 in.
    h: i64,
    /// 1/4 plywood, at the least: 5.95 mm.
    p4: i64,
    /// 1/2 plywood, at the least: 12.30 mm.
    p2: i64,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::builtin().unwrap())
}

fn wood() -> Wood {
    let stock = |key: &str| catalog().stock(&StockId::new(key)).unwrap().clone();
    let (solid, thin, half) = (
        stock("hardwood-4/4"),
        stock("plywood-1/4"),
        stock("plywood-1/2"),
    );
    let thick = |stock: &Stock| stock.side(Side::Thickness).fixed().unwrap().nm();
    Wood {
        h: thick(&solid),
        p4: thick(&thin),
        p2: thick(&half),
        solid,
        thin,
        half,
    }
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
/// `along`, its width along `across`, and its thickness the stock's along
/// the third axis. A part's own X is its width, its Y its thickness and
/// its Z its length (`docs/adr/0001-frames-and-the-grid.md`), its origin
/// the middle of its bottom end; the thickness runs along `+` or `-` the
/// third axis, whichever makes the length run along `+along`.
struct New<'a> {
    name: &'a str,
    stock: &'a Stock,
    layer: LayerId,
    min: [i64; 3],
    along: Axis,
    across: Axis,
    length: i64,
    width: i64,
}

/// The cabinet, and its parts by name. Each name is used once.
struct Cabinet {
    document: Document,
    parts: BTreeMap<&'static str, PartId>,
    /// The design's X and Y each part is turned about, at twice the
    /// distance: the case's width and its full depth, face frame and all.
    /// The design is written front at Y = 0, as a maker measures it; each
    /// box is turned half round about the vertical line through the
    /// middle of the case, so that the front faces +Y, towards where
    /// `kerf-cli shot` looks from.
    turn: [i64; 2],
}

impl Cabinet {
    fn id(&self, name: &str) -> PartId {
        *self
            .parts
            .get(name)
            .unwrap_or_else(|| panic!("no part {name}"))
    }

    fn place(&mut self, name: &'static str, new: New) {
        let thick_axis = third(new.along, new.across);
        let thick = new.stock.side(Side::Thickness).fixed().unwrap().nm();
        let thickness_direction = if cyclic(new.across, thick_axis, new.along) {
            Direction::plus(thick_axis)
        } else {
            Direction::minus(thick_axis)
        };
        let square = Square::new(Direction::plus(new.across), thickness_direction).unwrap();
        // The box's size along each world axis, and its lowest corner once
        // turned half round: a box from `a` to `a + size` comes to lie from
        // `turn - a - size` to `turn - a`.
        let mut size = [0; 3];
        size[index(new.along)] = new.length;
        size[index(new.across)] = new.width;
        size[index(thick_axis)] = thick;
        let mut origin = new.min;
        for axis in 0..2 {
            origin[axis] = self.turn[axis] - new.min[axis] - size[axis];
        }
        origin[index(new.across)] += new.width / 2;
        origin[index(thick_axis)] += thick / 2;
        assert_eq!(new.width % 2, 0, "{name}: an odd width");
        assert_eq!(thick % 2, 0, "{name}: an odd thickness");
        let document = &mut self.document;
        let id = document.next_part_id();
        let species = document.species_for(new.stock);
        let mut part = Part::of_stock(
            id,
            new.name,
            new.stock,
            species.clone(),
            new.layer,
            Placement {
                origin: Point3::new(length(origin[0]), length(origin[1]), length(origin[2])),
                orientation: Orientation::from_square(square),
            },
        );
        part.length = length(new.length);
        part.width = Sizing::Own(length(new.width));
        let species = catalog().species(&species).unwrap();
        let command = Command::place(document, part, new.stock, species);
        document.apply(command).unwrap();
        assert!(self.parts.insert(name, id).is_none(), "{name} twice");
    }
}

// ---------------------------------------------------------------------------
// Building the cabinet
// ---------------------------------------------------------------------------

fn build() -> Cabinet {
    let (d, w) = (design(), wood());
    let (h, p4, p2) = (w.h, w.p4, w.p2);
    let cherry = catalog()
        .species(&kerf_core::SpeciesId::new("cherry"))
        .unwrap()
        .clone();
    let mut document = Document::empty(Units::FractionalInches, cherry, "Case").unwrap();
    let mut layers = vec![document.layers()[0].id];
    for name in ["Web frame", "Face frame", "Door", "Drawer", "Top", "Base"] {
        let id = document.next_layer_id();
        document
            .apply(Command::add_layer(&document, Layer::new(id, name)))
            .unwrap();
        layers.push(id);
    }
    let [case, web, face, door, drawer, top, base] = layers[..] else {
        unreachable!()
    };
    let mut cabinet = Cabinet {
        document,
        parts: BTreeMap::new(),
        turn: [d.width, h + d.depth],
    };
    let (x, y, z) = (Axis::X, Axis::Y, Axis::Z);

    // Heights from the floor. The case stands on the base: its sides' feet
    // at 3 1/2 in, their tops at 3 1/2 + 30 = 33 1/2 in.
    let foot = d.base;
    let crown = foot + d.height;
    // The face frame stands in front of the sides: its back face is the
    // sides' front edges, 13/16 in back from the front, Y = 0.
    let front = h;
    // The back's front face: the sides' back edges less the plywood,
    // 13/16 + 12 - 5.95 mm. The top, the bottom, the shelf and the web
    // frame stop there.
    let back_face = front + d.depth - p4;
    let inside = d.width - 2 * h; // 20 - 2 x 13/16 = 18 3/8 in

    // --- The case ---------------------------------------------------------
    for (name, x0) in [("Left side", 0), ("Right side", d.width - h)] {
        // Its width runs front to back, its thickness across: 13/16 in.
        cabinet.place(
            name,
            New {
                name: "Side",
                stock: &w.solid,
                layer: case,
                min: [x0, front, foot],
                along: z,
                across: y,
                length: d.height,
                width: d.depth,
            },
        );
    }
    // The top between the sides at their tops: 30 - 13/16 up from the
    // foot, 18 3/8 long, as deep as the sides less the back.
    cabinet.place(
        "Case top",
        New {
            name: "Case top",
            stock: &w.solid,
            layer: case,
            min: [h, front, crown - h],
            along: x,
            across: y,
            length: inside,
            width: back_face - front,
        },
    );
    // The bottom: its top face level with the face frame's bottom rail's
    // top edge, 1 1/2 in above the foot, so its underside is at
    // 1 1/2 - 13/16 = 11/16 in.
    cabinet.place(
        "Case bottom",
        New {
            name: "Case bottom",
            stock: &w.solid,
            layer: case,
            min: [h, front, foot + d.rail - h],
            along: x,
            across: y,
            length: inside,
            width: back_face - front,
        },
    );
    // The shelf, set back 1 in, 11 in above the foot.
    cabinet.place(
        "Shelf",
        New {
            name: "Shelf",
            stock: &w.solid,
            layer: case,
            min: [h, front + d.shelf_back, foot + d.shelf_up],
            along: x,
            across: y,
            length: inside,
            width: back_face - front - d.shelf_back,
        },
    );
    // The back between the sides, the full height of the case; the
    // rabbets grow it into the sides.
    cabinet.place(
        "Back",
        New {
            name: "Back",
            stock: &w.thin,
            layer: case,
            min: [h, back_face, foot],
            along: z,
            across: x,
            length: d.height,
            width: inside,
        },
    );

    // --- The face frame -----------------------------------------------------
    for (name, x0) in [("Left stile", 0), ("Right stile", d.width - d.stile)] {
        cabinet.place(
            name,
            New {
                name: "Face-frame stile",
                stock: &w.solid,
                layer: face,
                min: [x0, 0, foot],
                along: z,
                across: x,
                length: d.height,
                width: d.stile,
            },
        );
    }
    let between_stiles = d.width - 2 * d.stile; // 20 - 3 1/2 = 16 1/2 in
    let top_rail = crown - d.rail; // 30 - 1 1/2 = 28 1/2 in above the foot
    let middle_rail = top_rail - d.drawer_opening - d.rail; // 28 1/2 - 5 - 1 1/2 = 22
    for (name, label, z0) in [
        ("Top rail", "Face-frame top rail", top_rail),
        ("Middle rail", "Face-frame middle rail", middle_rail),
        ("Bottom rail", "Face-frame bottom rail", foot),
    ] {
        cabinet.place(
            name,
            New {
                name: label,
                stock: &w.solid,
                layer: face,
                min: [d.stile, 0, z0],
                along: x,
                across: z,
                length: between_stiles,
                width: d.rail,
            },
        );
    }

    // --- The web frame ------------------------------------------------------
    // Its top face 1/16 in above the middle rail's top edge: 22 + 1 1/2 +
    // 1/16 = 23 9/16 above the foot; its underside 13/16 lower.
    let web_top = middle_rail + d.rail + d.gap;
    let web_z = web_top - h;
    for (name, label, y0) in [
        ("Web front rail", "Web-frame front rail", front),
        ("Web back rail", "Web-frame back rail", back_face - d.web),
    ] {
        cabinet.place(
            name,
            New {
                name: label,
                stock: &w.solid,
                layer: web,
                min: [h, y0, web_z],
                along: x,
                across: y,
                length: inside,
                width: d.web,
            },
        );
    }
    let runner_length = back_face - front - 2 * d.web;
    for (name, x0, width) in [
        ("Left runner", h, d.web),
        ("Right runner", d.width - h - d.web, d.web),
        ("Muntin", d.width / 2 - d.muntin / 2, d.muntin),
    ] {
        cabinet.place(
            name,
            New {
                name: if name == "Muntin" {
                    "Web-frame muntin"
                } else {
                    "Web-frame runner"
                },
                stock: &w.solid,
                layer: web,
                min: [x0, front + d.web, web_z],
                along: y,
                across: x,
                length: runner_length,
                width,
            },
        );
    }

    // --- The door -----------------------------------------------------------
    // Its opening: between the stiles, from the bottom rail's top edge to
    // the middle rail's bottom edge, 1 1/2 to 22 above the foot. Inset
    // 1/16 in all round: 16 1/2 - 1/8 = 16 3/8 wide, 20 1/2 - 1/8 = 20 3/8
    // tall.
    let door_x = d.stile + d.gap;
    let door_z = foot + d.rail + d.gap;
    let door_wide = between_stiles - 2 * d.gap;
    let door_tall = middle_rail - (foot + d.rail) - 2 * d.gap;
    for (name, x0) in [
        ("Left door stile", door_x),
        ("Right door stile", door_x + door_wide - d.door_stile),
    ] {
        cabinet.place(
            name,
            New {
                name: "Door stile",
                stock: &w.solid,
                layer: door,
                min: [x0, 0, door_z],
                along: z,
                across: x,
                length: door_tall,
                width: d.door_stile,
            },
        );
    }
    let door_rail_long = door_wide - 2 * d.door_stile; // 16 3/8 - 4 = 12 3/8
    for (name, z0) in [
        ("Bottom door rail", door_z),
        ("Top door rail", door_z + door_tall - d.door_rail),
    ] {
        cabinet.place(
            name,
            New {
                name: "Door rail",
                stock: &w.solid,
                layer: door,
                min: [door_x + d.door_stile, 0, z0],
                along: x,
                across: z,
                length: door_rail_long,
                width: d.door_rail,
            },
        );
    }
    // The panel: the frame's opening, 12 3/8 wide and 20 3/8 - 4 1/2 =
    // 15 7/8 tall, centred in the door's thickness.
    cabinet.place(
        "Door panel",
        New {
            name: "Door panel",
            stock: &w.thin,
            layer: door,
            min: [door_x + d.door_stile, (h - p4) / 2, door_z + d.door_rail],
            along: z,
            across: x,
            length: door_tall - 2 * d.door_rail,
            width: door_rail_long,
        },
    );

    // --- The drawer ---------------------------------------------------------
    // Its front inset in the opening above the middle rail, 1/16 in all
    // round: 16 3/8 wide, from 22 + 1 1/2 + 1/16 = 23 9/16 to 28 1/2 - 1/16
    // = 28 7/16 above the foot, 4 7/8 tall. Its sides stand on the
    // runners, at the web frame's top, which is the front's bottom edge.
    let drawer_x = d.stile + d.gap;
    let drawer_wide = between_stiles - 2 * d.gap;
    let drawer_z = web_top;
    let drawer_tall = top_rail - d.gap - drawer_z;
    cabinet.place(
        "Drawer front",
        New {
            name: "Drawer front",
            stock: &w.solid,
            layer: drawer,
            min: [drawer_x, 0, drawer_z],
            along: x,
            across: z,
            length: drawer_wide,
            width: drawer_tall,
        },
    );
    for (name, x0) in [
        ("Left drawer side", drawer_x),
        ("Right drawer side", drawer_x + drawer_wide - p2),
    ] {
        cabinet.place(
            name,
            New {
                name: "Drawer side",
                stock: &w.half,
                layer: drawer,
                min: [x0, front, drawer_z],
                along: y,
                across: z,
                length: d.drawer_depth,
                width: d.drawer_side,
            },
        );
    }
    let between_sides = drawer_wide - 2 * p2;
    let bottom_z = drawer_z + d.bottom_up;
    cabinet.place(
        "Drawer bottom",
        New {
            name: "Drawer bottom",
            stock: &w.thin,
            layer: drawer,
            min: [drawer_x + p2, front, bottom_z],
            along: y,
            across: x,
            length: d.drawer_depth,
            width: between_sides,
        },
    );
    // The back stands on the bottom, 3 1/2 in tall, so that the box
    // joint's 1/2 in fingers fill it with none cut narrow: seven fingers
    // across, as the box joint itself advises. Its top is then
    // 4 1/4 - 1/4 - 5.95 mm - 3 1/2 = about 1/4 in below the sides'.
    let back_z = bottom_z + p4;
    cabinet.place(
        "Drawer back",
        New {
            name: "Drawer back",
            stock: &w.half,
            layer: drawer,
            min: [drawer_x + p2, front + d.drawer_depth - p2, back_z],
            along: x,
            across: z,
            length: between_sides,
            width: d.drawer_back,
        },
    );

    // --- The top ------------------------------------------------------------
    // From 3/4 in in front of the face frame to the back of the sides,
    // 3/4 + 13/16 + 12 = 13 9/16 in, in two boards of 6 25/32 in; 3/4 in
    // past each side, 21 1/2 in long.
    let top_deep = d.overhang + front + d.depth;
    assert_eq!(top_deep % 2, 0);
    let board = top_deep / 2;
    for (name, y0) in [
        ("Front top board", -d.overhang),
        ("Back top board", board - d.overhang),
    ] {
        cabinet.place(
            name,
            New {
                name: "Top board",
                stock: &w.solid,
                layer: top,
                min: [-d.overhang, y0, crown],
                along: x,
                across: y,
                length: d.width + 2 * d.overhang,
                width: board,
            },
        );
    }

    // --- The base -----------------------------------------------------------
    // Its sides under the case's sides, from the face frame's front to the
    // back, 12 13/16 in; its front and back between them, 18 3/8 in.
    for (name, x0) in [("Left base side", 0), ("Right base side", d.width - h)] {
        cabinet.place(
            name,
            New {
                name: "Base side",
                stock: &w.solid,
                layer: base,
                min: [x0, 0, 0],
                along: y,
                across: z,
                length: front + d.depth,
                width: d.base,
            },
        );
    }
    for (name, y0) in [("Base front", 0), ("Base back", front + d.depth - h)] {
        cabinet.place(
            name,
            New {
                name: if name == "Base front" {
                    "Base front"
                } else {
                    "Base back"
                },
                stock: &w.solid,
                layer: base,
                min: [h, y0, 0],
                along: x,
                across: z,
                length: inside,
                width: d.base,
            },
        );
    }

    join(&mut cabinet);
    cabinet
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

/// Every joint of the cabinet, in the order of the layers.
fn planned() -> Vec<Planned> {
    let mut all = Vec::new();
    // The case.
    for side in ["Left side", "Right side"] {
        all.push(joint(["Case top", side], "dovetail"));
        all.push(joint(["Case bottom", side], "pocket-screw"));
        all.push(entry(["Shelf", side], "dado", "Stopped dado"));
        all.push(joint(["Back", side], "rabbet"));
    }
    // The web frame.
    for side in ["Left side", "Right side"] {
        all.push(joint(["Web front rail", side], "sliding-dovetail"));
    }
    for runner in ["Left runner", "Right runner"] {
        all.push(joint([runner, "Web front rail"], "bridle"));
        all.push(joint([runner, "Web back rail"], "loose-tenon"));
    }
    for rail in ["Web front rail", "Web back rail"] {
        all.push(entry(["Muntin", rail], "bridle", "Tee bridle"));
    }
    // The face frame.
    for (stile, side) in [("Left stile", "Left side"), ("Right stile", "Right side")] {
        all.push(joint([side, stile], "biscuit"));
    }
    for rail in ["Top rail", "Bottom rail"] {
        for stile in ["Left stile", "Right stile"] {
            // The lap is cut from the stile's front, so that the stile
            // keeps its back half, which the biscuits that hold it to the
            // side are cut into. Cut from its back, as the kind's default
            // lays it out for these parts, the rail's lap would take the
            // place of the wood the end biscuit sits in: Kerf finds the
            // biscuit and the rail running into each other.
            let mut lap = joint([rail, stile], "half-lap");
            lap.set = vec![Setting::new("other-face", Value::Toggle(true))];
            all.push(lap);
        }
    }
    for stile in ["Left stile", "Right stile"] {
        all.push(entry(
            ["Middle rail", stile],
            "loose-tenon",
            "Loose tenon, bought",
        ));
    }
    all.push(joint(["Case top", "Top rail"], "butt"));
    all.push(joint(["Web front rail", "Middle rail"], "butt"));
    all.push(joint(["Case bottom", "Bottom rail"], "butt"));
    // The door. The stiles' grooves run out through both ends, where the
    // rails' haunches fill them: the groove's two stops set to nothing.
    // Left to itself a stile's groove stops just past the panel's ends,
    // the way a shop works with no haunch.
    for rail in ["Top door rail", "Bottom door rail"] {
        for stile in ["Left door stile", "Right door stile"] {
            all.push(entry([rail, stile], "mortise-and-tenon", "Haunched tenon"));
        }
    }
    for member in [
        "Left door stile",
        "Right door stile",
        "Top door rail",
        "Bottom door rail",
    ] {
        let mut groove = entry(["Door panel", member], "groove", "Panel in a groove");
        if member.ends_with("stile") {
            groove.set = vec![
                Setting::new("stop-low", Value::Length(Length::ZERO)),
                Setting::new("stop-high", Value::Length(Length::ZERO)),
            ];
        }
        all.push(groove);
    }
    // The drawer. Its corners' half pins are set 1/2 in wide, against the
    // kind's 1/4 in, so that the bottom's groove, 1/4 in up from the foot
    // of the side and 5.95 mm wide, falls in the half pin at the foot of
    // the corner, in the front's wood, and the front's stopped groove is
    // cut there. With 1/4 in half pins the groove falls in the lowest
    // tail; the side's groove does not run on through the tail it carries
    // into the front, and Kerf finds the bottom's corner and the side
    // running into each other there.
    for side in ["Left drawer side", "Right drawer side"] {
        let mut corner = entry([side, "Drawer front"], "dovetail", "Half-blind dovetail");
        corner.set = vec![Setting::new(
            "half-pin-width",
            Value::Length(Length::from_nm(inch("1/2 in"))),
        )];
        all.push(corner);
        all.push(joint(["Drawer back", side], "box-joint"));
        all.push(joint(["Drawer bottom", side], "groove"));
    }
    all.push(entry(
        ["Drawer bottom", "Drawer front"],
        "groove",
        "Stopped groove",
    ));
    // The top.
    all.push(joint(
        ["Front top board", "Back top board"],
        "tongue-and-groove",
    ));
    // The base.
    for side in ["Left base side", "Right base side"] {
        all.push(entry(["Base front", side], "miter", "Splined miter"));
        all.push(joint(["Base back", side], "dowel"));
    }
    all
}

fn join(cabinet: &mut Cabinet) {
    let registry = Registry::builtin();
    for plan in planned() {
        let kind = registry.kind(plan.kind).unwrap();
        let [one, other] = plan.parts.map(|name| cabinet.id(name));
        let document = &mut cabinet.document;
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
        let file = root.join("samples").join("cabinet.kerf");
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
    let cabinet = build();
    let document = &cabinet.document;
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
fn the_saved_sample_is_the_cabinet_built_here() {
    let built = build().document;
    let how_to_write = format!(
        "{} is not the cabinet this test builds. If the design, the catalogue or the file \
         format changed on purpose, write the sample afresh and read the difference: {WRITE}=1 \
         cargo test -p kerf-cli --test cabinet",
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

// ---------------------------------------------------------------------------
// What the cabinet holds
// ---------------------------------------------------------------------------

/// The part a joint houses or that meets the other: for a groove, the
/// panel.
fn meets(meeting: &Meeting) -> Option<PartId> {
    match meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => Some(meets.part),
        _ => None,
    }
}

/// Every kind and every named entry that a joint of `document` is, by
/// walking its joints against the registry: `kind dovetail`, `entry
/// Half-blind dovetail`.
///
/// A joint is of an entry whose settings it holds, every one. An entry
/// with no settings is a stand of its kind's parts, and each such entry
/// is told by its own rule:
///
/// - "Stopped dado" and "Stopped groove": the cut stops short of an end of
///   the part it is in, its worked-out stop at one end more than nothing.
/// - "Tee bridle": the parts stand as a tee, a butt away from the ends.
/// - "Panel in a groove": the housed part is in a groove in four parts,
///   each member of a frame.
///
/// An entry with no settings and no rule here fails the test, so that a
/// new one is given its rule before a sample can be said to hold it.
fn holds(document: &Document) -> std::collections::BTreeSet<String> {
    let registry = Registry::builtin();
    let derived = derive(document, &registry);
    let grooves_in = |panel: PartId| {
        document
            .joints()
            .iter()
            .filter(|joint| joint.kind == "groove" && meets(&joint.meeting) == Some(panel))
            .count()
    };
    let mut held = std::collections::BTreeSet::new();
    for joint in document.joints() {
        let Some(kind) = registry.kind(&joint.kind) else {
            continue;
        };
        held.insert(format!("kind {}", kind.key()));
        let worked = &derived.joints[&joint.id];
        for variant in kind.variants() {
            let is = if variant.settings.is_empty() {
                let stopped = || {
                    worked.values.as_ref().is_some_and(|values| {
                        ["stop-low", "stop-high"]
                            .iter()
                            .any(|key| values.length(key).is_some_and(|stop| stop > Length::ZERO))
                    })
                };
                match variant.name {
                    "Stopped dado" | "Stopped groove" => stopped(),
                    "Tee bridle" => matches!(worked.stands, Some(Meeting::Butt { .. })),
                    "Panel in a groove" => {
                        meets(&joint.meeting).is_some_and(|panel| grooves_in(panel) == 4)
                    }
                    other => panic!("no rule here tells a joint of the entry {other:?}"),
                }
            } else {
                variant
                    .settings
                    .iter()
                    .all(|setting| joint.setting(&setting.key) == Some(&setting.value))
            };
            if is {
                held.insert(format!("entry {}", variant.name));
            }
        }
    }
    held
}

/// Every kind and named entry in the registry, as [`holds`] names them.
fn everything() -> std::collections::BTreeSet<String> {
    let registry = Registry::builtin();
    let mut all = std::collections::BTreeSet::new();
    for kind in registry.kinds() {
        all.insert(format!("kind {}", kind.key()));
        for variant in kind.variants() {
            all.insert(format!("entry {}", variant.name));
        }
    }
    all
}

/// The cabinet holds every kind and every named entry in the registry
/// that the two benches in `samples/` do not, walked from the registry and
/// from the files: the benches hold the mortise and tenon alone. It
/// happens to hold every one of them, the mortise and tenon too, as its
/// haunched tenon: 16 kinds and 8 entries, as the list below says by name.
/// The test that fails for a joint no sample holds comes with the timber
/// sample; this is what it will build on.
#[test]
fn the_cabinet_holds_every_kind_and_entry_the_benches_leave_out() {
    let root = sample().parent().unwrap();
    let mut benches = std::collections::BTreeSet::new();
    for name in ["workbench.kerf", "reference-bench.kerf"] {
        benches.extend(holds(&kerf_io::load(&root.join(name)).unwrap()));
    }
    assert_eq!(
        benches.iter().map(String::as_str).collect::<Vec<_>>(),
        ["kind mortise-and-tenon"]
    );
    let cabinet = holds(&kerf_io::load(sample()).unwrap());
    let all = everything();
    let missing: Vec<&String> = all
        .difference(&benches)
        .filter(|one| !cabinet.contains(*one))
        .collect();
    assert!(missing.is_empty(), "no sample holds {missing:?}");
    assert_eq!(
        cabinet.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "entry Half-blind dovetail",
            "entry Haunched tenon",
            "entry Loose tenon, bought",
            "entry Panel in a groove",
            "entry Splined miter",
            "entry Stopped dado",
            "entry Stopped groove",
            "entry Tee bridle",
            "kind biscuit",
            "kind box-joint",
            "kind bridle",
            "kind butt",
            "kind dado",
            "kind dovetail",
            "kind dowel",
            "kind groove",
            "kind half-lap",
            "kind loose-tenon",
            "kind miter",
            "kind mortise-and-tenon",
            "kind pocket-screw",
            "kind rabbet",
            "kind sliding-dovetail",
            "kind tongue-and-groove",
        ]
    );
    assert_eq!(cabinet, everything());
}

/// The door's panel, on the cut list, is one rectangle that fits the
/// grooves its four frame members get. By hand:
///
/// - The door's opening is the face frame's, 20 - 2 x 1 3/4 = 16 1/2 in
///   wide and 22 - 1 1/2 = 20 1/2 in tall, and the door is 1/16 in in from
///   it all round: 16 3/8 by 20 3/8. Between its 2 in stiles the panel is
///   16 3/8 - 4 = 12 3/8 wide; between its 2 1/4 in rails, 20 3/8 - 4 1/2
///   = 15 7/8 tall. That is the size it is drawn.
/// - Each groove is in an edge 13/16 in thick: half of it, 13/32, down to
///   a whole 1/16, is 3/8 deep. The panel is plywood, left 1/8 in at the
///   bottom of every groove, so it grows 3/8 - 1/8 = 1/4 in into each.
/// - So it is cut 12 3/8 + 1/2 = 12 7/8 wide and 15 7/8 + 1/2 = 16 3/8
///   long, and nothing is cut out of it: its finished solid is that box.
/// - The grooves' bottoms are 12 3/8 + 2 x 3/8 = 13 1/8 apart across and
///   15 7/8 + 3/4 = 16 5/8 apart along: 1/8 in more than the panel each
///   side, the room. The stiles' grooves run out through both of their
///   ends, so they are as long as the stiles, 20 3/8, past the panel's
///   16 3/8; the rails' grooves run the rails' length between the stiles,
///   12 3/8, the panel's width before it grows into the stiles.
#[test]
fn the_door_panel_is_one_rectangle_that_fits_its_grooves() {
    let cabinet = build();
    let document = &cabinet.document;
    let derived = derive(document, &Registry::builtin());
    let panel = cabinet.id("Door panel");
    let at = |text: &str| text.parse::<Length>().unwrap();

    let drawn = document.part(panel).unwrap();
    assert_eq!(drawn.length, at("15 7/8 in"));
    assert_eq!(drawn.width, Sizing::Own(at("12 3/8 in")));

    let shaped = &derived.parts[&panel];
    assert_eq!(shaped.blank.width, at("12 7/8 in"));
    assert_eq!(shaped.blank.length, at("16 3/8 in"));
    let blank = kerf_geom::Volume::from_nm3(
        i128::from(shaped.blank.width.nm())
            * i128::from(shaped.blank.length.nm())
            * i128::from(shaped.blank.thickness.nm()),
    );
    let finished = kerf_geom::measure(&shaped.solid).unwrap();
    assert!(finished.sound);
    assert_eq!(finished.pieces, 1);
    assert!(
        finished.volume.equals(blank),
        "{:?} {blank:?}",
        finished.volume
    );

    let grooves: Vec<_> = document
        .joints()
        .iter()
        .filter(|joint| joint.kind == "groove" && meets(&joint.meeting) == Some(panel))
        .collect();
    assert_eq!(grooves.len(), 4);
    for joint in grooves {
        let values = derived.joints[&joint.id].values.as_ref().unwrap();
        assert_eq!(values.length("depth"), Some(at("3/8 in")));
        assert_eq!(values.length("room"), Some(at("1/8 in")));
        assert_eq!(values.length("stop-low"), Some(Length::ZERO));
        assert_eq!(values.length("stop-high"), Some(Length::ZERO));
    }
    assert_eq!(
        shaped.blank.width.nm() + 2 * at("1/8 in").nm(),
        at("12 3/8 in").nm() + 2 * at("3/8 in").nm()
    );
    assert_eq!(
        shaped.blank.length.nm() + 2 * at("1/8 in").nm(),
        at("15 7/8 in").nm() + 2 * at("3/8 in").nm()
    );
}

/// No two finished parts share space, and every pair could be measured.
#[test]
fn no_two_finished_parts_run_into_each_other() {
    let cabinet = build();
    let document = &cabinet.document;
    let derived = derive(document, &Registry::builtin());
    let found = kerf_joints::clashes(document, &derived);
    assert_eq!(found.found, [], "{:?}", found.found);
    assert_eq!(found.unmeasured, [], "{:?}", found.unmeasured);
    assert_eq!(found.left_out, 0);
}

/// `shot` draws the saved file with all 32 parts in the picture.
#[test]
fn the_sample_is_drawn_with_every_part() {
    let folder = std::env::temp_dir().join(format!("kerf-cli-cabinet-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let picture = folder.join("cabinet.png");
    let output = kerf_cli(&["shot".as_ref(), sample().as_ref(), picture.as_ref()]);
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{complained}");
    let starts_with = format!(
        "wrote {}: 32 parts of {}, 1280 x 720, drawn by ",
        picture.display(),
        sample().display()
    );
    assert!(printed.starts_with(&starts_with), "{printed}");
    fs::remove_dir_all(&folder).unwrap();
}

/// Every stock and every species the saved cabinet holds is the built-in
/// catalogue's of the same key, field for field, its source line too: no
/// size in the file was typed into it.
#[test]
fn the_cabinet_holds_the_catalogues_stock_and_species_as_offered_today() {
    let document = kerf_io::load(sample()).unwrap();
    let keys: Vec<&str> = document
        .all_stock()
        .iter()
        .map(|stock| stock.id.as_str())
        .collect();
    assert_eq!(keys, ["hardwood-4/4", "plywood-1/4", "plywood-1/2"]);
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

/// What the lists say to buy and to make, against figures worked by hand.
///
/// - **Cherry**, by the board foot at the rough thickness of 4/4, 1 in,
///   width x length of each part in square inches:
///   sides 2 x 12 x 30 = 720; face-frame stiles 2 x 1 3/4 x 30 = 105;
///   top boards 7 1/32 x 21 1/2 + 6 25/32 x 21 1/2 = 296.97; door stiles
///   2 x 2 x 20 3/8 = 81.5; case top 11.76575 x 20 = 235.31 (its depth is
///   12 in less the back's 5.95 mm, 0.23425 in); base front 3 1/2 x 20 =
///   70; face-frame top and bottom rails 2 x 1 1/2 x 20 = 60; shelf
///   10.76575 x 18 7/8 = 203.20; web front rail 2 1/2 x 18 7/8 = 47.19;
///   case bottom 11.76575 x 18 3/8 = 216.20; base back 3 1/2 x 18 3/8 =
///   64.31; web back rail 2 1/2 x 18 3/8 = 45.94; middle rail 1 1/2 x
///   16 1/2 = 24.75; drawer front 4 7/8 x 16 3/8 = 79.83; door rails 2 x
///   2 1/4 x 14 7/8 = 66.94; base sides 2 x 3 1/2 x 12 13/16 = 89.69;
///   muntin 2 x 11.76575 = 23.53; runners 2 x 2 1/2 x 9.26575 = 46.33. In
///   all 2476.69 square inches, 1 in thick: 2476.69 / 144 = 17.199, shown
///   as 17.20 board feet.
/// - **Plywood**: the 1/2 in parts are one strip 4 1/4 in wide, the 1/4 in
///   parts one 19 1/8 in wide: one 48 x 96 sheet of each.
/// - **Biscuits**: along each 30 in stile the end ones 2 in in, 26 in
///   apart, and no more than 8 in between takes four gaps: 5 a side, 10.
/// - **Dowels**: each base-back corner 3 1/2 in wide, the end ones 13/16
///   in in, 1 7/8 apart with no whole 6 in between: 2 a corner, 4.
/// - **Dominos**: one at each end of the face frame's middle rail, 2.
/// - **Pocket screws**: 3 under each end of the case bottom, 6.
/// - **Also make**: a loose tenon where each runner meets the back rail,
///   2; a spline in each splined miter, 2.
#[test]
fn the_lists_say_what_the_hand_figures_say() {
    use kerf_io::shop::{Scope, cut_list, plan, shopping_list, table};
    let document = kerf_io::load(sample()).unwrap();
    let derived = derive(&document, &Registry::builtin());
    let list = cut_list(&document, &derived, &Scope::Project);
    let made = plan(&document, &derived, &Scope::Project);
    let shopping = shopping_list(&document, &made);
    let text = table::plain_text(&table::shopping_list(&document, &made, &shopping));
    assert!(
        text.contains("Cherry in all: 17.20 board feet in the parts"),
        "{text}"
    );
    assert!(text.contains("Fir plywood in all: 2 sheets"), "{text}");
    let counted = |all: &[kerf_io::shop::Accessories]| -> Vec<(&str, usize)> {
        all.iter().map(|each| (each.label, each.count)).collect()
    };
    assert_eq!(
        counted(&shopping.hardware),
        [
            ("biscuit", 10),
            ("dowel", 4),
            ("loose tenon", 2),
            ("pocket screw, #7 fine thread, Maxi-Loc head", 6),
        ]
    );
    assert_eq!(
        counted(&list.also_make),
        [("loose tenon", 2), ("spline", 2)]
    );
}
