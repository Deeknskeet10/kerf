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
//! How the parts and what the joint brings are moved, and the box the
//! view frames, are `kerf_joints::pulled_apart`'s, the rule the window's
//! chooser draws by: this file meshes and draws what it lays out.

use std::path::Path;
use std::sync::Arc;

use kerf_core::{Length, PartId, Placement};
use kerf_geom::{Mesh, point_mm, rigid_mm, solid_mesh};
use kerf_joints::{JointKind, NotLaid, Pull, Registry, derive, pulled_apart};
use kerf_render::{
    Camera, Ground, Image, Item, JOINT_PICTURE_SIZE, JOINT_SHADES, Look, Mark, Scene,
    accessory_colour, render_scene_offscreen,
};

use crate::error::CliError;
use crate::files;
use crate::shot::SIZE;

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
        apart.map_or(Pull::Together, Pull::By),
        out,
    )
}

/// `joint-library`: a picture of every kind in the registry, its first
/// case, and of every named entry of every kind, the case the entry names
/// as its picture (`docs/adr/0021-the-library-and-joining-several.md`),
/// each drawn as the window's chooser draws it, at
/// [`kerf_render::JOINT_PICTURE_SIZE`], into `folder`. Returns a line for
/// each picture and a last line with how many.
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
            Pull::ToSee,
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
/// [`joint_shot`] does: pulled as `pull` says, at the chooser's size where
/// it is [`Pull::ToSee`], as the library draws it, and at `shot`'s
/// otherwise.
fn draw(
    registry: &Registry,
    kind: &dyn JointKind,
    case: usize,
    pull: Pull,
    out: &Path,
) -> Result<String, CliError> {
    let staged = staged(registry, kind, case, pull)?;
    let scene = Scene {
        items: staged.items,
        ground: Some(Ground::for_units(staged.units)),
    };
    let size = if pull == Pull::ToSee {
        JOINT_PICTURE_SIZE
    } else {
        SIZE
    };
    let camera = Camera::home(point_mm(staged.frame.0), point_mm(staged.frame.1));
    let rendered = render_scene_offscreen(&scene, &camera, size)?;
    kerf_io::write_in_one_step(out, &png(&rendered.image)?)?;
    let shown = |apart| kerf_core::units::show(apart, staged.units);
    let said = match (pull, staged.past) {
        (Pull::ToSee, Some(apart)) => format!(
            "pulled apart {} past each step, as the chooser draws it",
            shown(apart)
        ),
        (_, Some(apart)) => format!("pulled apart {} past each step", shown(apart)),
        (_, None) => "together".to_owned(),
    };
    Ok(format!(
        "wrote {}: {}, case {case} of {} ({}), {said}, {} x {}, drawn by {}",
        out.display(),
        kind.key(),
        staged.count,
        staged.name,
        size.width,
        size.height,
        rendered.adapter
    ))
}

/// A picture laid out by `kerf_joints::pulled_apart` and meshed, before it
/// is drawn: what is in it, the box the camera frames in the world, and
/// how far the parts were pulled past each step.
struct Staged {
    items: Vec<Item>,
    frame: (kerf_core::Point3, kerf_core::Point3),
    past: Option<Length>,
    units: kerf_core::Units,
    name: String,
    count: usize,
}

/// Lays out case `case` (counted from 1) of `kind` from `registry`, and
/// meshes each part, and each thing its joint brings that has a solid,
/// where it is drawn.
///
/// The loop from a laid-out joint to the things drawn is written twice:
/// here and in `kerf-app`'s `joint_pictures::draw`, which draws the
/// chooser's pictures. It cannot be shared, since `kerf-render`, the one
/// crate both use for drawing, may not depend on `kerf-joints`. ADR 0021
/// holds that `joint-library`'s pictures are the chooser's pixel for
/// pixel, so a change to one is made to the other. The shades and the
/// size are `kerf-render`'s, one for both.
fn staged(
    registry: &Registry,
    kind: &dyn JointKind,
    case: usize,
    pull: Pull,
) -> Result<Staged, CliError> {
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
    let document = &chosen.document;
    let does_not_fit = |why: &str| CliError::CaseDoesNotFit {
        key: key.to_owned(),
        number: case,
        why: why.to_owned(),
    };
    let derived = derive(document, registry);
    let joint = document
        .joints()
        .first()
        .ok_or_else(|| does_not_fit("it holds no joint"))?;
    let laid = pulled_apart(document, &derived, joint.id, pull).map_err(|why| match why {
        NotLaid::Backwards => CliError::BackwardsApart,
        NotLaid::TooFar => CliError::TooFarApart,
        NotLaid::NoShape => CliError::NothingLeft("joint"),
        // `derive` works out every joint of the document it is given, so
        // the case's first joint is there; were it not, the case is refused
        // as one that did not work out, and nothing panics.
        NotLaid::NoJoint | NotLaid::NotWorkedOut => does_not_fit("its joint was not worked out"),
        NotLaid::DoesNotFit(Some(why)) => does_not_fit(&why.show(document)),
        NotLaid::DoesNotFit(None) => does_not_fit("it has no result"),
        NotLaid::ThirdPart => does_not_fit("its joint names a third part"),
    })?;
    // It fits, so it has a result: `pulled_apart` says so.
    let accessories = derived
        .joints
        .get(&joint.id)
        .and_then(|worked| worked.result.as_ref())
        .map_or(&[][..], |result| &result.accessories);
    let parts = joint.meeting.parts();
    let mut items = Vec::new();
    for ((place, part), by) in parts.into_iter().enumerate().zip(laid.parts) {
        let (Some(shaped), Some(stored)) = (derived.parts.get(&part), document.part(part)) else {
            continue;
        };
        let mut placement = stored.placement.clone();
        placement.origin = placement
            .origin
            .checked_add(by)
            .ok_or(CliError::TooFarApart)?;
        items.push(item(
            part,
            solid_mesh(&shaped.solid)?,
            &placement,
            JOINT_SHADES[place],
        ));
    }
    // What the joint brings with it, in a shade of its part's wood. One
    // with no solid, a screw, is not drawn.
    for (accessory, carried) in accessories.iter().zip(&laid.accessories) {
        let Some(solid) = &accessory.solid else {
            continue;
        };
        let (Some(part), Some(shade)) =
            (parts.get(carried.within), JOINT_SHADES.get(carried.within))
        else {
            continue;
        };
        let Some(stored) = document.part(*part) else {
            continue;
        };
        let mut placement = stored.placement.clone();
        placement.origin = placement
            .origin
            .checked_add(carried.by)
            .ok_or(CliError::TooFarApart)?;
        items.push(item(
            *part,
            solid_mesh(solid)?,
            &placement,
            accessory_colour(*shade),
        ));
    }
    Ok(Staged {
        items,
        frame: (laid.frame.min, laid.frame.max),
        past: laid.past,
        units: document.units(),
        name: chosen.name.clone(),
        count: cases.len(),
    })
}

