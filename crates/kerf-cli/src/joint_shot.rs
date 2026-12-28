// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `joint-shot`: a picture of one case of a kind of joint, together or
//! pulled apart, with no window.
//!
//! The case is one of the made-up joints the kind gives the contract suite
//! (`kerf_joints::JointKind::cases`). Its project is worked out by
//! `kerf_joints::derive`, each finished part is meshed by the default
//! kernel, and the scene is built from those meshes directly: the two
//! parts in two shades of wood so that one can be told from the other.
//! Pulled apart, each step of the joint's way apart is taken in order, the
//! moving part going its travel and then the length asked for beyond it.

use std::path::Path;
use std::sync::Arc;

use kerf_core::{Axis, Document, Length, PartId, Point3};
use kerf_geom::{Extent, Stance, point_mm, rigid_mm, solid_mesh};
use kerf_joints::{JointKind, JointState, Registry, derive};
use kerf_render::{
    Camera, Ground, Image, ImageSize, Item, Look, Mark, Scene, accessory_colour,
    render_scene_offscreen,
};

use crate::error::CliError;
use crate::files;
use crate::shot::SIZE;

/// The two shades the parts are drawn in, in the order the joint's
/// meeting names them: a pale wood and a darker one.
const SHADES: [[u8; 3]; 2] = [[222, 186, 132], [150, 104, 66]];

/// How a picture is drawn: its parts together, pulled apart by a length
/// past each step, or as the window's chooser draws its library picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Apart {
    Together,
    By(Length),
    AsTheChooser,
}

/// The size of the chooser's pictures, 240 by 180.
///
/// This and [`Apart::AsTheChooser`] must agree with the chooser's own rule,
/// `crates/kerf-app/src/joint_pictures.rs` (`SIZE` and `draw`): the case
/// (a kind's first, an entry's own), the parts pulled apart past each step
/// by half the largest width or thickness of either part, a locking piece
/// drawn out by its travel and half that again, the view framed on the
/// joint, and the size. The library the user sees is the chooser's, so a
/// change to either must be made to both.
const CHOOSER_SIZE: ImageSize = ImageSize {
    width: 240,
    height: 180,
};

/// Draws case `case` (counted from 1) of the kind `key`, together, or with
/// its parts pulled apart by `apart` past each step's travel, and writes
/// the picture to `out` as a PNG. Returns a line that says what was drawn.
///
/// # Errors
///
/// Returns an error if the kind or the case is not there, if its joint
/// does not fit, or if the picture cannot be drawn or written.
pub fn joint_shot(
    key: &str,
    out: &Path,
    case: usize,
    apart: Option<Length>,
) -> Result<String, CliError> {
    files::check_picture_target(out)?;
    let registry = Registry::builtin();
    let kind = registry.kind(key).ok_or_else(|| CliError::NoKind {
        key: key.to_owned(),
        known: registry
            .kinds()
            .map(|kind| kind.key())
            .collect::<Vec<_>>()
            .join(", "),
    })?;
    draw(
        &registry,
        kind,
        case,
        apart.map_or(Apart::Together, Apart::By),
        out,
    )
}

/// `joint-library`: a picture of every kind in the registry, its first
/// case, and of every named entry of every kind, the case the entry names
/// as its picture (`docs/adr/0021-the-library-and-joining-several.md`),
/// each drawn as the window's chooser draws it ([`CHOOSER_SIZE`]), into
/// `folder`. Returns a
/// line for each picture and a last line with how many.
///
/// # Errors
///
/// As [`joint_shot`]: the folder is not there, or a picture cannot be
/// drawn or written. Every file's place is checked before any is drawn.
pub fn joint_library(folder: &Path) -> Result<String, CliError> {
    library(&Registry::builtin(), folder).map(|lines| lines.join("\n"))
}

/// One picture of the library: its file's name, its kind and its case,
/// counted from 1.
struct Picture<'a> {
    file: String,
    kind: &'a dyn JointKind,
    case: usize,
}

