// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A made-up kind of joint that brings a peg, for the tests of the
//! pictures (`docs/adr/0020-what-a-joint-brings-with-it.md`). Kinds in
//! the registry bring things with them now, but their sizes follow their
//! own defaults; this one keeps the pictures' tests to one peg of a size
//! they set, with a solid and without, whatever the real kinds become.
//!
//! It is the butt under another key, with a round peg through the second
//! part at the middle of its length, across its width, standing out a
//! width past each side so that it shows. With `bare`, the same joint
//! brings a peg with no solid, as a screw has none.

use kerf_core::{Axis, Document, Joint, Length};
use kerf_geom::round;
use kerf_joints::{
    Accessory, Butt, Case, Finding, JointKind, JointResult, Param, Refusal, Says, Site, Size,
    Source, Values,
};

/// The made-up kind; `bare` brings its peg with no solid.
pub(crate) struct Pegged {
    pub(crate) bare: bool,
}

/// The key of [`Pegged`].
pub(crate) const KEY: &str = "made-up-pegged-butt";

/// `document` with every joint made one of [`Pegged`].
pub(crate) fn as_pegged(document: &Document) -> Document {
    let mut contents = document.contents().clone();
    for joint in &mut contents.joints {
        KEY.clone_into(&mut joint.kind);
    }
    Document::new(contents).unwrap_or_else(|error| panic!("{error}"))
}

impl JointKind for Pegged {
    fn key(&self) -> &'static str {
        KEY
    }
    fn rules(&self) -> u32 {
        Butt.rules()
    }
    fn name(&self) -> &'static str {
        "Made-up pegged butt"
    }
    fn about(&self) -> &'static str {
        "Made up for the tests of the pictures."
    }
    fn params(&self) -> &'static [Param] {
        Butt.params()
    }
    fn accepts(&self, site: &Site) -> Result<(), Says> {
        Butt.accepts(site)
    }
    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        Butt.resolve(site, joint)
    }
    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        Butt.check(site, values)
    }
    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let mut result = Butt.cut(site, values)?;
        let size = site.parts[1].size;
        let radius = Length::from_nm(size.thickness.nm() / 6);
        let half = Length::from_nm(size.length.nm() / 2);
        let solid = if self.bare {
            None
        } else {
            round(
                Axis::X,
                [Length::ZERO, half],
                radius,
                Length::from_nm(-size.width.nm() * 3 / 2),
                Length::from_nm(size.width.nm() * 3 / 2),
            )
            .ok()
        };
        result.accessories.push(Accessory {
            label: "peg",
            source: Source::Made,
            size: Size::Round {
                diameter: Length::from_nm(radius.nm() * 2),
                length: Length::from_nm(size.width.nm() * 3),
            },
            trimmed: false,
            within: 1,
            solid,
            out: site.parts[1].face.outward(),
            travel: Length::from_nm(size.width.nm() * 3),
            locks: true,
        });
        Ok(result)
    }
    fn cases(&self) -> Vec<Case> {
        Butt.cases()
            .into_iter()
            .map(|case| Case {
                name: case.name,
                document: as_pegged(&case.document),
            })
            .collect()
    }
    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}
