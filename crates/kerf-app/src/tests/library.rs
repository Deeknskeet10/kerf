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

use kerf_joints::JointKind;

use super::{TestFolder, session_in};
use crate::joint_pictures::{SIZE, ask_all, pictures_of};
use crate::shaper::{Shaper, no_wake};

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
