// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sample workbench, `samples/workbench.kerf`.
//!
//! `docs/SPEC.md`, section 6.1, asks that "the simple workbench can be built
//! from unjoined parts": four legs, aprons, stretchers and a plywood top.
//! This test builds it through commands, from the catalogue's own stock,
//! checks where every part ends up against arithmetic done by hand, and
//! holds the result against the file kept in the repository.
//!
//! # The design
//!
//! The world's X runs along the bench, Y across it and Z up. The bench
//! stands on a footprint 60 in by 24 in with one corner at the origin.
//!
//! - **Layer "Base".** Four legs of 4x4, 35 1/4 in long, standing one at
//!   each corner of the footprint. Two long aprons and two long stretchers
//!   of 2x4 run along X between the legs, and two short aprons and two short
//!   stretchers run along Y between them. All eight stand on edge, flush
//!   with the outer faces of the legs. The aprons' top edges are level with
//!   the tops of the legs, and the stretchers' bottom edges are 6 in above
//!   the ground. Two cross rails of 2x4 run along Y between the two long
//!   aprons and butt against them, on edge, with their top edges level with
//!   the aprons'.
//! - **Layer "Top".** One piece of 3/4 plywood, 60 in long and 24 in wide,
//!   lying on the legs, the aprons and the cross rails.
//!
//! That is 15 parts. Milestone 1 left them unjoined, butting against each
//! other, as SPEC 6.1 asks; milestone 2 joins the frame:
//!
//! - **Joints.** A mortise and tenon wherever a frame member's end meets a
//!   leg or another member: each apron and stretcher into the two legs at
//!   its ends, and each cross rail into the two long aprons. That is 20.
//!   How each pair meets is found by `kerf_joints::detect`, and each joint
//!   is added through `Command::add_joint`. No part moves and no stored
//!   size changes: each rail's tenons are wood past its stored ends, so its
//!   length to cut is longer than its length between shoulders. Every value
//!   is the kind's default but one, the cross rails' tenon thickness, set
//!   at [`cross_rail_settings`] with the reason. The top is not joined: it
//!   is screwed down, and Kerf does not model screws.
//!
//! The cross rails are there for the top. Without them a sheet of 3/4
//! plywood would be held only around its edge, with 57 in clear between the
//! short aprons, and a bench top built that way sags and drums under work.
//! The two rails divide that length into three equal bays:
//!
//! - Between the inner faces of the short aprons: 60 - 1 1/2 - 1 1/2 =
//!   57 in.
//! - Less the two rails' own thickness: 57 - 1 1/2 - 1 1/2 = 54 in, and
//!   54 / 3 = 18 in for each bay.
//! - Each rail runs between the inner faces of the long aprons: 24 - 1 1/2
//!   - 1 1/2 = 21 in long.
//!
//! # Where the sizes come from
//!
//! The four sizes above are the design's own, written at [`Design`]. Every
//! other size is the stock's and is read from `kerf_catalog::Catalog` when
//! the test runs. No stock size is written in this file's code: what the
//! parts should fill is worked out as sums of the catalogue's sizes and the
//! design's.
//!
//! The comments do the same sums in figures, so that a person can follow
//! them and hold the saved file against them. Those figures are the
//! catalogue's rows as they read on 2026-12-26:
//!
//! - 4x4: 3 1/2 in wide and 3 1/2 in thick. 2x4: 3 1/2 in wide and 1 1/2 in
//!   thick. (`softwood.toml`: PS 20-25, Table 3, page 15, minimum dressed
//!   sizes, dry.)
//! - 3/4 plywood: anywhere from 18.65 mm to 19.45 mm thick, the least and
//!   the most a sanded panel of that performance category may measure. The
//!   top takes its sheet as it comes, and until a sheet is measured that is
//!   drawn at the least: 18.65 mm, a little under 3/4 in, which is
//!   19.05 mm. A sheet is 48 in by 96 in. (`sheet.toml`: PS 1-22, Table 10,
//!   page 44, and section 5.4, page 16.)
//!
//! One test, [`the_bench_measures_what_the_hand_figures_say`], holds a few
//! of those figures as written, so that the comments cannot drift from what
//! is built.
//!
//! # Writing the sample afresh
//!
//! The file is written by this test and by nothing else, and only when it
//! is told to:
//!
//! ```text
//! KERF_WRITE_SAMPLES=1 cargo test -p kerf-cli --test workbench
//! ```
//!
//! Do that on purpose: when the design here changes, when the catalogue
//! corrects a size the bench uses, or when the file format moves on. Then
//! read the difference before committing it.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::OnceLock;

use kerf_catalog::Catalog;
use kerf_core::{
    Axis, Command, Direction, Document, Layer, LayerId, Length, Orientation, Part, PartId,
    Placement, Point3, Setting, Side, Sizing, Square, Stock, StockId, Units, Value, size_notes,
};
use kerf_geom::{Contact, Extent, Which, contact, extent, overlaps};
use kerf_joints::{JointState, Registry, derive};

// ---------------------------------------------------------------------------
// Sizes
// ---------------------------------------------------------------------------

/// The sizes that are the design's choice. None is a stock size.
struct Design {
    /// The footprint along X: 60 in.
    length: Length,
    /// The footprint along Y: 24 in.
    depth: Length,
    /// How long a leg is: 35 1/4 in.
    leg: Length,
    /// From the ground to the bottom edge of a stretcher: 6 in.
    stretcher_up: Length,
}

fn design() -> Design {
    let inches = |text: &str| text.parse::<Length>().unwrap();
    Design {
        length: inches("60 in"),
        depth: inches("24 in"),
        leg: inches("35 1/4 in"),
        stretcher_up: inches("6 in"),
    }
}

/// The three kinds of stock the bench is cut from, as the catalogue lists
/// them, and the sizes they come at.
struct Wood {
    /// The 4x4 the legs are cut from.
    post: Stock,
    /// The 2x4 the aprons and stretchers are cut from.
    board: Stock,
    /// The 3/4 plywood the top is cut from.
    sheet: Stock,
    /// A leg across its width, which lies along X as it stands.
    leg_wide: Length,
    /// A leg across its thickness, which lies along Y as it stands.
    leg_thick: Length,
    /// A 2x4 across its width, which stands up when the 2x4 is on edge.
    rail_wide: Length,
    /// A 2x4 across its thickness.
    rail_thick: Length,
    /// The plywood through its thickness.
    top_thick: Length,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::builtin().unwrap())
}

