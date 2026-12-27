// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wood of a part is the user's to choose: for the project, for a
//! selection, for the parts of a layer.
//!
//! Which woods a stock is sold in is read from the catalogue and never
//! written here.

use super::*;

fn ids(woods: &[&Species]) -> Vec<SpeciesId> {
    woods.iter().map(|wood| wood.id.clone()).collect()
}

fn wood_of(session: &Session, part: PartId) -> SpeciesId {
    session
        .document()
        .part(part)
        .expect("the part")
        .species
        .clone()
}

/// A stock lists the woods it is usually sold in, and a part can be made of
/// any other wood all the same: the other woods are every wood there is
/// that the stock does not list, in the library's order.
///
/// By hand: the library holds N woods and a 1x4 lists k of them, so there
/// are N - k others, and red oak is one of them, since a 1x4 does not list
/// it. The part is made red oak in one step, and one undo gives it back
/// its wood and takes red oak out of the project again.
#[test]
fn a_part_can_be_made_of_a_wood_its_stock_is_not_usually_sold_in() {
    let folder = TestFolder::new("session-other-woods");
    let mut session = session_in(&folder);
    assert!(
        session.other_woods_for_selection().is_empty(),
        "nothing is selected"
    );
    let board = stock("1x4");
    let red_oak = SpeciesId::new("red-oak");
    assert!(
        !board.species.contains(&red_oak),
        "the test needs a wood a 1x4 does not list"
    );
    let part = add(&mut session, "1x4");
    let began = wood_of(&session, part);
    assert_ne!(began, red_oak);

    let every: Vec<SpeciesId> = catalog()
        .all_species()
        .iter()
        .map(|wood| wood.id.clone())
        .collect();
    assert_eq!(ids(&session.all_woods()), every);
    let usual = ids(&session.woods_for_selection());
    assert_eq!(usual, board.species);
    let others = ids(&session.other_woods_for_selection());
    assert_eq!(others.len(), every.len() - usual.len());
    assert!(others.iter().all(|wood| !usual.contains(wood)));
    let in_order: Vec<SpeciesId> = every
        .iter()
        .filter(|wood| !usual.contains(wood))
        .cloned()
        .collect();
    assert_eq!(others, in_order, "the library's order");
    assert!(others.contains(&red_oak));

    let before = session.document().clone();
    assert!(before.species(&red_oak).is_none(), "not in the project yet");
    session.set_species(&red_oak).expect("the model takes it");
    assert_eq!(wood_of(&session, part), red_oak);
    assert!(session.document().species(&red_oak).is_some());
    assert_eq!(
        session.undo().expect("undo"),
        Some("Change wood".to_owned())
    );
    assert_eq!(session.document(), &before, "one step");
}

/// Parts of several stocks that share no usual wood can still all be made
/// of one: every wood is then among the others.
#[test]
fn parts_with_no_usual_wood_in_common_are_offered_every_wood() {
    let folder = TestFolder::new("session-no-common-wood");
    let mut session = session_in(&folder);
    let (stud, sheet) = (stock("2x4"), stock("plywood-3/4"));
    assert!(
        stud.species
            .iter()
            .all(|wood| !sheet.species.contains(wood)),
        "the test needs two stocks with no wood in common"
    );
    let first = add(&mut session, "2x4");
    let second = add(&mut session, "plywood-3/4");
    session.select_only(first);
    session.toggle(second);
    assert!(session.woods_for_selection().is_empty());
    assert_eq!(
        ids(&session.other_woods_for_selection()),
        ids(&session.all_woods())
    );
}