/// The pictures of `registry`'s library, in the order of their files'
/// names: for the kind numbered `k` (from 1, in the registry's order),
/// `kk-key-00-name.png` for the kind, its first case, and then
/// `kk-key-ee-name.png` for its entry numbered `e` (from 1, in the order
/// the chooser lists them), the case the entry names. Numbers have two
/// figures so that the names sort as the chooser lists them.
fn pictures(registry: &Registry) -> Vec<Picture<'_>> {
    let mut found = Vec::new();
    for (place, kind) in registry.kinds().enumerate() {
        let number = place + 1;
        found.push(Picture {
            file: format!("{number:02}-{}-00-{}.png", kind.key(), slug(kind.name())),
            kind,
            case: 1,
        });
        for (entry_place, entry) in kind.variants().iter().enumerate() {
            found.push(Picture {
                file: format!(
                    "{number:02}-{}-{:02}-{}.png",
                    kind.key(),
                    entry_place + 1,
                    slug(entry.name)
                ),
                kind,
                case: entry.case + 1,
            });
        }
    }
    found
}

/// A name for a file: its letters and figures in small letters, anything
/// else between them one `-`. "Half-blind dovetail" is
/// `half-blind-dovetail`.
fn slug(name: &str) -> String {
    let mut made = String::new();
    for letter in name.chars() {
        if letter.is_ascii_alphanumeric() {
            made.push(letter.to_ascii_lowercase());
        } else if !made.is_empty() && !made.ends_with('-') {
            made.push('-');
        }
    }
    made.trim_end_matches('-').to_owned()
}

/// Draws every picture of `registry`'s library into `folder`.
fn library(registry: &Registry, folder: &Path) -> Result<Vec<String>, CliError> {
    let all = pictures(registry);
    for picture in &all {
        files::check_picture_target(&folder.join(&picture.file))?;
    }
    let mut said = Vec::new();
    for picture in &all {
        let out = folder.join(&picture.file);
        said.push(draw(
            registry,
            picture.kind,
            picture.case,
            Apart::AsTheChooser,
            &out,
        )?);
    }
    said.push(format!(
        "wrote {} pictures of {} joints to {}",
        all.len(),
        registry.kinds().count(),
        folder.display()
    ));
    Ok(said)
}