fn wood() -> Wood {
    let stock = |key: &str| catalog().stock(&StockId::new(key)).unwrap().clone();
    let (post, board, sheet) = (stock("4x4"), stock("2x4"), stock("plywood-3/4"));
    // Dimension lumber comes at a set width and thickness. A sheet comes
    // within a range of thickness, and a part that takes it as it comes is
    // as thick as the least of it. `fixed` answers that size for both.
    let fixed = |stock: &Stock, side: Side| stock.side(side).fixed().unwrap();
    Wood {
        leg_wide: fixed(&post, Side::Width),
        leg_thick: fixed(&post, Side::Thickness),
        rail_wide: fixed(&board, Side::Width),
        rail_thick: fixed(&board, Side::Thickness),
        top_thick: fixed(&sheet, Side::Thickness),
        post,
        board,
        sheet,
    }
}

fn plus(one: Length, other: Length) -> Length {
    one.checked_add(other).unwrap()
}

fn less(from: Length, off: Length) -> Length {
    from.checked_sub(off).unwrap()
}

/// Half of a size. Every size halved here is an even number of nanometres,
/// so the half is exact; this fails if one is not.
fn half(size: Length) -> Length {
    assert_eq!(size.nm() % 2, 0, "{size} has no exact half");
    Length::from_nm(size.nm() / 2)
}

/// A third of a size. The one size divided here is a whole number of
/// nanometres three times over, so the third is exact; this fails if not.
fn third(size: Length) -> Length {
    assert_eq!(size.nm() % 3, 0, "{size} has no exact third");
    Length::from_nm(size.nm() / 3)
}

/// How long each of the three bays between the short aprons is, along X.
///
/// The clear length is the bench less a short apron's thickness at each
/// end, and the two cross rails take their own thickness out of it:
///   60 - 1 1/2 - 1 1/2 = 57      57 - 1 1/2 - 1 1/2 = 54      54 / 3 = 18
fn bay(design: &Design, wood: &Wood) -> Length {
    let clear = less(less(design.length, wood.rail_thick), wood.rail_thick);
    third(less(less(clear, wood.rail_thick), wood.rail_thick))
}

/// Where each cross rail's face nearer X = 0 is.
///
/// The first bay starts at the inner face of the short apron at X = 0:
///   1 1/2 + 18 = 19 1/2
/// and the second at the far face of the first rail:
///   19 1/2 + 1 1/2 = 21      21 + 18 = 39
/// The third bay then runs from 39 + 1 1/2 = 40 1/2 to 40 1/2 + 18 = 58 1/2,
/// which is the inner face of the far short apron, 60 - 1 1/2.
fn cross_rail_faces(design: &Design, wood: &Wood) -> [Length; 2] {
    let bay = bay(design, wood);
    let first = plus(wood.rail_thick, bay);
    let second = plus(plus(first, wood.rail_thick), bay);
    [first, second]
}

// ---------------------------------------------------------------------------
// Building the bench
// ---------------------------------------------------------------------------

/// A part stands square with the world when it is made: its length up. The
/// rails and the top lie down, each turned one of these three ways. A
/// part's own X is its width, its Y its thickness and its Z its length
/// (`docs/adr/0001-frames-and-the-grid.md`), and a facing names the world
/// direction of its X and its Y; its Z follows by the right-hand rule.
///
/// On edge along X: the width stands up (+Z) and the thickness lies along
/// -Y, so the length runs along Z x -Y = +X.
fn on_edge_along_x() -> Square {
    Square::new(Direction::plus(Axis::Z), Direction::minus(Axis::Y)).unwrap()
}

/// On edge along Y: the width stands up (+Z) and the thickness lies along
/// +X, so the length runs along Z x X = +Y.
fn on_edge_along_y() -> Square {
    Square::new(Direction::plus(Axis::Z), Direction::plus(Axis::X)).unwrap()
}

/// Flat along X: the width lies along +Y and the thickness stands up (+Z),
/// so the length runs along Y x Z = +X.
fn flat_along_x() -> Square {
    Square::new(Direction::plus(Axis::Y), Direction::plus(Axis::Z)).unwrap()
}

/// The bench, and the numbers of its parts by what they are.
struct Bench {
    document: Document,
    /// At the corners (low X, low Y), (high X, low Y), (low X, high Y) and
    /// (high X, high Y), in that order.
    legs: [PartId; 4],
    /// Along X, at low Y and at high Y.
    long_aprons: [PartId; 2],
    /// Along Y, at low X and at high X.
    short_aprons: [PartId; 2],
    /// Along X, at low Y and at high Y.
    long_stretchers: [PartId; 2],
    /// Along Y, at low X and at high X.
    short_stretchers: [PartId; 2],
    /// Along Y between the long aprons, the one nearer X = 0 first.
    cross_rails: [PartId; 2],
    top: PartId,
}

impl Bench {
    /// The eight parts that run between two legs, each with the two legs at
    /// its ends (as places in `legs`) and the axis it runs along.
    fn rails(&self) -> [(PartId, [usize; 2], Axis); 8] {
        let along_x =
            |rails: [PartId; 2]| [(rails[0], [0, 1], Axis::X), (rails[1], [2, 3], Axis::X)];
        let along_y =
            |rails: [PartId; 2]| [(rails[0], [0, 2], Axis::Y), (rails[1], [1, 3], Axis::Y)];
        let [a, b] = along_x(self.long_aprons);
        let [c, d] = along_y(self.short_aprons);
        let [e, f] = along_x(self.long_stretchers);
        let [g, h] = along_y(self.short_stretchers);
        [a, b, c, d, e, f, g, h]
    }

    fn aprons(&self) -> [PartId; 4] {
        let ([a, b], [c, d]) = (self.long_aprons, self.short_aprons);
        [a, b, c, d]
    }

    fn stretchers(&self) -> [PartId; 4] {
        let ([a, b], [c, d]) = (self.long_stretchers, self.short_stretchers);
        [a, b, c, d]
    }

    /// The exact box a part fills in the world.
    fn fills(&self, part: PartId) -> Extent {
        let size = self.document.size_of(part).unwrap();
        extent(size, &self.document.part(part).unwrap().placement).unwrap()
    }
}

/// One part to add to the bench.
struct New<'a> {
    name: &'a str,
    stock: &'a Stock,
    layer: LayerId,
    length: Length,
    /// The part's own width, for stock that does not settle one.
    width: Option<Length>,
    placement: Placement,
}

/// Adds one part to the bench through `Command::place`, which also brings
/// its stock and its species into the project the first time each is used.
/// The species is the one the project gives a new part of that stock.
fn place(document: &mut Document, new: New) -> PartId {
    let id = document.next_part_id();
    let species = document.species_for(new.stock);
    let mut part = Part::of_stock(
        id,
        new.name,
        new.stock,
        species.clone(),
        new.layer,
        new.placement,
    );
    part.length = new.length;
    if let Some(width) = new.width {
        part.width = Sizing::Own(width);
    }
    let species = catalog().species(&species).unwrap();
    let command = Command::place(document, part, new.stock, species);
    document.apply(command).unwrap();
    id
}

