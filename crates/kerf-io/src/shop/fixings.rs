// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A made-up project whose joints bring things with them, for the tests of
//! the lists' "Also make" and "Hardware"
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`).
//!
//! Kinds in the registry bring things with them now, but each brings its
//! own few, at sizes from its own defaults, so the lists' tests use two
//! made-up kinds whose every accessory is fixed here: one that fits
//! wherever two parts meet and brings a bought round, a made flat, a
//! named one, a long one and a made round; and one that never fits and would bring a dowel. Every size is
//! made up; none is one a maker sells by.

use kerf_core::{Document, Joint, JointId, Layer, LayerId, Length, Part, PartId, Point3, Setting};
use kerf_joints::made_up::{self, inches_64};
use kerf_joints::{
    Accessory, Bit, Case, Finding, JointKind, JointResult, Param, PartCut, Refusal, Registry, Says,
    Site, Size, Source, Step, Values,
};

/// `whole` inches and `sixty_fourths` of one.
pub(crate) const fn inch(whole: i64, sixty_fourths: i64) -> Length {
    inches_64(whole * 64 + sixty_fourths)
}

/// A made-up kind that fits wherever two parts meet and brings, for each
/// joint: two dowels 3/8 across and 2 long, bought, and a loose tenon 1/4
/// thick, 1 1/2 wide and 2 long, made, both in the first part; and a #20
/// biscuit and a screw 1 1/4 long, bought, and a peg 1/4 across and
/// 1 3/4 long, made, in the second.
pub(crate) struct Fixings;

/// A made-up kind that never fits. Were it to, it would bring a dowel.
pub(crate) struct Misfit;

/// What [`Fixings`] brings, or for [`Misfit`] what it would.
fn brought(site: &Site, misfit: bool) -> Vec<Accessory> {
    let one = |label, source, size, within: usize| Accessory {
        label,
        source,
        size,
        trimmed: false,
        within,
        solid: None,
        out: site.parts[within].face.outward(),
        travel: Length::ZERO,
        locks: false,
    };
    if misfit {
        return vec![one(
            "dowel",
            Source::Bought,
            Size::Round {
                diameter: inch(0, 32),
                length: inch(3, 0),
            },
            0,
        )];
    }
    let dowel = Size::Round {
        diameter: inch(0, 24),
        length: inch(2, 0),
    };
    vec![
        one("dowel", Source::Bought, dowel, 0),
        one("dowel", Source::Bought, dowel, 0),
        one(
            "loose tenon",
            Source::Made,
            Size::Flat {
                width: inch(1, 32),
                thickness: inch(0, 16),
                length: inch(2, 0),
            },
            0,
        ),
        one("biscuit", Source::Bought, Size::Named("#20"), 1),
        one(
            "screw",
            Source::Bought,
            Size::Long {
                length: inch(1, 16),
            },
            1,
        ),
        one(
            "peg",
            Source::Made,
            Size::Round {
                diameter: inch(0, 16),
                length: inch(1, 48),
            },
            1,
        ),
    ]
}

/// What both kinds share: nothing to set, nothing to say, nothing cut.
macro_rules! made_up_kind {
    ($kind:ty, $key:literal, $name:literal, $misfit:literal) => {
        impl JointKind for $kind {
            fn key(&self) -> &'static str {
                $key
            }

            fn rules(&self) -> u32 {
                1
            }

            fn name(&self) -> &'static str {
                $name
            }

            fn about(&self) -> &'static str {
                "Made up for the tests of the lists."
            }

            fn params(&self) -> &'static [Param] {
                &[]
            }

            fn accepts(&self, _site: &Site) -> Result<(), Says> {
                if $misfit {
                    Err(Says::of(vec![Bit::from("It never fits.")]))
                } else {
                    Ok(())
                }
            }

            fn resolve(&self, _site: &Site, _joint: &Joint) -> Values {
                Values::default()
            }

            fn check(&self, _site: &Site, _values: &Values) -> Vec<Finding> {
                Vec::new()
            }

            fn cut(&self, site: &Site, _values: &Values) -> Result<JointResult, Says> {
                Ok(JointResult {
                    cuts: [PartCut::default(), PartCut::default()],
                    voids: Vec::new(),
                    accessories: brought(site, $misfit),
                    steps: vec![Step {
                        moves: 0,
                        along: site.parts[0].face.outward().reversed(),
                        travel: Length::ZERO,
                    }],
                })
            }

            fn cases(&self) -> Vec<Case> {
                Vec::new()
            }

            fn refusals(&self) -> Vec<Refusal> {
                Vec::new()
            }
        }
    };
}

made_up_kind!(Fixings, "made-up-fixings", "Made-up fixings", false);
made_up_kind!(Misfit, "made-up-misfit", "Made-up misfit", true);

/// A registry of the two made-up kinds.
pub(crate) fn registry() -> Registry {
    Registry::of(vec![Box::new(Fixings), Box::new(Misfit)])
}

/// The layer of the second pair's rail, left out of a list of the first.
pub(crate) const BACK: LayerId = LayerId::new(2);

/// Three rails, each 20 long, 3 1/2 wide and 3/4 thick, on edge against
/// the side of a post 30 long and 3 1/2 square, the pairs 100 in apart.
///
/// Parts 1 and 2 are joined by [`Fixings`] (joint 1), 3 and 4 by
/// [`Fixings`] (joint 2), and 5 and 6 by [`Misfit`] (joint 3). Every part
/// is in the layer "Parts" except part 3, the second rail, which is in
/// "Back" ([`BACK`]).
///
/// # Panics
///
/// If the made-up parts do not meet as they are laid out, which is a
/// fault of this file.
#[must_use]
#[allow(clippy::expect_used)] // a fault of the test's own project
pub(crate) fn project() -> Document {
    let rail = made_up::stock("rail", inch(3, 32), inch(0, 48));
    let post = made_up::stock("post", inch(3, 32), inch(3, 32));
    let pair = made_up::rail_and_post(&rail, &post, inch(20, 0), inch(30, 0), inch(28, 0), false);
    let mut parts: Vec<Part> = Vec::new();
    for (place, away) in [0_i64, 100, 200].into_iter().enumerate() {
        for (within, each) in pair.iter().enumerate() {
            let mut part = each.clone();
            part.id = PartId::new(u64::try_from(place * 2 + within + 1).unwrap_or(0));
            part.placement.origin = Point3::new(
                Length::from_nm(part.placement.origin.x.nm() + inch(away, 0).nm()),
                part.placement.origin.y,
                part.placement.origin.z,
            );
            parts.push(part);
        }
    }
    let loose = made_up::document(vec![rail, post], parts, Vec::new()).expect("a sound project");
    let mut contents = loose.contents().clone();
    contents.layers.push(Layer::new(BACK, "Back"));
    contents.parts[2].layer = BACK;
    let kinds: [(&str, u64, u64); 3] = [
        ("made-up-fixings", 1, 2),
        ("made-up-fixings", 3, 4),
        ("made-up-misfit", 5, 6),
    ];
    for (number, (kind, first, second)) in kinds.into_iter().enumerate() {
        let meeting = kerf_joints::detect(&loose, PartId::new(first), PartId::new(second))
            .expect("each rail meets its post");
        contents.joints.push(Joint {
            id: JointId::new(u64::try_from(number + 1).unwrap_or(0)),
            kind: kind.to_owned(),
            rules: 1,
            meeting,
            settings: Vec::<Setting>::new(),
        });
    }
    Document::new(contents).expect("a sound project")
}
