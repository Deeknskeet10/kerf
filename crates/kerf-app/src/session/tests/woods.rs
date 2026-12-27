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

/// The project's wood for new parts is set in one step. A new part of a
/// stock that is sold in it then gets it, a new part of any other stock
/// still gets the first wood its stock lists, and the parts that were
/// there keep theirs.
///
/// By hand, from the catalogue's lists: the wood chosen is the second one a
/// 2x4 lists, which is not the one the project starts with. A sheet of
/// plywood does not list it.
#[test]
fn the_wood_for_new_parts_is_set_for_the_project_in_one_step() {
    let folder = TestFolder::new("session-default-wood");
    let mut session = session_in(&folder);
    let (stud, sheet) = (stock("2x4"), stock("plywood-3/4"));
    let began = session.document().default_species().clone();
    let chosen = stud.species[1].clone();
    assert_ne!(chosen, began);
    assert!(!sheet.species.contains(&chosen));

    let old = add(&mut session, "2x4");
    assert_eq!(wood_of(&session, old), began);
    let before = session.document().clone();

    session
        .set_default_wood(&chosen)
        .expect("a wood of the library's");
    assert_eq!(session.document().default_species(), &chosen);
    assert_eq!(
        wood_of(&session, old),
        began,
        "a part that was there keeps its wood"
    );
    assert_eq!(session.undo_label(), Some("Set the wood for new parts"));

    let new = add(&mut session, "2x4");
    assert_eq!(wood_of(&session, new), chosen);
    let other = add(&mut session, "plywood-3/4");
    assert_eq!(wood_of(&session, other), sheet.species[0]);

    // Back past the two parts to the choice itself: one step.
    session.undo().expect("undo");
    session.undo().expect("undo");
    assert_eq!(
        session.undo().expect("undo"),
        Some("Set the wood for new parts".to_owned())
    );
    assert_eq!(session.document(), &before);

    // The wood the project has already is no step at all, and a wood nobody
    // has is refused.
    let steps = session.revision();
    session.set_default_wood(&began).expect("the same wood");
    assert_eq!(session.revision(), steps);
    let refused = session
        .set_default_wood(&SpeciesId::new("no-such-wood"))
        .expect_err("no such wood");
    assert!(
        matches!(refused, SessionError::NoSuchWood(_)),
        "{refused:?}"
    );
    assert_eq!(session.document(), &before);
}

/// A layer's parts are selected together, and nothing else is. The wood
/// chosen then is the wood of every part in the layer, in one step. A layer
/// that is not shown has no parts that can be picked.
#[test]
fn the_parts_of_a_layer_are_selected_together_and_take_a_wood_in_one_step() {
    let folder = TestFolder::new("session-select-layer");
    let mut session = session_in(&folder);
    let base = session.current_layer();
    let legs = [add(&mut session, "2x4"), add(&mut session, "2x4")];
    let top = session.add_layer().expect("a second layer");
    let sheet = add(&mut session, "2x4");
    assert_eq!(selected(&session), [sheet.get()]);

    session.select_layer(base);
    assert_eq!(selected(&session), [legs[0].get(), legs[1].get()]);
    let stud = stock("2x4");
    let chosen = stud.species[1].clone();
    let began = wood_of(&session, sheet);
    assert_ne!(chosen, began);
    let before = session.document().clone();
    session
        .set_species(&chosen)
        .expect("a wood a 2x4 is sold in");
    for leg in legs {
        assert_eq!(wood_of(&session, leg), chosen);
    }
    assert_eq!(wood_of(&session, sheet), began, "the other layer's part");
    session.undo().expect("undo");
    assert_eq!(session.document(), &before, "one step for the layer");

    session.select_layer(top);
    assert_eq!(selected(&session), [sheet.get()]);

    // Hidden, the layer's parts cannot be picked: nothing is selected.
    session
        .set_visibility(base, Visibility::Hidden)
        .expect("the layer hides");
    session.select_layer(base);
    assert_eq!(selected(&session), Vec::<u64>::new());
}