/// Builds the bench. Where a part stands is given as the middle of its
/// bottom end, which is the origin of a part's own frame: for a leg the
/// middle of its foot, for a rail the middle of the end it starts from, for
/// the top the middle of its end at X = 0.
fn build() -> Bench {
    let (design, wood) = (design(), wood());
    let zero = Length::ZERO;
    let mut document = Document::empty(
        Units::FractionalInches,
        catalog().default_species().clone(),
        "Base",
    )
    .unwrap();
    let base = document.layers()[0].id;
    let top_layer = document.next_layer_id();
    document
        .apply(Command::add_layer(&document, Layer::new(top_layer, "Top")))
        .unwrap();

    let square = |facing: Square, at: [Length; 3]| Placement {
        origin: Point3::new(at[0], at[1], at[2]),
        orientation: Orientation::from_square(facing),
    };

    // A leg's foot is centred half its width in from the end of the bench
    // and half its thickness in from the side.
    //   near the origin: 3 1/2 / 2 = 1 3/4 in along X, and the same along Y
    //   at the far end: 60 - 1 3/4 = 58 1/4 in; at the far side: 24 - 1 3/4
    //   = 22 1/4 in
    let leg_x = [
        half(wood.leg_wide),
        less(design.length, half(wood.leg_wide)),
    ];
    let leg_y = [
        half(wood.leg_thick),
        less(design.depth, half(wood.leg_thick)),
    ];
    let mut leg = |x: Length, y: Length| {
        place(
            &mut document,
            New {
                name: "Leg",
                stock: &wood.post,
                layer: base,
                length: design.leg,
                width: None,
                placement: square(Square::IDENTITY, [x, y, zero]),
            },
        )
    };
    let legs = [
        leg(leg_x[0], leg_y[0]),
        leg(leg_x[1], leg_y[0]),
        leg(leg_x[0], leg_y[1]),
        leg(leg_x[1], leg_y[1]),
    ];

    // A long rail runs from the inner face of one leg to the inner face of
    // the next: 60 - 3 1/2 - 3 1/2 = 53 in. It starts at X = 3 1/2 in. Its
    // thickness is centred 1 1/2 / 2 = 3/4 in in from the side of the bench:
    // Y = 3/4 in, and 24 - 3/4 = 23 1/4 in at the far side.
    let long = less(less(design.length, wood.leg_wide), wood.leg_wide);
    let long_y = [
        half(wood.rail_thick),
        less(design.depth, half(wood.rail_thick)),
    ];
    // A short rail likewise: 24 - 3 1/2 - 3 1/2 = 17 in, starting at Y =
    // 3 1/2 in, centred at X = 3/4 in and at 60 - 3/4 = 59 1/4 in.
    let short = less(less(design.depth, wood.leg_thick), wood.leg_thick);
    let short_x = [
        half(wood.rail_thick),
        less(design.length, half(wood.rail_thick)),
    ];
    // A rail on edge is as tall as it is wide, and its origin is half way
    // up it. An apron's top edge is level with the legs' tops: 35 1/4 -
    // 3 1/2 / 2 = 33 1/2 in. A stretcher's bottom edge is 6 in up: 6 +
    // 3 1/2 / 2 = 7 3/4 in.
    let apron_z = less(design.leg, half(wood.rail_wide));
    let stretcher_z = plus(design.stretcher_up, half(wood.rail_wide));

    // The two long rails at one height, then the two short ones.
    let mut rails = |long_name: &str, short_name: &str, z: Length| {
        let mut rail = |name: &str, length: Length, facing: Square, at: [Length; 3]| {
            place(
                &mut document,
                New {
                    name,
                    stock: &wood.board,
                    layer: base,
                    length,
                    width: None,
                    placement: square(facing, at),
                },
            )
        };
        let along_x =
            long_y.map(|y| rail(long_name, long, on_edge_along_x(), [wood.leg_wide, y, z]));
        let along_y =
            short_x.map(|x| rail(short_name, short, on_edge_along_y(), [x, wood.leg_thick, z]));
        (along_x, along_y)
    };
    let (long_aprons, short_aprons) = rails("Long apron", "Short apron", apron_z);
    let (long_stretchers, short_stretchers) =
        rails("Long stretcher", "Short stretcher", stretcher_z);

    // A cross rail runs from the inner face of one long apron to the inner
    // face of the other: 24 - 1 1/2 - 1 1/2 = 21 in, starting at Y =
    // 1 1/2 in. It stands on edge at the aprons' height, and its thickness
    // is centred 3/4 in past its face nearer X = 0: 19 1/2 + 3/4 = 20 1/4 in
    // and 39 + 3/4 = 39 3/4 in.
    let across = less(less(design.depth, wood.rail_thick), wood.rail_thick);
    let cross_rails = cross_rail_faces(&design, &wood).map(|face| {
        place(
            &mut document,
            New {
                name: "Cross rail",
                stock: &wood.board,
                layer: base,
                length: across,
                width: None,
                placement: square(
                    on_edge_along_y(),
                    [plus(face, half(wood.rail_thick)), wood.rail_thick, apron_z],
                ),
            },
        )
    });

    // The top covers the footprint. It starts at X = 0, is centred across
    // the bench at 24 / 2 = 12 in, and lies on the legs: its middle is half
    // its thickness above their tops. 35 1/4 in is 895.35 mm, and 895.35 +
    // 18.65 / 2 = 904.675 mm. A sheet does not settle a part's width: the
    // top is as wide as the bench is deep. It is added last, so that the
    // base's parts stand together in the file.
    let top = place(
        &mut document,
        New {
            name: "Top",
            stock: &wood.sheet,
            layer: top_layer,
            length: design.length,
            width: Some(design.depth),
            placement: square(
                flat_along_x(),
                [
                    zero,
                    half(design.depth),
                    plus(design.leg, half(wood.top_thick)),
                ],
            ),
        },
    );

    let mut bench = Bench {
        document,
        legs,
        long_aprons,
        short_aprons,
        long_stretchers,
        short_stretchers,
        cross_rails,
        top,
    };
    join(&mut bench);
    bench
}

/// The kind every joint of the bench is: a key a file names it by.
const MORTISE_AND_TENON: &str = "mortise-and-tenon";

/// Each place where a frame member's end meets a leg or another member,
/// as (the member whose end it is, the part it meets): each apron and
/// stretcher into the two legs at its ends, the one it starts from first,
/// then each cross rail into the two long aprons. 8 x 2 + 2 x 2 = 20.
fn joined_pairs(bench: &Bench) -> Vec<(PartId, PartId)> {
    let mut pairs = Vec::new();
    for (rail, ends, _) in bench.rails() {
        for place in ends {
            pairs.push((rail, bench.legs[place]));
        }
    }
    for rail in bench.cross_rails {
        for apron in bench.long_aprons {
            pairs.push((rail, apron));
        }
    }
    pairs
}