/// Draws case `case` (counted from 1) of `kind` from `registry`, as
/// [`joint_shot`] does.
fn draw(
    registry: &Registry,
    kind: &dyn JointKind,
    case: usize,
    how: Apart,
    out: &Path,
) -> Result<String, CliError> {
    let key = kind.key();
    let cases = kind.cases();
    let chosen = case
        .checked_sub(1)
        .and_then(|place| cases.get(place))
        .ok_or_else(|| CliError::NoCase {
            key: key.to_owned(),
            count: cases.len(),
            asked: case,
        })?;
    if matches!(how, Apart::By(apart) if apart < Length::ZERO) {
        return Err(CliError::BackwardsApart);
    }
    let document = &chosen.document;
    let derived = derive(document, registry);
    let Some(joint) = document.joints().first() else {
        return Err(CliError::CaseDoesNotFit {
            key: key.to_owned(),
            number: case,
            why: "it holds no joint".to_owned(),
        });
    };
    // `derive` works out every joint of the document it is given, so the
    // case's first joint is there; were it not, the case is refused as one
    // that did not work out, and nothing panics.
    let Some(worked) = derived.joints.get(&joint.id) else {
        return Err(CliError::CaseDoesNotFit {
            key: key.to_owned(),
            number: case,
            why: "its joint was not worked out".to_owned(),
        });
    };
    let result = match (&worked.state, &worked.result) {
        (JointState::Fits, Some(result)) => result,
        (JointState::DoesNotFit(why), _) => {
            return Err(CliError::CaseDoesNotFit {
                key: key.to_owned(),
                number: case,
                why: why.show(document),
            });
        }
        (JointState::Fits, None) => {
            return Err(CliError::CaseDoesNotFit {
                key: key.to_owned(),
                number: case,
                why: "it has no result".to_owned(),
            });
        }
    };
    let parts = joint.meeting.parts();
    // The chooser pulls the parts apart by half the largest width or
    // thickness of either part: enough to see between them.
    let mut across = 0_i64;
    for part in parts {
        if let Some(size) = document.size_of(part) {
            across = across.max(size.width.nm()).max(size.thickness.nm());
        }
    }
    let (apart, size) = match how {
        Apart::Together => (None, SIZE),
        Apart::By(apart) => (Some(apart), SIZE),
        Apart::AsTheChooser => (Some(Length::from_nm(across / 2)), CHOOSER_SIZE),
    };

    // How far each part is moved, in the world, in whole nanometres.
    let mut moved = [Point3::default(); 2];
    if let Some(apart) = apart {
        for step in &result.steps {
            let part = parts[step.moves & 1];
            let Some(stance) = stance(document, part) else {
                continue;
            };
            let way = stance.direction(step.along);
            let by = step
                .travel
                .nm()
                .checked_add(apart.nm())
                .and_then(|by| {
                    if way.positive {
                        Some(by)
                    } else {
                        by.checked_neg()
                    }
                })
                .ok_or(CliError::TooFarApart)?;
            let offset = Point3::default().with(way.axis, Length::from_nm(by));
            moved[step.moves & 1] = moved[step.moves & 1]
                .checked_add(offset)
                .ok_or(CliError::TooFarApart)?;
        }
    }

    // The view frames the joint, not the whole of two long parts: the box
    // round both finished parts where they stand, cut down to `reach`
    // each way of the joint's mark. `reach` is twice the largest size
    // across either part, with the distance they were pulled apart.
    let mut pulled = 0_i64;
    for by in &moved {
        let mut far = 0_i64;
        for along in [by.x, by.y, by.z] {
            far = along
                .nm()
                .checked_abs()
                .and_then(|along| far.checked_add(along))
                .ok_or(CliError::TooFarApart)?;
        }
        pulled = pulled.max(far);
    }
    let reach = across.saturating_mul(2).saturating_add(pulled);
    let mut framed: Option<Extent> = None;

    let mut items = Vec::new();
    for (place, part) in parts.into_iter().enumerate() {
        let (Some(shaped), Some(stored)) = (derived.parts.get(&part), document.part(part)) else {
            continue;
        };
        let mesh = solid_mesh(&shaped.solid)?;
        let mut placement = stored.placement.clone();
        placement.origin = placement
            .origin
            .checked_add(moved[place])
            .ok_or(CliError::TooFarApart)?;
        if let (Some(own), Some(stance)) = (shaped.solid.bounds(), Stance::of(&placement))
            && let Some(world) = stance.extent(own)
        {
            framed = Some(match framed {
                None => world,
                Some(so_far) => hull(so_far, world),
            });
        }
        items.push(Item {
            id: part.get(),
            mesh: Arc::new(mesh),
            placement: rigid_mm(&placement),
            colour: SHADES[place],
            look: Look::Solid,
            mark: Mark::None,
            pickable: false,
            troubled: false,
        });
    }
    // What the joint brings with it, as the app's library picture draws it
    // (`kerf-app`'s `joint_pictures`): in a shade of its part's wood, riding
    // with the part it sits in; pulled apart, one that locks the joint is
    // drawn out of its part first, as far as it travels and half the
    // distance asked for beyond. One with no solid, a screw, is not drawn.
    for accessory in &result.accessories {
        let Some(solid) = &accessory.solid else {
            continue;
        };
        let place = accessory.within & 1;
        let Some(stored) = document.part(parts[place]) else {
            continue;
        };
        let mut placement = stored.placement.clone();
        let mut by = moved[place];
        if let Some(apart) = apart
            && accessory.locks
            && let Some(stance) = Stance::of(&placement)
        {
            let way = stance.direction(accessory.out);
            let far = accessory
                .travel
                .nm()
                .checked_add(apart.nm() / 2)
                .and_then(|far| {
                    if way.positive {
                        Some(far)
                    } else {
                        far.checked_neg()
                    }
                })
                .ok_or(CliError::TooFarApart)?;
            by = by
                .checked_add(Point3::default().with(way.axis, Length::from_nm(far)))
                .ok_or(CliError::TooFarApart)?;
        }
        placement.origin = placement
            .origin
            .checked_add(by)
            .ok_or(CliError::TooFarApart)?;
        let mesh = solid_mesh(solid)?;
        if let (Some(own), Some(stance)) = (solid.bounds(), Stance::of(&placement))
            && let Some(world) = stance.extent(own)
        {
            framed = Some(match framed {
                None => world,
                Some(so_far) => hull(so_far, world),
            });
        }
        items.push(Item {
            id: parts[place].get(),
            mesh: Arc::new(mesh),
            placement: rigid_mm(&placement),
            colour: accessory_colour(SHADES[place]),
            look: Look::Solid,
            mark: Mark::None,
            pickable: false,
            troubled: false,
        });
    }
    let scene = Scene {
        items,
        ground: Some(Ground::for_units(document.units())),
    };
    let framed = framed.ok_or(CliError::NothingLeft("joint"))?;
    let mut lowest = framed.min;
    let mut highest = framed.max;
    for axis in Axis::ALL {
        let middle = worked.at.along(axis).nm();
        let low = lowest.along(axis).nm().max(middle.saturating_sub(reach));
        let high = highest.along(axis).nm().min(middle.saturating_add(reach));
        lowest = lowest.with(axis, Length::from_nm(low.min(high)));
        highest = highest.with(axis, Length::from_nm(high.max(low)));
    }
    let (lowest, highest) = (point_mm(lowest), point_mm(highest));
    let rendered = render_scene_offscreen(&scene, &Camera::home(lowest, highest), size)?;
    kerf_io::write_in_one_step(out, &png(&rendered.image)?)?;
    let shown = |apart| kerf_core::units::show(apart, document.units());
    let how = match (how, apart) {
        (Apart::AsTheChooser, Some(apart)) => format!(
            "pulled apart {} past each step, as the chooser draws it",
            shown(apart)
        ),
        (_, Some(apart)) => format!("pulled apart {} past each step", shown(apart)),
        (_, None) => "together".to_owned(),
    };
    Ok(format!(
        "wrote {}: {}, case {case} of {} ({}), {how}, {} x {}, drawn by {}",
        out.display(),
        kind.key(),
        cases.len(),
        chosen.name,
        size.width,
        size.height,
        rendered.adapter
    ))
}

