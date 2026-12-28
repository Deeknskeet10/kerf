// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Made-up projects for the cases of each kind of joint.
//!
//! A kind's cases (`crate::JointKind::cases`) are run by the contract
//! suite, saved and loaded by `kerf-io`'s tests and drawn by
//! `kerf-cli joint-shot`, so they are built here, outside the tests. No
//! size here is a lumber size: every stock is made up, on the 1/64 in grid,
//! and says so in its source (`AGENTS.md`).

use kerf_core::{
    Axis, Category, Colour, Contents, Dimension, Document, Grain, Joint, Layer, LayerId, Length,
    ModelError, Orientation, Part, PartId, Placement, Point3, Species, SpeciesId, SpeciesKind,
    Square, Stock, StockId, Units,
};

/// What every made-up stock says about where its sizes come from.
pub const SOURCE: &str = "Made up for Kerf's joint tests. Not a size any mill sells by.";

/// `sixty_fourths` of an inch. One 1/64 in is 396,875 nm, an odd number,
/// so an odd count of them is an odd number of nanometres, and a part of
/// that size is off centre by half a nanometre in its own frame
/// (`docs/adr/0001-frames-and-the-grid.md`).
#[must_use]
pub const fn inches_64(sixty_fourths: i64) -> Length {
    Length::from_nm(sixty_fourths * Length::SIXTY_FOURTH_INCH.nm())
}

/// A made-up board, with the width and thickness given.
#[must_use]
pub fn stock(key: &str, width: Length, thickness: Length) -> Stock {
    Stock {
        id: StockId::new(key),
        name: format!("Made-up {key}"),
        category: Category::Board,
        width: Dimension::Fixed(width),
        thickness: Dimension::Fixed(thickness),
        suggested_length: inches_64(64 * 24),
        lengths: Vec::new(),
        grain: Grain::AlongLength,
        species: Vec::new(),
        source: SOURCE.to_owned(),
        rough_thickness: None,
    }
}

/// The one made-up wood.
fn wood() -> Species {
    Species {
        id: SpeciesId::new("made-up"),
        name: "Made-up wood".to_owned(),
        kind: SpeciesKind::Hardwood,
        colour: Colour::new(196, 160, 112),
    }
}

/// A part of `stock`, `length` long, with its own frame at `origin` facing
/// `facing` in the world.
#[must_use]
pub fn part(
    id: u64,
    name: &str,
    stock: &Stock,
    length: Length,
    facing: Square,
    origin: Point3,
) -> Part {
    let mut part = Part::of_stock(
        PartId::new(id),
        name,
        stock,
        SpeciesId::new("made-up"),
        LayerId::new(1),
        Placement {
            origin,
            orientation: Orientation::from_square(facing),
        },
    );
    part.length = length;
    part
}

/// A part as [`part`] makes it, placed so that the low corner of its box
/// in the world, the corner with the lowest X, Y and Z, is at `low`.
///
/// A kind's cases lay parts out by their faces in the world: two faces
/// level, an end on a side. Where a size is an odd number of nanometres a
/// part's origin is off centre by half a nanometre, and which way depends
/// on its facing; placing it by its corner leaves no such sum to the case.
#[must_use]
pub fn part_at(
    id: u64,
    name: &str,
    stock: &Stock,
    length: Length,
    facing: Square,
    low: Point3,
) -> Part {
    put_at(
        part(id, name, stock, length, facing, Point3::default()),
        stock,
        low,
    )
}

/// `part`, of `stock`, moved so that the low corner of its box in the
/// world is at `low`, its facing and sizes as they were.
#[must_use]
pub fn put_at(part: Part, stock: &Stock, low: Point3) -> Part {
    let mut found = part;
    found.placement.origin = Point3::default();
    // A made-up part stands square and its sizes are far inside a
    // document's reach, so its world box exists; were it not, the part is
    // left at the origin and the case's document says what is wrong.
    if let Some(world) = kerf_geom::extent(found.size(stock), &found.placement) {
        found.placement.origin = Point3::from_nm(
            low.x.nm() - world.min.x.nm(),
            low.y.nm() - world.min.y.nm(),
            low.z.nm() - world.min.z.nm(),
        );
    }
    found
}

/// A project in inches that holds these stocks, parts and joints.
///
/// # Errors
///
/// The first rule of `kerf_core::Contents` that they break.
pub fn document(
    stock: Vec<Stock>,
    parts: Vec<Part>,
    joints: Vec<Joint>,
) -> Result<Document, ModelError> {
    let wood = wood();
    Document::new(Contents {
        units: Units::FractionalInches,
        default_species: wood.id.clone(),
        stock,
        species: vec![wood],
        layers: vec![Layer::new(LayerId::new(1), "Parts")],
        parts,
        joints,
        saw: kerf_core::Saw::default(),
    })
}