/// Joins the bench: a mortise and tenon at each of [`joined_pairs`], laid
/// out as `kerf_joints::detect` finds the two parts to meet, added through
/// `Command::add_joint`. The top is not joined: it is screwed down, and
/// Kerf does not model screws.
fn join(bench: &mut Bench) {
    let registry = Registry::builtin();
    let kind = registry.kind(MORTISE_AND_TENON).unwrap();
    for (member, meets) in joined_pairs(bench) {
        let document = &mut bench.document;
        let meeting = kerf_joints::detect(document, member, meets)
            .unwrap_or_else(|why| panic!("{member} and {meets}: {}", why.show(document)));
        let mut joint = kerf_joints::new_joint(document, kind, meeting);
        if bench.cross_rails.contains(&member) {
            joint.settings = cross_rail_settings();
        }
        let command = Command::add_joint(document, joint);
        document.apply(command).unwrap();
    }
}

/// The one value the bench sets: each cross rail's tenon is 3/16 in thick.
/// Every other value of every joint is the kind's own default.
///
/// Why. The kind runs the mortise's long side along the grain of the part
/// it is cut in. A long apron's grain runs along X, and so does a cross
/// rail's thickness of 1 1/2 in, so the tenon's width runs across that:
/// half of it, 3/4 in. Its thickness then runs up the rail's 3 1/2 in, and
/// is a third of the smaller of the rail's 3 1/2 and the apron's 3 1/2,
/// 1 1/6 in, rounded down to 1 1/8 and held to no more than the width:
/// 3/4 in. The apron is only 1 1/2 in deep, and the kind keeps a quarter of
/// that behind a blind tenon, so the tenon is at most 1 1/2 x 3/4 = 1 1/8
/// in long. Five times 3/4 is 3 3/4 in, so with the defaults the joint
/// warns that the tenon goes in less than five times its thickness.
///
/// The thickest tenon that is five times as long and still leaves the
/// quarter is 1 1/8 / 5 = 0.225 in, which on the 1/16 in grid is 3/16 in.
/// Its length is then worked out as 5 x 3/16 = 15/16 in, which leaves
/// 1 1/2 - 15/16 = 9/16 in behind it, more than a quarter of 1 1/2 (3/8);
/// and its width of 3/4 is four times its thickness, under the six at which
/// the kind warns. One value set, and no warning. Making it a through tenon
/// as well would allow 1/4 in, but that is two values.
fn cross_rail_settings() -> Vec<Setting> {
    vec![Setting::new(
        "thickness",
        Value::Length("3/16 in".parse().unwrap()),
    )]
}

// ---------------------------------------------------------------------------
// The file in the repository
// ---------------------------------------------------------------------------

/// The variable that tells this test to write the sample afresh. It must be
/// set to `1`.
const WRITE: &str = "KERF_WRITE_SAMPLES";

/// The sample's path: `samples/workbench.kerf` at the repository's root,
/// which is two folders above this crate's. If [`WRITE`] says so, the first
/// call writes the file afresh from [`build`]. Every test that reads the
/// file comes through here, so none reads it before it is written.
fn sample() -> &'static Path {
    static SAMPLE: OnceLock<PathBuf> = OnceLock::new();
    SAMPLE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let file = root.join("samples").join("workbench.kerf");
        if std::env::var_os(WRITE).is_some_and(|value| value == "1") {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            kerf_io::save(&file, &build().document).unwrap();
        }
        file
    })
}

/// Runs the program.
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

/// A box from its lowest corner to its highest.
fn from_to(min: [Length; 3], max: [Length; 3]) -> Extent {
    Extent {
        min: Point3::new(min[0], min[1], min[2]),
        max: Point3::new(max[0], max[1], max[2]),
    }
}

/// 4 legs + 4 aprons + 4 stretchers + 2 cross rails = 14 parts in "Base",
/// and 1 top in "Top": 15. The legs are 4x4, the 8 rails and the 2 cross
/// rails 2x4, which is 10, and the top 3/4 plywood, and the project holds a
/// copy of each of those three and of nothing else. Every part is of the
/// species the project gives a new part of its stock: the catalogue's usual
/// softwood for the lumber, which is sold in it, and the first face the
/// plywood is sold with.
#[test]
fn the_bench_is_fifteen_parts_in_two_layers_from_three_kinds_of_stock() {
    let bench = build();
    let document = &bench.document;
    assert_eq!(document.parts().len(), 15);
    assert_eq!(document.units(), Units::FractionalInches);

    let layers: Vec<(&str, usize)> = document
        .layers()
        .iter()
        .map(|layer| (layer.name.as_str(), document.parts_in(layer.id).count()))
        .collect();
    assert_eq!(layers, [("Base", 14), ("Top", 1)]);

    let cut_from = |key: &str| {
        document
            .parts()
            .iter()
            .filter(|part| part.stock.as_str() == key)
            .map(|part| part.id)
            .collect::<Vec<_>>()
    };
    let kinds: Vec<&str> = document
        .all_stock()
        .iter()
        .map(|stock| stock.id.as_str())
        .collect();
    assert_eq!(kinds, ["4x4", "2x4", "plywood-3/4"]);
    assert_eq!(cut_from("4x4"), bench.legs);
    let mut rails: Vec<PartId> = bench.rails().iter().map(|(rail, _, _)| *rail).collect();
    rails.extend(bench.cross_rails);
    rails.sort();
    assert_eq!(rails.len(), 10);
    assert_eq!(cut_from("2x4"), rails);
    assert_eq!(cut_from("plywood-3/4"), [bench.top]);

    // The project's copy of each stock is the catalogue's own entry.
    for stock in document.all_stock() {
        assert_eq!(Some(stock), catalog().stock(&stock.id));
    }
    let softwood = &catalog().default_species().id;
    let wood = wood();
    let face = &wood.sheet.species[0];
    for part in document.parts() {
        let expected = if part.id == bench.top { face } else { softwood };
        assert_eq!(&part.species, expected, "{}", part.id);
    }

    let names: Vec<&str> = document
        .parts()
        .iter()
        .map(|part| part.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Leg",
            "Leg",
            "Leg",
            "Leg",
            "Long apron",
            "Long apron",
            "Short apron",
            "Short apron",
            "Long stretcher",
            "Long stretcher",
            "Short stretcher",
            "Short stretcher",
            "Cross rail",
            "Cross rail",
            "Top",
        ]
    );
    // The cross rails are part of the base, not of the top.
    let base = document.layers()[0].id;
    for rail in bench.cross_rails {
        assert_eq!(document.part(rail).unwrap().layer, base);
    }
}

