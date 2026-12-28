// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The library of joints as the chooser shows it: every real kind and every
//! named entry has a picture (`docs/milestone-4-plan.md`, "has a library
//! picture"), and a long library is folded in the chooser.
//!
//! The test of the pictures walks the built-in registry and names no kind,
//! so it holds as kinds are added. With `KERF_TEST_IMAGE_DIR` set it keeps
//! each picture as `chooser-<kind>.png`, and an entry's as
//! `chooser-<kind>-<entry>.png`, the entry by its name in lower case with
//! dashes.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Document, PartId};
use kerf_joints::{JointKind, Registry};

use super::{Bench, Setup, TestFolder, keep, session_in};
use crate::app::Dialog;
use crate::chooser::{self, DOES_NOT_FIT};
use crate::joint_pictures::{SIZE, ask_all, pictures_of};
use crate::shaper::{Shaper, no_wake};
use crate::test_kinds::{panel_in_four_members, session_on, unjoined_case_where};

/// The app on `document`, with the built-in kinds of joint.
fn bench_on(test: &str, document: &Document) -> Bench {
    let folder = TestFolder::new(test);
    let (session, _) = session_on(&folder, document, Registry::builtin());
    let mut bench = Bench::start(folder, session, Setup::default());
    bench.harness.run();
    bench
}

/// Keeps a picture of the whole window as it now is.
fn picture(bench: &mut Bench, name: &str) {
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = keep(&format!("library-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// Whether the chooser lists the button that joins with `name`, and if so
/// whether it can be pressed.
fn button(bench: &Bench, name: &str) -> Option<bool> {
    bench
        .harness
        .query_by_label(&chooser::kind_button(name))
        .map(|node| !node.accesskit_node().is_disabled())
}

/// Presses Tab until the widget named `name` has the focus, at most a few
/// hundred times.
fn tab_to(bench: &mut Bench, name: &str) {
    for _ in 0..300 {
        if bench
            .harness
            .query_by_label(name)
            .is_some_and(|node| node.is_focused())
        {
            return;
        }
        bench.press(egui::Key::Tab);
    }
    panic!("Tab never reached {name:?}");
}

/// Two boards edge to edge with the built-in library: some kinds fit and
/// most do not. What fits is listed, each kind with all its entries; the
/// rest is folded under one line that counts them, kinds and entries
/// alike, worked out here from the offers. The line is reached by Tab and
/// opened and closed by the space bar and Enter, and it stays as it was
/// left while the chooser is open, and is closed again when the chooser
/// is opened again. A kind is still chosen by Tab and Enter. Joined, the
/// two parts have nothing that fits, so the fold is open from the start.
#[test]
fn the_joints_that_do_not_fit_are_folded_under_one_line() {
    let edge_to_edge = unjoined_case_where("butt", |name| name.contains("edge to edge"));
    let mut bench = bench_on("library-fold", &edge_to_edge);
    let parts = [PartId::new(1), PartId::new(2)];
    let (folded, upper) = {
        let session = bench.session();
        let found = kerf_joints::offers(session.document(), session.registry(), parts[0], parts[1]);
        let mut folded = 0;
        let mut upper = Vec::new();
        let mut lower = Vec::new();
        for offer in &found.kinds {
            let names: Vec<&str> = std::iter::once(offer.name)
                .chain(offer.entries.iter().map(|entry| entry.name))
                .collect();
            if offer.fits.is_ok() || offer.entries.iter().any(|entry| entry.fits.is_ok()) {
                upper.extend(names);
            } else {
                folded += names.len();
                lower.extend(names);
            }
        }
        assert!(
            !upper.is_empty() && !lower.is_empty(),
            "{upper:?} {lower:?}"
        );
        (folded, (upper, lower))
    };
    let (upper, lower) = upper;

    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::PageDown);
    bench.press(egui::Key::J);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    let line = chooser::unfit_heading(folded);
    assert_eq!(bench.unfit_line().as_deref(), Some(line.as_str()));
    assert!(!bench.unfit_open(), "something fits, so the fold is closed");
    for name in &upper {
        assert!(
            button(&bench, name).is_some(),
            "{name} is in the upper list"
        );
    }
    for name in &lower {
        assert!(button(&bench, name).is_none(), "{name} is folded away");
    }
    picture(&mut bench, "1-folded");

    // By the keyboard alone.
    tab_to(&mut bench, &line);
    bench.press(egui::Key::Space);
    assert!(bench.unfit_open());
    for name in &lower {
        assert_eq!(button(&bench, name), Some(false), "{name} is greyed");
    }
    assert!(bench.mentions(DOES_NOT_FIT));
    // It stays open as frames go by.
    for _ in 0..20 {
        bench.harness.step();
    }
    bench.harness.run();
    assert!(bench.unfit_open());
    picture(&mut bench, "2-opened");
    bench.press(egui::Key::Enter);
    assert!(!bench.unfit_open(), "Enter closes it again");
    bench.press(egui::Key::Enter);
    assert!(bench.unfit_open());

    // Opened again, the chooser starts with the fold closed.
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);
    bench.press(egui::Key::J);
    assert!(!bench.unfit_open());

    // A kind that fits is chosen by Tab and Enter, as before.
    let butt = chooser::kind_button("Butt");
    tab_to(&mut bench, &butt);
    bench.press(egui::Key::Enter);
    assert_eq!(bench.dialog(), &Dialog::None);
    assert_eq!(bench.session().document().joints().len(), 1);

    // Joined, nothing fits: the fold is open from the start, and all of
    // the library is in it.
    bench.press(egui::Key::J);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    assert!(bench.mentions("They are joined already"));
    assert!(bench.unfit_open(), "nothing fits, so the fold is open");
    assert_eq!(button(&bench, "Butt"), Some(false));
    let all: usize = bench
        .session()
        .registry()
        .kinds()
        .map(|kind| 1 + kind.variants().len())
        .sum();
    assert_eq!(bench.unfit_line(), Some(chooser::unfit_heading(all)));
    picture(&mut bench, "3-nothing-fits");
    bench.press(egui::Key::Escape);
}

/// The chooser for several parts folds what fits none of their meetings
/// the same way: a panel and its four members, where the groove fits.
#[test]
fn the_chooser_for_several_parts_folds_what_fits_nowhere() {
    let mut bench = bench_on("library-fold-several", &panel_in_four_members());
    bench.press(egui::Key::Escape);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::A);
    bench.press(egui::Key::J);
    let Dialog::JoinSeveral { among, .. } = bench.dialog().clone() else {
        panic!("the chooser for several parts is open");
    };
    // The first kind of which neither it nor any entry fits a meeting.
    let first_folded = {
        let session = bench.session();
        let document = session.document();
        session
            .registry()
            .kinds()
            .find(|kind| {
                std::iter::once(None)
                    .chain((0..kind.variants().len()).map(Some))
                    .all(|entry| among.tally(document, kind.key(), entry).fits == 0)
            })
            .map(JointKind::name)
            .expect("a kind fits none of the meetings")
    };
    assert_eq!(button(&bench, "Groove"), Some(true));
    assert!(bench.unfit_line().is_some());
    assert!(!bench.unfit_open());
    picture(&mut bench, "4-several-folded");
    // Scrolled to the line and opened: the first kind in the fold is just
    // under it, greyed.
    bench.click_unfit();
    assert!(bench.unfit_open());
    assert_eq!(button(&bench, first_folded), Some(false), "{first_folded}");
    picture(&mut bench, "5-several-opened");
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);
}