/// The box round two boxes.
fn hull(one: Extent, other: Extent) -> Extent {
    let mut found = one;
    for axis in Axis::ALL {
        found.min = found
            .min
            .with(axis, one.min.along(axis).min(other.min.along(axis)));
        found.max = found
            .max
            .with(axis, one.max.along(axis).max(other.max.along(axis)));
    }
    found
}

/// How a part's frame stands in the world, if it stands square.
fn stance(document: &Document, part: PartId) -> Option<Stance> {
    Stance::of(&document.part(part)?.placement)
}

/// `image` as the bytes of a PNG file, encoded in memory so that a failure
/// leaves no half file behind. As `shot` writes its pictures.
fn png(image: &Image) -> Result<Vec<u8>, CliError> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.size.width, image.size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.rgba)?;
    writer.finish()?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use kerf_core::Joint;
    use kerf_joints::{Butt, Case, Finding, Param, Refusal, Says, Site, Values, Variant};

    use super::*;

    /// The butt under another key, with two named entries whose pictures
    /// are its second and third cases. Made up for this test.
    struct Entries;

    /// `case` with its joint made one of [`Entries`].
    fn as_entries(case: Case) -> Case {
        let mut contents = case.document.contents().clone();
        for joint in &mut contents.joints {
            "made-up-entries".clone_into(&mut joint.kind);
        }
        Case {
            name: case.name,
            document: Document::new(contents).unwrap(),
        }
    }

    impl JointKind for Entries {
        fn key(&self) -> &'static str {
            "made-up-entries"
        }
        fn rules(&self) -> u32 {
            Butt.rules()
        }
        fn name(&self) -> &'static str {
            "Made-up entries"
        }
        fn about(&self) -> &'static str {
            "Made up for the test of the library's pictures."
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
        fn cut(&self, site: &Site, values: &Values) -> Result<kerf_joints::JointResult, Says> {
            Butt.cut(site, values)
        }
        fn cases(&self) -> Vec<Case> {
            Butt.cases().into_iter().map(as_entries).collect()
        }
        fn refusals(&self) -> Vec<Refusal> {
            Vec::new()
        }
        fn variants(&self) -> Vec<Variant> {
            vec![
                Variant {
                    name: "Made-up: second case",
                    about: "Made up.",
                    settings: Vec::new(),
                    case: 1,
                },
                Variant {
                    name: "Made up third (case)",
                    about: "Made up.",
                    settings: Vec::new(),
                    case: 2,
                },
            ]
        }
    }

    #[test]
    fn a_name_becomes_a_file_name() {
        assert_eq!(slug("Half-blind dovetail"), "half-blind-dovetail");
        assert_eq!(slug("Made-up: second case"), "made-up-second-case");
        assert_eq!(slug("Made up third (case)"), "made-up-third-case");
    }

    /// The library of the butt and the made-up kind: one picture for each
    /// kind and one for each of the two entries, named to sort as the
    /// chooser lists them, each a PNG of 1280 x 720, and the entries'
    /// pictures their own cases, so all four differ.
    #[test]
    fn the_library_draws_every_kind_and_every_entry() {
        let folder =
            std::env::temp_dir().join(format!("kerf-cli-joint-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let registry = Registry::of(vec![Box::new(Butt), Box::new(Entries)]);
        let said = library(&registry, &folder).unwrap();
        let mut written: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        written.sort();
        assert_eq!(
            written,
            [
                "01-butt-00-butt.png",
                "02-made-up-entries-00-made-up-entries.png",
                "02-made-up-entries-01-made-up-second-case.png",
                "02-made-up-entries-02-made-up-third-case.png",
            ]
        );
        assert_eq!(said.len(), 5);
        // Pulled apart as the chooser pulls them: half the largest width or
        // thickness of either part. The butt's first case is a rail 223/64
        // by 97/64 against a post 225/64 square: 225 x 396,875 = 89,296,875
        // nm, halved to the whole nanometre below, 44,648,437, a hair under
        // 112 1/2 sixty-fourths, so shown as ~1 3/4 (112/64).
        assert!(
            said[0].contains(
                "pulled apart ~1 3/4\" past each step, as the chooser draws it, 240 x 180"
            ),
            "{}",
            said[0]
        );
        assert!(said[2].contains("case 2 of "), "{}", said[2]);
        assert!(said[3].contains("case 3 of "), "{}", said[3]);
        assert_eq!(
            said[4],
            format!("wrote 4 pictures of 2 joints to {}", folder.display())
        );
        let bytes: Vec<Vec<u8>> = written
            .iter()
            .map(|file| std::fs::read(folder.join(file)).unwrap())
            .collect();
        for (file, picture) in written.iter().zip(&bytes) {
            let decoder = png::Decoder::new(std::io::Cursor::new(picture));
            let reader = decoder.read_info().unwrap();
            let info = reader.info();
            // The chooser's size (`kerf-app`'s `joint_pictures::SIZE`).
            assert_eq!((info.width, info.height), (240, 180), "{file}");
        }
        // The made-up kind's own picture is the butt's first case, so it
        // matches the butt's; its entries are other cases.
        assert_eq!(bytes[0], bytes[1]);
        assert_ne!(bytes[1], bytes[2]);
        assert_ne!(bytes[1], bytes[3]);
        assert_ne!(bytes[2], bytes[3]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A joint that brings a peg is drawn with it: the picture differs from
    /// the same joint whose peg has no solid, together and pulled apart,
    /// and pulled apart the locking peg is drawn out of its post, so that
    /// picture differs from the one together. The pictures are kept in
    /// `KERF_PEG_PICTURES` where that is set, to be looked at.
    #[test]
    fn a_joint_is_drawn_with_what_it_brings() {
        use crate::made_up::Pegged;
        let folder =
            std::env::temp_dir().join(format!("kerf-cli-joint-shot-peg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut drawn = Vec::new();
        for bare in [false, true] {
            let registry = Registry::of(vec![Box::new(Pegged { bare })]);
            let kind = registry.kinds().next().unwrap();
            for apart in [None, Some(Length::from_nm(50_800_000))] {
                let out = folder.join(format!("bare-{bare}-apart-{}.png", apart.is_some()));
                draw(
                    &registry,
                    kind,
                    1,
                    apart.map_or(Apart::Together, Apart::By),
                    &out,
                )
                .unwrap();
                drawn.push(std::fs::read(&out).unwrap());
            }
        }
        if let Some(keep) = std::env::var_os("KERF_PEG_PICTURES") {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let entry = entry.unwrap();
                std::fs::copy(entry.path(), Path::new(&keep).join(entry.file_name())).unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(&folder);
        let [together, apart, bare_together, bare_apart] = drawn.as_slice() else {
            panic!("four pictures");
        };
        assert_ne!(together, bare_together, "the peg does not show together");
        assert_ne!(apart, bare_apart, "the peg does not show pulled apart");
        assert_ne!(together, apart);
    }

    /// A folder that is not there is refused before anything is drawn.
    #[test]
    fn a_missing_folder_is_refused() {
        let folder = std::env::temp_dir().join(format!(
            "kerf-cli-joint-library-missing-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let registry = Registry::of(vec![Box::new(Butt)]);
        assert!(matches!(
            library(&registry, &folder),
            Err(CliError::NoSuchFolder { .. })
        ));
        assert!(!folder.exists());
    }
}