/// Every part fills the box worked out here from the catalogue's sizes and
/// the design's, face by face. Beside each sum is the same sum in figures,
/// in inches unless it says otherwise.
///
/// The boxes are worked from whole sizes and the faces they lie against.
/// [`build`] places each part by the middle of one of its ends and a
/// facing. The two meet in `kerf_geom::extent`, so a part that is turned
/// the wrong way, or set half a thickness off, does not fill its box.
#[test]
fn every_part_fills_the_box_worked_out_from_the_catalogues_sizes() {
    let (bench, design, wood) = (build(), design(), wood());
    let zero = Length::ZERO;
    let (length, depth, height) = (design.length, design.depth, design.leg);

    // The far legs start a leg short of the far end and the far side.
    //   60 - 3 1/2 = 56 1/2      24 - 3 1/2 = 20 1/2
    let far_leg_x = less(length, wood.leg_wide);
    let far_leg_y = less(depth, wood.leg_thick);
    // The far rails start a rail's thickness short of the far side and end.
    //   24 - 1 1/2 = 22 1/2      60 - 1 1/2 = 58 1/2
    let far_rail_y = less(depth, wood.rail_thick);
    let far_rail_x = less(length, wood.rail_thick);
    // An apron hangs its own width down from the legs' tops, and a
    // stretcher stands its own width up from 6 in.
    //   35 1/4 - 3 1/2 = 31 3/4      6 + 3 1/2 = 9 1/2
    let apron_low = less(height, wood.rail_wide);
    let stretcher_low = design.stretcher_up;
    let stretcher_high = plus(design.stretcher_up, wood.rail_wide);
    // The top lies on the legs and is as thick as its sheet.
    //   35 1/4 in = 895.35 mm      895.35 + 18.65 = 914 mm
    let top_high = plus(height, wood.top_thick);
    // Each cross rail's face nearer X = 0, a bay past the face before it.
    //   1 1/2 + 18 = 19 1/2      19 1/2 + 1 1/2 + 18 = 39
    let cross = cross_rail_faces(&design, &wood);

    // A long rail between the legs along X, at the low side or the far one.
    //   X: 3 1/2 to 56 1/2      Y: 0 to 1 1/2, or 22 1/2 to 24
    let long = |far: bool, low: Length, high: Length| {
        let (from, to) = if far {
            (far_rail_y, depth)
        } else {
            (zero, wood.rail_thick)
        };
        from_to([wood.leg_wide, from, low], [far_leg_x, to, high])
    };
    // A short rail between the legs along Y, at the near end or the far.
    //   X: 0 to 1 1/2, or 58 1/2 to 60      Y: 3 1/2 to 20 1/2
    let short = |far: bool, low: Length, high: Length| {
        let (from, to) = if far {
            (far_rail_x, length)
        } else {
            (zero, wood.rail_thick)
        };
        from_to([from, wood.leg_thick, low], [to, far_leg_y, high])
    };

    let expected = [
        // The legs: 3 1/2 by 3 1/2, from the ground to 35 1/4.
        //   X: 0 to 3 1/2, or 56 1/2 to 60      Y: 0 to 3 1/2, or 20 1/2 to 24
        (
            bench.legs[0],
            from_to([zero, zero, zero], [wood.leg_wide, wood.leg_thick, height]),
        ),
        (
            bench.legs[1],
            from_to([far_leg_x, zero, zero], [length, wood.leg_thick, height]),
        ),
        (
            bench.legs[2],
            from_to([zero, far_leg_y, zero], [wood.leg_wide, depth, height]),
        ),
        (
            bench.legs[3],
            from_to([far_leg_x, far_leg_y, zero], [length, depth, height]),
        ),
        // The aprons: Z from 31 3/4 to 35 1/4.
        (bench.long_aprons[0], long(false, apron_low, height)),
        (bench.long_aprons[1], long(true, apron_low, height)),
        (bench.short_aprons[0], short(false, apron_low, height)),
        (bench.short_aprons[1], short(true, apron_low, height)),
        // The stretchers: Z from 6 to 9 1/2.
        (
            bench.long_stretchers[0],
            long(false, stretcher_low, stretcher_high),
        ),
        (
            bench.long_stretchers[1],
            long(true, stretcher_low, stretcher_high),
        ),
        (
            bench.short_stretchers[0],
            short(false, stretcher_low, stretcher_high),
        ),
        (
            bench.short_stretchers[1],
            short(true, stretcher_low, stretcher_high),
        ),
        // The cross rails: between the long aprons' inner faces, at the
        // aprons' height, each as thick along X as a 2x4.
        //   X: 19 1/2 to 21, or 39 to 40 1/2      Y: 1 1/2 to 22 1/2
        //   Z: 31 3/4 to 35 1/4
        (
            bench.cross_rails[0],
            from_to(
                [cross[0], wood.rail_thick, apron_low],
                [plus(cross[0], wood.rail_thick), far_rail_y, height],
            ),
        ),
        (
            bench.cross_rails[1],
            from_to(
                [cross[1], wood.rail_thick, apron_low],
                [plus(cross[1], wood.rail_thick), far_rail_y, height],
            ),
        ),
        // The top: the whole footprint, from 895.35 mm to 914 mm up.
        (
            bench.top,
            from_to([zero, zero, height], [length, depth, top_high]),
        ),
    ];
    assert_eq!(expected.len(), 15);
    for (part, by_hand) in expected {
        assert_eq!(bench.fills(part), by_hand, "{part}");
    }

    // Every leg stands on the ground, nothing reaches below it, and nothing
    // reaches past the footprint or above the top's upper face.
    for leg in bench.legs {
        assert_eq!(bench.fills(leg).min.z, zero, "{leg}");
    }
    let whole = from_to([zero, zero, zero], [length, depth, top_high]);
    for part in bench.document.parts() {
        let fills = bench.fills(part.id);
        for axis in Axis::ALL {
            assert!(
                fills.min.along(axis) >= whole.min.along(axis)
                    && fills.max.along(axis) <= whole.max.along(axis),
                "{} reaches outside the bench",
                part.id
            );
        }
    }
}