/// The facing that lays a part's grain along the world's `grain`, its
/// width along `width`. `None` if the two run along one axis.
#[must_use]
pub fn lying(width: kerf_core::Direction, grain: kerf_core::Direction) -> Option<Square> {
    // The part's Y follows by the right-hand rule: of the 24 facings, one
    // sends X and Z where they are asked to go.
    Square::all().into_iter().find(|facing| {
        facing.direction_of(Axis::X) == width && facing.direction_of(Axis::Z) == grain
    })
}

/// A post standing at the origin, `post_length` tall, and a rail lying
/// along the world's +X with its bottom end against the post's right
/// face. The rail stands on edge, its width upright, with its upper edge
/// `top` above the ground; or, `flat`, it lies with its width level and
/// its upper face `top` above the ground. The rail is part 1 and the post
/// part 2.
#[must_use]
pub fn rail_and_post(
    rail: &Stock,
    post: &Stock,
    rail_length: Length,
    post_length: Length,
    top: Length,
    flat: bool,
) -> Vec<Part> {
    let post_width = post.width.starting().nm();
    let right_face = post_width - post_width.div_euclid(2);
    let (width, thickness) = (rail.width.starting().nm(), rail.thickness.starting().nm());
    // A part's high face across its width or thickness is at
    // `size - size div 2` from its origin.
    let (facing, origin) = if flat {
        (
            lying(plus(Axis::Y), plus(Axis::X)),
            Point3::from_nm(
                right_face,
                0,
                top.nm() - (thickness - thickness.div_euclid(2)),
            ),
        )
    } else {
        (
            lying(plus(Axis::Z), plus(Axis::X)),
            Point3::from_nm(right_face, 0, top.nm() - (width - width.div_euclid(2))),
        )
    };
    vec![
        part(
            1,
            "Rail",
            rail,
            rail_length,
            facing.unwrap_or(STANDING),
            origin,
        ),
        part(2, "Post", post, post_length, STANDING, Point3::default()),
    ]
}

/// A project of `parts` and one joint of `kind` between the first two,
/// as [`crate::detect`] finds them to meet, with `settings` set.
///
/// # Errors
///
/// Why the parts do not meet, or the first rule of the document they
/// break, as text.
pub fn joined(
    kind: &dyn crate::JointKind,
    stock: Vec<Stock>,
    parts: Vec<Part>,
    settings: Vec<kerf_core::Setting>,
) -> Result<Document, String> {
    let (first, second) = match parts.as_slice() {
        [first, second, ..] => (first.id, second.id),
        _ => return Err("a joint needs two parts".to_owned()),
    };
    let loose = document(stock, parts, Vec::new()).map_err(|error| error.to_string())?;
    let meeting = crate::detect(&loose, first, second).map_err(|why| why.show(&loose))?;
    let mut joint = crate::new_joint(&loose, kind, meeting);
    joint.settings = settings;
    let mut contents = loose.contents().clone();
    contents.joints.push(joint);
    Document::new(contents).map_err(|error| error.to_string())
}

/// The facing of a part that stands up, as a leg does: the part's own axes
/// along the world's.
pub const STANDING: Square = Square::IDENTITY;

/// A part's axis, for building facings.
#[must_use]
pub const fn plus(axis: Axis) -> kerf_core::Direction {
    kerf_core::Direction::plus(axis)
}

/// The other way along a part's axis.
#[must_use]
pub const fn minus(axis: Axis) -> kerf_core::Direction {
    kerf_core::Direction::minus(axis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_lying_along_x_has_its_grain_there() {
        let facing = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
        assert_eq!(facing.direction_of(Axis::Z), plus(Axis::X));
        assert_eq!(facing.direction_of(Axis::X), plus(Axis::Z));
        assert_eq!(inches_64(64).nm(), 25_400_000);
        let board = stock("board", inches_64(100), inches_64(40));
        let doc = document(
            vec![board.clone()],
            vec![part(
                1,
                "One",
                &board,
                inches_64(640),
                facing,
                Point3::default(),
            )],
            Vec::new(),
        )
        .unwrap();
        assert_eq!(doc.parts().len(), 1);
        assert!(doc.all_stock()[0].source.starts_with("Made up"));
    }
}
