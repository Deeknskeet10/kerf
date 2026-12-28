// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The parts of a model file, worked out once for the app and the command
//! line alike: every part in scope, its finished solid meshed and placed
//! where it stands, and whether a joint of it does not fit.

use kerf_core::{Document, PartId};
use kerf_geom::{Mesh, Solid, rigid_mm, solid_mesh};
use kerf_joints::Derived;

use super::{Body, ExportError, words};
use crate::shop::Scope;

/// One part of a model file: its name, its finished mesh where it stands,
/// and whether a joint of it does not fit.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPart {
    /// The part.
    pub part: PartId,
    /// Its name, as the user gave it.
    pub name: String,
    /// Its finished solid's mesh, placed where the part stands, in
    /// millimetres.
    pub mesh: Mesh,
    /// A joint of the part does not fit, so the solid is not cut for it.
    pub unsure: bool,
}

impl ModelPart {
    /// The part as [`super::stl`] and [`super::three_mf`] take it.
    #[must_use]
    pub fn body(&self) -> Body<'_> {
        Body {
            name: &self.name,
            mesh: &self.mesh,
        }
    }
}

/// Every part of `document` that `scope` covers, in the document's order.
/// `held` gives a mesh already worked out for a solid, if the caller has
/// one; any other is worked out here with `kerf_geom::solid_mesh`.
///
/// # Errors
///
/// [`ExportError::NoShape`], naming the first part whose solid the joints
/// did not work out, whose mesh the kernel could not make, or of which
/// nothing is left.
pub fn model_parts<'m>(
    document: &Document,
    derived: &Derived,
    scope: &Scope,
    held: impl Fn(&Solid) -> Option<&'m Mesh>,
) -> Result<Vec<ModelPart>, ExportError> {
    let mut found = Vec::new();
    for part in document.parts().iter().filter(|part| scope.covers(part)) {
        let refused = |why: String| ExportError::NoShape {
            part: crate::shop::words::part(document, part.id),
            why,
        };
        let shaped = derived
            .parts
            .get(&part.id)
            .ok_or_else(|| refused(words::NOT_WORKED_OUT.to_owned()))?;
        let placement = rigid_mm(&part.placement);
        let mesh = match held(&shaped.solid) {
            Some(mesh) => mesh.placed(&placement),
            None => solid_mesh(&shaped.solid)
                .map_err(|error| refused(error.to_string()))?
                .placed(&placement),
        };
        if mesh.is_empty() {
            return Err(refused(words::NOTHING_LEFT.to_owned()));
        }
        found.push(ModelPart {
            part: part.id,
            name: part.name.clone(),
            mesh,
            unsure: shaped.unsure,
        });
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use kerf_core::{Command, LayerId, Units};
    use kerf_joints::{Registry, derive};

    use super::*;

    const SAMPLE: &str = include_str!("../../../../samples/reference-bench.kerf");

    /// The reference bench's 22 parts, in the document's order, none
    /// unsure; its Top layer (2) holds 6 of them. A mesh the caller holds
    /// is used as it is: here every solid is handed one empty mesh, so the
    /// first part is refused as having nothing left, by name.
    #[test]
    fn every_part_in_scope_in_order_and_a_held_mesh_is_used() {
        let mut document = crate::from_text(SAMPLE).unwrap();
        document
            .apply(Command::SetUnits(Units::Millimetres))
            .unwrap();
        let derived = derive(&document, &Registry::builtin());
        let all = model_parts(&document, &derived, &Scope::Project, |_| None).unwrap();
        let ids: Vec<u64> = all.iter().map(|each| each.part.get()).collect();
        let order: Vec<u64> = document.parts().iter().map(|part| part.id.get()).collect();
        assert_eq!(ids, order);
        assert_eq!(all.len(), 22);
        assert!(all.iter().all(|each| !each.unsure && !each.mesh.is_empty()));
        assert_eq!(all[0].body().name, all[0].name);

        let top = model_parts(
            &document,
            &derived,
            &Scope::Layers(vec![LayerId::new(2)]),
            |_| None,
        )
        .unwrap();
        assert_eq!(top.len(), 6);

        let empty = Mesh::default();
        let refused = model_parts(&document, &derived, &Scope::Project, |_| Some(&empty));
        assert_eq!(
            refused.map_err(|error| error.to_string()),
            Err(
                "nothing was written: the shape of Leg (part 1) cannot be worked out: nothing \
                 is left of it"
                    .to_owned()
            )
        );
    }

    /// A part the joints did not work out is refused by name.
    #[test]
    fn a_part_not_worked_out_is_named() {
        let document = crate::from_text(SAMPLE).unwrap();
        let refused = model_parts(&document, &Derived::default(), &Scope::Project, |_| None);
        assert_eq!(
            refused.map_err(|error| error.to_string()),
            Err(
                "nothing was written: the shape of Leg (part 1) cannot be worked out: it could \
                 not be worked out"
                    .to_owned()
            )
        );
    }
}