/// A few of the figures in the comments above, as written, so that the
/// comments cannot drift from the bench. Each is a size a person could
/// check with a tape on the finished bench, and none is a stock size.
///
/// - A long rail is 60 - 3 1/2 - 3 1/2 = 53 in, a short one 24 - 3 1/2 -
///   3 1/2 = 17 in.
/// - A cross rail is 24 - 1 1/2 - 1 1/2 = 21 in long. The clear length
///   between the short aprons is 60 - 1 1/2 - 1 1/2 = 57 in, the two rails
///   take 1 1/2 in each, and (57 - 3) / 3 = 18 in is left for each of three
///   bays. So along X the rails' faces are at 1 1/2 + 18 = 19 1/2, 19 1/2 +
///   1 1/2 = 21, 21 + 18 = 39 and 39 + 1 1/2 = 40 1/2 in, and the last bay
///   ends at 40 1/2 + 18 = 58 1/2 in, the far short apron's inner face.
/// - The underside of the aprons is 35 1/4 - 3 1/2 = 31 3/4 in from the
///   ground, and the top edge of the stretchers 6 + 3 1/2 = 9 1/2 in.
/// - The bench is 35 1/4 in + 18.65 mm high. 35 1/4 x 25.4 = 895.35 mm, and
///   895.35 + 18.65 = 914 mm. That is 0.4 mm under 36 in (914.4 mm): the
///   top is drawn at the least a sanded 3/4 panel may measure, not at
///   3/4 in, until its sheet is measured.
///
/// If the catalogue corrects a size, these figures and the comments are
/// worked again by hand, and the sample is written afresh.
#[test]
fn the_bench_measures_what_the_hand_figures_say() {
    let bench = build();
    let length_of = |part: PartId| bench.document.part(part).unwrap().length;
    let is = |text: &str| text.parse::<Length>().unwrap();

    for leg in bench.legs {
        assert_eq!(length_of(leg), is("35 1/4 in"));
    }
    for rail in bench.long_aprons.into_iter().chain(bench.long_stretchers) {
        assert_eq!(length_of(rail), is("53 in"));
    }
    for rail in bench.short_aprons.into_iter().chain(bench.short_stretchers) {
        assert_eq!(length_of(rail), is("17 in"));
    }
    assert_eq!(length_of(bench.top), is("60 in"));
    assert_eq!(
        bench.document.part(bench.top).unwrap().width,
        Sizing::Own(is("24 in"))
    );

    let faces = [("19 1/2 in", "21 in"), ("39 in", "40 1/2 in")];
    for (rail, (near, far)) in bench.cross_rails.into_iter().zip(faces) {
        assert_eq!(length_of(rail), is("21 in"));
        let fills = bench.fills(rail);
        assert_eq!((fills.min.x, fills.max.x), (is(near), is(far)), "{rail}");
        assert_eq!(
            (fills.min.y, fills.max.y),
            (is("1 1/2 in"), is("22 1/2 in"))
        );
        assert_eq!(
            (fills.min.z, fills.max.z),
            (is("31 3/4 in"), is("35 1/4 in"))
        );
    }
    // The three bays, from the inner face of one short apron to the inner
    // face of the other, are 18 in each.
    let [near_apron, far_apron] = bench.short_aprons.map(|apron| bench.fills(apron));
    let [first, second] = bench.cross_rails.map(|rail| bench.fills(rail));
    for (from, to) in [
        (near_apron.max.x, first.min.x),
        (first.max.x, second.min.x),
        (second.max.x, far_apron.min.x),
    ] {
        assert_eq!(less(to, from), is("18 in"));
    }

    for apron in bench.aprons() {
        assert_eq!(bench.fills(apron).min.z, is("31 3/4 in"));
    }
    for stretcher in bench.stretchers() {
        assert_eq!(bench.fills(stretcher).min.z, is("6 in"));
        assert_eq!(bench.fills(stretcher).max.z, is("9 1/2 in"));
    }
    assert_eq!(bench.fills(bench.top).max.z, is("914 mm"));
}

/// No two of the 15 parts share space: 15 x 14 / 2 = 105 pairs, each tried.
#[test]
fn no_two_parts_pass_through_each_other() {
    let bench = build();
    let parts = bench.document.parts();
    let mut pairs = 0;
    for (index, one) in parts.iter().enumerate() {
        for other in &parts[index + 1..] {
            pairs += 1;
            assert!(
                !overlaps(bench.fills(one.id), bench.fills(other.id)),
                "{} and {} pass through each other",
                one.id,
                other.id
            );
        }
    }
    assert_eq!(pairs, 105);
}

/// Each apron and each stretcher butts against the two legs at its ends and
/// against no other leg, and where it meets a leg the whole of its end lies
/// on the leg's face.
///
/// A rail's end is the face of its box across the axis it runs along. The
/// rectangle the rail and the leg share must be that whole face: the same
/// plane, and the rail's own reach along the two other axes. At the end the
/// rail starts from, the leg is on the low side of the plane; at its far end
/// the rail is.
#[test]
fn each_apron_and_stretcher_butts_the_two_legs_at_its_ends() {
    let bench = build();
    for (rail, ends, along) in bench.rails() {
        let fills = bench.fills(rail);
        let touched: Vec<(usize, Contact)> = (0..4)
            .filter_map(|place| {
                contact(fills, bench.fills(bench.legs[place])).map(|found| (place, found))
            })
            .collect();
        let legs: Vec<usize> = touched.iter().map(|(place, _)| *place).collect();
        assert_eq!(legs, ends, "{rail} touches legs {legs:?}");

        // The first of the two legs is at the end the rail starts from.
        let planes = [fills.min.along(along), fills.max.along(along)];
        let low_sides = [Which::Other, Which::One];
        for (((_, found), plane), low) in touched.iter().zip(planes).zip(low_sides) {
            assert_eq!(found.axis, along, "{rail}");
            assert_eq!(found.plane, plane, "{rail}");
            assert_eq!(found.low, low, "{rail}");
            assert_eq!(found.min, fills.min.with(along, plane), "{rail}");
            assert_eq!(found.max, fills.max.with(along, plane), "{rail}");
        }
    }
}

/// Each cross rail butts against the two long aprons, with the whole of
/// its end on the apron's inner face, carries the top on the whole of its
/// upper edge, and touches nothing else: no leg, no short apron, no
/// stretcher and not the other cross rail.
///
/// A cross rail runs along Y. Its end nearer Y = 0 is at 1 1/2 in, the
/// inner face of the long apron there, which is on the low side of that
/// plane; its far end is at 24 - 1 1/2 = 22 1/2 in, where the rail is on
/// the low side. A rail that is cut short reaches one apron at the most,
/// and one that is cut long passes into an apron.
#[test]
fn each_cross_rail_butts_the_two_long_aprons_and_carries_the_top() {
    let bench = build();
    let height = design().leg;
    for rail in bench.cross_rails {
        let fills = bench.fills(rail);
        let planes = [fills.min.y, fills.max.y];
        let low_sides = [Which::Other, Which::One];
        for ((apron, plane), low) in bench.long_aprons.into_iter().zip(planes).zip(low_sides) {
            let found = contact(fills, bench.fills(apron))
                .unwrap_or_else(|| panic!("{rail} does not reach {apron}"));
            assert_eq!(found.axis, Axis::Y, "{rail}");
            assert_eq!(found.plane, plane, "{rail}");
            assert_eq!(found.low, low, "{rail}");
            assert_eq!(found.min, fills.min.with(Axis::Y, plane), "{rail}");
            assert_eq!(found.max, fills.max.with(Axis::Y, plane), "{rail}");
        }

        let found = contact(bench.fills(bench.top), fills)
            .unwrap_or_else(|| panic!("the top is not on {rail}"));
        assert_eq!(found.axis, Axis::Z, "{rail}");
        assert_eq!(found.plane, height, "{rail}");
        assert_eq!(found.low, Which::Other, "{rail}");
        assert_eq!(found.min, fills.min.with(Axis::Z, height), "{rail}");
        assert_eq!(found.max, fills.max, "{rail}");

        let touched: BTreeSet<PartId> = bench
            .document
            .parts()
            .iter()
            .filter(|other| other.id != rail)
            .filter(|other| contact(fills, bench.fills(other.id)).is_some())
            .map(|other| other.id)
            .collect();
        let [near, far] = bench.long_aprons;
        assert_eq!(touched, BTreeSet::from([near, far, bench.top]), "{rail}");
    }
}