/// One thing drawn: `mesh`, of `part` or of what sits in it, standing at
/// `placement`, in `colour`.
fn item(part: PartId, mesh: Mesh, placement: &Placement, colour: [u8; 3]) -> Item {
    Item {
        id: part.get(),
        mesh: Arc::new(mesh),
        placement: rigid_mm(placement),
        colour,
        look: Look::Solid,
        mark: Mark::None,
        pickable: false,
        troubled: false,
    }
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
    use kerf_core::{Document, Joint, Point3};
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

    /// The help of `joint-library` gives the files' names as a pattern, and
    /// every name the command would write for the built-in registry is
    /// that pattern filled in: the kind's place and the entry's in two
    /// figures, the kind's key, the name as a file's.
    #[test]
    fn the_help_names_the_files_the_library_writes() {
        use clap::CommandFactory as _;
        let cli = crate::Cli::command();
        let help = cli
            .find_subcommand("joint-library")
            .and_then(clap::Command::get_long_about)
            .map(ToString::to_string)
            .unwrap();
        let (kind_pattern, entry_pattern) = ("NN-KEY-00-NAME.png", "NN-KEY-EE-NAME.png");
        assert!(help.contains(kind_pattern), "{help}");
        assert!(help.contains(entry_pattern), "{help}");
        let registry = Registry::builtin();
        let mut expected = Vec::new();
        for (place, kind) in registry.kinds().enumerate() {
            let filled = |pattern: &str, entry: usize, name: &str| {
                pattern
                    .replace("NN", &format!("{:02}", place + 1))
                    .replace("EE", &format!("{entry:02}"))
                    .replace("KEY", kind.key())
                    .replace("NAME", &slug(name))
            };
            expected.push(filled(kind_pattern, 0, kind.name()));
            for (entry, variant) in kind.variants().iter().enumerate() {
                expected.push(filled(entry_pattern, entry + 1, variant.name));
            }
        }
        let named: Vec<String> = pictures(&registry)
            .into_iter()
            .map(|picture| picture.file)
            .collect();
        assert_eq!(named, expected);
        assert!(named.len() > registry.kinds().count(), "no entry is named");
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
            // The chooser's size, `kerf_render::JOINT_PICTURE_SIZE`.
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
                    apart.map_or(Pull::Together, Pull::By),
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

    /// The library draws the butt's first case with the made-up locking peg
    /// as `kerf_joints::pulled_apart` lays it out, pulled to be seen: the
    /// frame from (-44,648,437, -44,648,437, 412,551,563) to (178,593,750,
    /// 44,648,438, 762,000,000) nm and the parts 44,648,437 nm past each
    /// step, as `crates/kerf-joints/tests/apart.rs` works them out by hand
    /// (`pulled_to_see_the_parts_go_half_the_largest_size_past_each_step`),
    /// with the post, the rail and the peg drawn.
    #[test]
    fn the_library_frames_as_the_joint_is_laid_out() {
        let kind = crate::made_up::Pegged { bare: false };
        let registry = Registry::of(vec![Box::new(crate::made_up::Pegged { bare: false })]);
        let chooser = staged(&registry, &kind, 1, Pull::ToSee).unwrap();
        assert_eq!(chooser.past, Some(Length::from_nm(44_648_437)));
        assert_eq!(
            chooser.frame,
            (
                Point3::from_nm(-44_648_437, -44_648_437, 412_551_563),
                Point3::from_nm(178_593_750, 44_648_438, 762_000_000)
            )
        );
        assert_eq!(chooser.items.len(), 3);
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