/// The file name a picture is kept under: by its kind's key, and by its
/// entry's name where it is an entry's.
fn file_name(kind: &dyn JointKind, entry: Option<usize>) -> String {
    let Some(place) = entry else {
        return format!("chooser-{}", kind.key());
    };
    let name: Vec<String> = kind.variants()[place]
        .name
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    format!("chooser-{}-{}", kind.key(), name.join("-"))
}

/// How many pixels of a picture are not the colour of its top left corner,
/// which is the ground or the sky behind the joint.
fn drawn_pixels(image: &kerf_render::Image) -> usize {
    let pixels = image.rgba.as_chunks::<4>().0;
    pixels
        .iter()
        .filter(|pixel| Some(*pixel) != pixels.first())
        .count()
}

/// Every kind in the built-in registry, and every named entry of each, has
/// its picture drawn by the worker as the chooser asks for it: drawn, not
/// failed and not missing, the joint taking up a fair share of the frame,
/// and the picture of an entry not the very picture of its kind or of
/// another entry of it.
#[test]
fn every_real_kind_and_entry_has_a_picture() {
    let folder = TestFolder::new("library-pictures");
    let session = session_in(&folder);
    let mut shaper = Shaper::new(no_wake());
    ask_all(&mut shaper, &session);

    let wanted: Vec<(&dyn JointKind, Option<usize>, String)> = session
        .registry()
        .kinds()
        .flat_map(|kind| {
            pictures_of(kind)
                .into_iter()
                .enumerate()
                .map(move |(place, (key, _))| (kind, place.checked_sub(1), key))
        })
        .collect();
    assert!(
        wanted.len() > session.registry().kinds().count(),
        "the registry gives named entries"
    );
    let started = Instant::now();
    while wanted
        .iter()
        .any(|(_, _, key)| shaper.picture(key).is_none())
    {
        assert!(
            started.elapsed() < Duration::from_secs(300),
            "waited five minutes for the pictures"
        );
        std::thread::sleep(Duration::from_millis(20));
        shaper.take_answers();
    }

    let mut by_kind: HashMap<&str, Vec<(String, &kerf_render::Image)>> = HashMap::new();
    let mut failed = Vec::new();
    for (kind, entry, key) in &wanted {
        let image = match shaper.picture(key) {
            Some(Ok(image)) => image,
            Some(Err(why)) => {
                failed.push(format!("{key}: {why}"));
                continue;
            }
            None => unreachable!("waited for above"),
        };
        assert_eq!(image.size, SIZE, "{key}");
        // A tenth of the frame at least is the joint: not an empty
        // picture, nor a speck in the distance.
        let drawn = drawn_pixels(image);
        let all = (SIZE.width * SIZE.height) as usize;
        assert!(drawn * 10 > all, "{key}: {drawn} of {all} pixels drawn");
        if let Some(folder) = std::env::var_os("KERF_TEST_IMAGE_DIR") {
            let path =
                std::path::PathBuf::from(folder).join(format!("{}.png", file_name(*kind, *entry)));
            let rgb: Vec<u8> = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
                .collect();
            crate::pictures::save_png(&path, [SIZE.width as usize, SIZE.height as usize], &rgb)
                .expect("KERF_TEST_IMAGE_DIR names a folder that can be written to");
            println!("kerf-app picture: {}", path.display());
        }
        by_kind
            .entry(kind.key())
            .or_default()
            .push((key.clone(), image));
    }
    assert!(failed.is_empty(), "pictures not drawn: {failed:#?}");

    for (kind, pictures) in &by_kind {
        for (place, (one, image)) in pictures.iter().enumerate() {
            for (other, then) in &pictures[place + 1..] {
                assert_ne!(
                    image.rgba, then.rgba,
                    "{kind}: {one} and {other} are the same picture"
                );
            }
        }
    }
}