/// The top lies on all four legs, all four aprons and both cross rails:
/// against each, the shared plane is the top of the legs, the top is the
/// upper of the two, and the shared rectangle is the whole upper face of
/// the leg, apron or rail, since the top covers the footprint. It touches
/// no stretcher.
///
/// And these are all the places where parts touch: 8 rails x 2 legs = 16,
/// the top on 4 legs and 4 aprons = 8, each of the 2 cross rails on the 2
/// long aprons = 4, and the top on the 2 cross rails = 2, which is 30 pairs
/// of the 105. Nothing else is against anything: no leg touches another
/// leg, and no apron or stretcher another one.
#[test]
fn the_top_lies_on_all_four_legs_all_four_aprons_and_both_cross_rails() {
    let bench = build();
    let top = bench.fills(bench.top);
    let height = design().leg;
    for under in bench
        .legs
        .into_iter()
        .chain(bench.aprons())
        .chain(bench.cross_rails)
    {
        let fills = bench.fills(under);
        let found = contact(top, fills).unwrap_or_else(|| panic!("the top is not on {under}"));
        assert_eq!(found.axis, Axis::Z, "{under}");
        assert_eq!(found.plane, height, "{under}");
        assert_eq!(found.low, Which::Other, "{under}");
        assert_eq!(found.min, fills.min.with(Axis::Z, height), "{under}");
        assert_eq!(found.max, fills.max, "{under}");
    }
    for stretcher in bench.stretchers() {
        assert_eq!(contact(top, bench.fills(stretcher)), None, "{stretcher}");
    }

    let pair = |one: PartId, other: PartId| (one.min(other), one.max(other));
    let mut expected = BTreeSet::new();
    for (rail, ends, _) in bench.rails() {
        for place in ends {
            expected.insert(pair(rail, bench.legs[place]));
        }
    }
    for under in bench.legs.into_iter().chain(bench.aprons()) {
        expected.insert(pair(under, bench.top));
    }
    assert_eq!(expected.len(), 24);
    for rail in bench.cross_rails {
        for apron in bench.long_aprons {
            expected.insert(pair(rail, apron));
        }
        expected.insert(pair(rail, bench.top));
    }
    assert_eq!(expected.len(), 30);

    let parts = bench.document.parts();
    let mut touching = BTreeSet::new();
    for (index, one) in parts.iter().enumerate() {
        for other in &parts[index + 1..] {
            if contact(bench.fills(one.id), bench.fills(other.id)).is_some() {
                touching.insert(pair(one.id, other.id));
            }
        }
    }
    assert_eq!(touching, expected);
}

/// Every part can be cut from its stock as the catalogue lists it, so
/// nothing about its size needs saying.
///
/// - The top is no wider than a sheet and no longer than one: 24 in of 48,
///   and 60 in of 96. Its thickness is the sheet's.
/// - The rails and the cross rails, cut long enough for their tenons, are
///   no longer than the longest 2x4 the catalogue lists, and take the
///   2x4's width and thickness as they come.
/// - The catalogue lists no lengths for a 4x4, so the legs' length cannot
///   be held against one.
///
/// Since the bench has joints, the size notes are judged on each part's
/// blank, the wood it is cut from (`docs/adr/0013-what-a-joint-does-to-a-part.md`),
/// as well as on its stored sizes.
#[test]
fn every_part_can_be_cut_from_its_stock_as_it_comes() {
    let (bench, design, wood) = (build(), design(), wood());
    let document = &bench.document;

    let sheet_wide = wood.sheet.width.most().unwrap();
    let sheet_long = wood.sheet.longest().unwrap();
    assert!(design.depth <= sheet_wide && design.length <= sheet_long);
    let top = document.part(bench.top).unwrap();
    assert_eq!(
        (top.width, top.thickness),
        (Sizing::Own(design.depth), Sizing::Stock)
    );

    let derived = derive(document, &Registry::builtin());
    let longest_board = wood.board.longest().unwrap();
    let rails = bench.rails().map(|(rail, _, _)| rail);
    for rail in rails.into_iter().chain(bench.cross_rails) {
        let blank = derived.parts[&rail].blank;
        let rail = document.part(rail).unwrap();
        assert!(rail.length < blank.length && blank.length <= longest_board);
        assert_eq!((rail.width, rail.thickness), (Sizing::Stock, Sizing::Stock));
    }
    assert_eq!(wood.post.longest(), None);

    for part in document.parts() {
        let stock = document.stock(&part.stock).unwrap();
        assert!(size_notes(part, stock).is_empty(), "{}", part.id);
        assert!(derived.parts[&part.id].notes.is_empty(), "{}", part.id);
    }
}

// ---------------------------------------------------------------------------
// The joints
// ---------------------------------------------------------------------------

/// The bench's 20 joints: each apron and stretcher into the two legs at its
/// ends (8 x 2 = 16) and each cross rail into the two long aprons (2 x 2 =
/// 4), all of them mortise and tenon, with the member's end meeting the
/// other part, as `kerf_joints::detect` found it. Each fits, and each is of
/// the kind's present rules. The top is joined to nothing.
#[test]
fn the_bench_has_a_mortise_and_tenon_wherever_a_member_ends() {
    let bench = build();
    let document = &bench.document;
    let registry = Registry::builtin();
    let derived = derive(document, &registry);
    let kind = registry.kind(MORTISE_AND_TENON).unwrap();

    let pairs = joined_pairs(&bench);
    assert_eq!(pairs.len(), 20);
    assert_eq!(document.joints().len(), 20);
    for (joint, (member, meets)) in document.joints().iter().zip(pairs) {
        assert_eq!(joint.kind, MORTISE_AND_TENON);
        assert_eq!(joint.rules, kind.rules());
        assert_eq!(joint.meeting.parts(), [member, meets], "{}", joint.id);
        assert_eq!(
            derived.joints[&joint.id].state,
            JointState::Fits,
            "{}",
            joint.id
        );
    }
    assert_eq!(document.joints_of(bench.top).count(), 0);
}

/// The tenons, and the lengths to cut, against the woodworking reviewer's
/// hand figures (`kerf-research/m1-evidence/review/joinery-report.md`,
/// "For the joints milestone, first"), worked again here.
///
/// A 2x4 rail into a 4x4 leg, by the kind's defaults (Schwarz's rules):
///
/// - thick: a third of the smaller of the rail's 1 1/2 and the leg's
///   3 1/2 across the tenon, 1/2 in;
/// - wide: half the rail's 3 1/2, 1 3/4 in;
/// - long: five times its thickness, 2 1/2 in, which leaves 3 1/2 -
///   2 1/2 = 1 in of leg behind it, more than a quarter of 3 1/2.
///
/// So the reviewer's 1/2 by 1 3/4 by 2 1/2 in. Each rail has a tenon at
/// each end, and its length to cut is its length between shoulders and
/// two tenons:
///
/// - a long apron or stretcher: 53 + 2 x 2 1/2 = 58 in, the reviewer's 58;
/// - a short apron or stretcher: 17 + 2 x 2 1/2 = 22 in, the reviewer's 22.
///
/// A cross rail, with its tenon set 3/16 in thick ([`cross_rail_settings`]):
/// 3/4 in wide (half its 1 1/2), 5 x 3/16 = 15/16 in long, and cut
/// 21 + 2 x 15/16 = 22 7/8 in long. The reviewer gave no figure for it.
///
/// The legs and the top grow nothing: 35 1/4 in and 60 in. No part grows
/// across its width or thickness.
#[test]
fn the_lengths_to_cut_are_the_reviewers_hand_figures() {
    let bench = build();
    let document = &bench.document;
    let derived = derive(document, &Registry::builtin());
    let is = |text: &str| text.parse::<Length>().unwrap();
    let wood = wood();

    for joint in document.joints() {
        let values = derived.joints[&joint.id].values.as_ref().unwrap();
        let [member, _] = joint.meeting.parts();
        let (thick, wide, long) = if bench.cross_rails.contains(&member) {
            ("3/16 in", "3/4 in", "15/16 in")
        } else {
            ("1/2 in", "1 3/4 in", "2 1/2 in")
        };
        assert_eq!(values.length("thickness"), Some(is(thick)), "{}", joint.id);
        assert_eq!(values.length("width"), Some(is(wide)), "{}", joint.id);
        assert_eq!(values.length("length"), Some(is(long)), "{}", joint.id);
    }

    let cut = |part: PartId| derived.parts[&part].blank;
    for rail in bench.long_aprons.into_iter().chain(bench.long_stretchers) {
        assert_eq!(cut(rail).length, is("58 in"), "{rail}");
    }
    for rail in bench.short_aprons.into_iter().chain(bench.short_stretchers) {
        assert_eq!(cut(rail).length, is("22 in"), "{rail}");
    }
    for rail in bench.cross_rails {
        assert_eq!(cut(rail).length, is("22 7/8 in"), "{rail}");
    }
    for leg in bench.legs {
        assert_eq!(cut(leg).length, is("35 1/4 in"), "{leg}");
    }
    assert_eq!(cut(bench.top).length, is("60 in"));
    for part in document.parts() {
        let blank = cut(part.id);
        let stored = document.size_of(part.id).unwrap();
        assert_eq!(
            (blank.width, blank.thickness),
            (stored.width, stored.thickness),
            "{}",
            part.id
        );
    }
    // The stock as the catalogue gives it, so that the figures above hold.
    assert_eq!(
        (wood.rail_wide, wood.rail_thick, wood.leg_wide),
        (is("3 1/2 in"), is("1 1/2 in"), is("3 1/2 in"))
    );
}

/// No two finished parts share space. The two tenons that enter a leg from
/// its two inner faces are at one height, and each is 1/2 in thick and
/// centred on a rail that is flush with the leg's outer face: the long
/// rail's tenon lies 1/2 to 1 in in from the leg's face along Y, and the
/// short rail's 1/2 to 1 in along X. Each reaches 2 1/2 in from the face it
/// enters, 3 1/2 - 2 1/2 = 1 in from the far face, which is where the
/// other tenon's inner cheek is. So the two meet along an edge, as the
/// reviewer said they "just meet", and share no space. Nothing is left
/// out and every pair could be measured.
#[test]
fn no_two_finished_parts_run_into_each_other() {
    let bench = build();
    let document = &bench.document;
    let derived = derive(document, &Registry::builtin());
    let found = kerf_joints::clashes(document, &derived);
    assert_eq!(found.found, [], "{:?}", found.found);
    assert_eq!(found.unmeasured, [], "{:?}", found.unmeasured);
    assert_eq!(found.left_out, 0);
}

/// The file kept in the repository is the bench built here: it opens as an
/// equal document, and it is byte for byte what Kerf writes for it.
#[test]
fn the_saved_sample_is_the_bench_built_here() {
    let built = build().document;
    let how_to_write = format!(
        "{} is not the bench this test builds. If the design, the catalogue or the file format \
         changed on purpose, write the sample afresh and read the difference: {WRITE}=1 cargo \
         test -p kerf-cli --test workbench",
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

/// `validate` finds nothing to warn about in the saved file, so `--strict`
/// passes it.
///
/// It does say, once, what it could not check: the catalogue lists no
/// stocked lengths for a 4x4, so the four legs' length was held against
/// nothing. The 2x4 and the plywood list theirs and have no such line. That
/// is a note, not a warning, and the last line is still "no warnings".
#[test]
fn validate_finds_nothing_to_warn_about_in_the_sample() {
    let output = kerf_cli(&["validate".as_ref(), "--strict".as_ref(), sample().as_ref()]);
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{printed}{complained}");
    assert_eq!(complained, "");
    assert!(!printed.contains("warning: "), "{printed}");
    assert_eq!(printed.lines().last(), Some("no warnings"), "{printed}");

    let wood = wood();
    assert!(wood.post.lengths.is_empty());
    assert!(!wood.board.lengths.is_empty() && !wood.sheet.lengths.is_empty());
    let notes: Vec<&str> = printed
        .lines()
        .filter(|line| line.starts_with("note: "))
        .collect();
    assert_eq!(
        notes,
        [
            "note: no stocked lengths are listed for stock \"4x4\": the lengths of the 4 parts \
             cut from it were not checked against what is sold"
        ],
        "{printed}"
    );
}

/// `shot` draws the saved file with all 15 parts in the picture.
#[test]
fn the_sample_is_drawn_with_every_part() {
    let folder = std::env::temp_dir().join(format!("kerf-cli-workbench-{}", std::process::id()));
    // Left over from a run that was killed.
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let picture = folder.join("workbench.png");

    let output = kerf_cli(&["shot".as_ref(), sample().as_ref(), picture.as_ref()]);
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{complained}");
    let starts_with = format!(
        "wrote {}: 15 parts of {}, 1280 x 720, drawn by ",
        picture.display(),
        sample().display()
    );
    assert!(printed.starts_with(&starts_with), "{printed}");

    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(&picture).unwrap()));
    let reader = decoder.read_info().unwrap();
    assert_eq!((reader.info().width, reader.info().height), (1280, 720));
    fs::remove_dir_all(&folder).unwrap();
}
