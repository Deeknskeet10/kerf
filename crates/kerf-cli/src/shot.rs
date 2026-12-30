// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `shot`: a picture with no window, of a project or of the built-in demo
//! part.
//!
//! The two are drawn by different paths of the renderer, on purpose. The
//! demo part goes through the plain one, one mesh in one colour, whose
//! picture is held against `nix/reference/shot.png` byte for byte and must
//! not change. A project goes through `kerf_render::SceneBuilder`, the one
//! place a document becomes a scene, so the picture shows the project the
//! way the app's view does.
//!
//! A project's parts are drawn as they will be cut: the project is worked
//! out by `kerf_joints::derive`, each part's finished solid is meshed by the
//! default kernel in line (`kerf_geom::Meshes::mesh`), and the meshes are
//! handed to the scene builder (`docs/adr/0013-what-a-joint-does-to-a-part.md`,
//! "Who works it out"). A part whose joint does not fit wears the trouble
//! mark, and the line that is printed counts them.

use std::path::Path;

use kerf_core::{Document, LayerId, Length, Point3, Visibility, demo};
use kerf_geom::{Meshes, RigidMm};
use kerf_joints::{Registry, derive};
use kerf_render::{
    AccessoryShape, Camera, Ground, Image, ImageSize, Scene, SceneBuilder, Shapes, Showing,
    render_offscreen, render_scene_offscreen,
};

use crate::demo::{blank, mesh};
use crate::error::CliError;
use crate::files;

/// The size of the picture, from `docs/milestone-0-plan.md`, section 6C.
pub const SIZE: ImageSize = ImageSize {
    width: 1280,
    height: 720,
};

/// How far the view of a project with nothing to draw reaches from the
/// origin, each way along the ground: a metre. That is the patch of grid
/// the renderer lays under an empty scene, where a first part would be set
/// down.
const EMPTY_REACH: Length = Length::from_nm(1000 * Length::NM_PER_MM);

/// Draws the demo part in its home view and writes the picture to `out` as
/// a PNG. Returns a line that says what was written and which adapter drew
/// it.
///
/// # Errors
///
/// Returns an error if `out` cannot be written, the part cannot be built, or
/// the picture cannot be drawn or encoded.
pub fn shot(out: &Path) -> Result<String, CliError> {
    files::check_picture_target(out)?;

    let mesh = mesh(&blank(demo::LENGTH)?, &RigidMm::IDENTITY)?;
    let (lowest, highest) = mesh.bounds().ok_or(CliError::NothingLeft("demo part"))?;
    let rendered = render_offscreen(&mesh, &Camera::home(lowest, highest), SIZE)?;

    kerf_io::write_in_one_step(out, &png(&rendered.image)?)?;
    Ok(format!(
        "wrote {}: {} x {}, drawn by {}",
        out.display(),
        SIZE.width,
        SIZE.height,
        rendered.adapter
    ))
}

/// What a picture of a project leaves out or draws faintly, for that
/// picture only. The file is not changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leave {
    /// The names of layers to hide.
    pub hide: Vec<String>,
    /// The names of parts to draw as ghosts: every part of each name.
    pub ghost: Vec<String>,
}

/// Which way a picture of a project looks, and at what, for that picture
/// only. The default is the home view of everything drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    /// How far the eye is turned round from the home view, in degrees,
    /// counter-clockwise seen from above: 180 looks at the other side.
    pub turn_degrees: f64,
    /// How far the eye is above the level of what it looks at, in degrees,
    /// in place of the home view's; between -89 and 89.
    pub pitch_degrees: Option<f64>,
    /// The names of parts to look closely at: the view is the home view of
    /// the box round every part of these names, where any are given, and
    /// everything else that is drawn stays in the picture round them.
    pub close: Vec<String>,
}

/// Draws the project file `project` and writes the picture to `out` as a
/// PNG, with the layers and parts `leave` names hidden or ghosted, looking
/// the way `view` says. Returns a line that says what was written, how much of the project
/// is in it and which adapter drew it.
///
/// The picture is the project as the app shows it when it is opened, with
/// nothing selected: every part in the colour of its species with its edges
/// drawn and its joints cut, the parts of a ghosted layer faint, the parts
/// of a hidden layer left out, and the ground grid under them. A part with a
/// joint that does not fit, or whose shape the kernel cannot work out,
/// wears the trouble mark. The view is the home view of
/// the box round everything that is drawn, so the whole project is in the
/// picture.
///
/// A project with nothing to draw, because it has no parts or all of them
/// are in hidden layers, gives the ground grid alone: the patch about the
/// origin, seen from the home view of a square of ground [`EMPTY_REACH`]
/// each way.
///
/// # Errors
///
/// Returns an error that names the file if `out` cannot be written or is a
/// project itself, or if `project` cannot be opened or drawn; and an error
/// if the picture cannot be drawn or encoded.
pub fn shot_project(
    project: &Path,
    out: &Path,
    leave: &Leave,
    view: &View,
) -> Result<String, CliError> {
    files::check_picture_target(out)?;
    let mut document = kerf_io::load(project)?;
    // Both folders are there by now: the project was read from one, and the
    // picture's passed the check.
    if files::same_place(project, out)? {
        return Err(CliError::OverTheProject(out.to_owned()));
    }

    // The names are checked before anything is worked out, so that a name
    // misspelt is refused at once and not after every shape is.
    let (hidden, showing) = left_out(&document, leave).map_err(|missing| match missing {
        Missing::Layer(name) => CliError::NoSuchLayer {
            file: project.to_owned(),
            name,
        },
        Missing::Part(name) => CliError::NoSuchPart {
            file: project.to_owned(),
            name,
        },
    })?;
    let close = named_parts(&document, &view.close).map_err(|name| CliError::NoSuchPart {
        file: project.to_owned(),
        name,
    })?;
    // The joints are worked out before any layer is hidden: hiding is for
    // the picture and changes no part's shape.
    let shapes = shapes(&document, &Registry::builtin());
    for layer in hidden {
        let command = kerf_core::Command::SetVisibility {
            layer,
            visibility: Visibility::Hidden,
        };
        // Setting the visibility of a layer that is there is refused by no
        // rule of a document; the document is the picture's own copy and is
        // not saved. Were it refused, the layer is the one named.
        document.apply(command).map_err(|_| CliError::NoSuchLayer {
            file: project.to_owned(),
            name: document
                .layer(layer)
                .map_or_else(String::new, |layer| layer.name.clone()),
        })?;
    }

    let scene = SceneBuilder::new()
        .build_with_shapes(
            &document,
            &showing,
            &shapes,
            Some(Ground::for_units(document.units())),
        )
        .map_err(|source| CliError::NoShape {
            file: project.to_owned(),
            source,
        })?;
    // The box to look at: round the parts named closely, where any are
    // drawn, or else round everything drawn.
    let mut framed = scene.clone();
    framed.items.retain(|item| close.contains(&item.id));
    let (lowest, highest) = framed
        .bounds_mm()
        .or_else(|| scene.bounds_mm())
        .unwrap_or_else(empty_view);
    let mut camera = Camera::home(lowest, highest);
    camera.yaw_degrees += view.turn_degrees;
    if let Some(pitch) = view.pitch_degrees {
        camera.pitch_degrees = pitch;
    }
    let rendered = render_scene_offscreen(&scene, &camera, SIZE)?;

    kerf_io::write_in_one_step(out, &png(&rendered.image)?)?;
    let marked = scene.items.iter().filter(|item| item.troubled).count();
    Ok(format!(
        "wrote {}: {}{}, {} x {}, drawn by {}",
        out.display(),
        drawn(project, parts_drawn(&scene), document.parts().len()),
        troubled(marked),
        SIZE.width,
        SIZE.height,
        rendered.adapter
    ))
}

/// A name given to `--hide` or `--ghost` that the project does not have.
#[derive(Debug, PartialEq, Eq)]
enum Missing {
    /// No layer has this name.
    Layer(String),
    /// No part has this name.
    Part(String),
}

/// The layers to hide and the parts to ghost: every layer that has a name
/// given to `--hide`, and every part that has a name given to `--ghost`. A
/// project may give two layers one name, as it may two parts, and a name
/// stands for all that have it.
///
/// # Errors
///
/// The first name, hidden ones before ghosted ones, that no layer or no
/// part has.
fn left_out(document: &Document, leave: &Leave) -> Result<(Vec<LayerId>, Showing), Missing> {
    let mut hidden = Vec::new();
    for name in &leave.hide {
        let before = hidden.len();
        hidden.extend(
            document
                .layers()
                .iter()
                .filter(|layer| &layer.name == name)
                .map(|layer| layer.id),
        );
        if hidden.len() == before {
            return Err(Missing::Layer(name.clone()));
        }
    }
    let mut showing = Showing::default();
    for name in &leave.ghost {
        let named: Vec<_> = document
            .parts()
            .iter()
            .filter(|part| &part.name == name)
            .map(|part| part.id)
            .collect();
        if named.is_empty() {
            return Err(Missing::Part(name.clone()));
        }
        showing.ghosted.extend(named);
    }
    Ok((hidden, showing))
}

/// The numbers of every part that has one of `names`, as a scene's items
/// carry them.
///
/// # Errors
///
/// The first name no part has.
fn named_parts(document: &Document, names: &[String]) -> Result<Vec<u64>, String> {
    let mut found = Vec::new();
    for name in names {
        let before = found.len();
        found.extend(
            document
                .parts()
                .iter()
                .filter(|part| &part.name == name)
                .map(|part| part.id.get()),
        );
        if found.len() == before {
            return Err(name.clone());
        }
    }
    Ok(found)
}

/// The shape of every part of `document`, worked out as the app works it
/// out: the project by `kerf_joints::derive`, then each part's finished
/// solid meshed by the default kernel, equal solids once.
///
/// A part is troubled when one of its joints does not fit, so that the
/// shape drawn is missing what that joint would cut; or when its solid has
/// no mesh, and it is then handed none and drawn as its stored box. Either
/// way it wears the trouble mark. A part that `derive` could not work out
/// at all is handed nothing and drawn as its box.
///
/// What the joints bring with them is meshed the same way and handed over
/// with the part it sits in (`docs/adr/0020-what-a-joint-brings-with-it.md`),
/// as the app's shaper hands it. One with no solid, a screw, or whose
/// solid has no mesh, is not drawn: it sits inside its part, which is.
fn shapes(document: &Document, registry: &Registry) -> Shapes {
    let derived = derive(document, registry);
    let mut meshes = Meshes::new();
    let mut shapes = Shapes::default();
    for (part, shaped) in &derived.parts {
        if shaped.unsure {
            shapes.troubled.insert(*part);
        }
        match meshes.mesh(&shaped.solid) {
            Ok(mesh) => {
                shapes.meshes.insert(*part, mesh);
            }
            Err(_) => {
                shapes.troubled.insert(*part);
            }
        }
    }
    for fitted in derived.accessories(document) {
        let Some(solid) = &fitted.accessory.solid else {
            continue;
        };
        if let Ok(mesh) = meshes.mesh(solid) {
            shapes.accessories.push(AccessoryShape {
                part: fitted.part,
                mesh,
            });
        }
    }
    shapes
}

/// How many parts `scene` draws: its items' distinct numbers, since what a
/// joint brings with it is drawn as an item of its own with the number of
/// the part it sits in.
fn parts_drawn(scene: &Scene) -> usize {
    scene
        .items
        .iter()
        .map(|item| item.id)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// What the line says of the parts drawn with the trouble mark: nothing
/// when there are none.
fn troubled(marked: usize) -> String {
    match marked {
        0 => String::new(),
        1 => ", 1 of them marked because a joint in it does not fit or its shape cannot be \
               worked out"
            .to_owned(),
        _ => format!(
            ", {marked} of them marked because a joint in each does not fit or its shape cannot \
             be worked out"
        ),
    }
}

/// `length` in floating-point millimetres, for the renderer. `kerf-geom`
/// does the conversion, as for everything that is drawn: this crate holds
/// lengths as whole nanometres.
fn mm(length: Length) -> f64 {
    RigidMm::shift(Point3::new(length, Length::ZERO, Length::ZERO)).translation[0]
}

/// The box the view frames when a project has nothing to draw: a square of
/// ground about the origin, as its lowest corner and its highest.
fn empty_view() -> ([f64; 3], [f64; 3]) {
    let reach = mm(EMPTY_REACH);
    ([-reach, -reach, 0.0], [reach, reach, 0.0])
}

/// What a picture of `project` holds, in words: `shown` of its `all` parts.
/// The parts left out are those of hidden layers.
fn drawn(project: &Path, shown: usize, all: usize) -> String {
    let project = project.display();
    let parts = |count: usize| {
        if count == 1 {
            "1 part".to_owned()
        } else {
            format!("{count} parts")
        }
    };
    if all == 0 {
        format!("the ground alone, because {project} has no parts")
    } else if shown == 0 {
        format!("the ground alone, because every part of {project} is in a hidden layer")
    } else if shown == all {
        format!("{} of {project}", parts(all))
    } else {
        format!(
            "{shown} of the {} of {project}, the rest being in hidden layers",
            parts(all)
        )
    }
}

/// `image` as the bytes of a PNG file.
///
/// The picture is encoded in memory first, so that a failure leaves no half
/// file behind.
fn png(image: &Image) -> Result<Vec<u8>, CliError> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.size.width, image.size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // The renderer hands over sRGB-encoded bytes, and the file says so.
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.rgba)?;
    writer.finish()?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2 x 1 picture, one red pixel and one half-clear blue one, comes
    /// back from a PNG decoder as the same eight bytes.
    #[test]
    fn a_picture_survives_the_trip_through_a_png() {
        let image = Image {
            size: ImageSize {
                width: 2,
                height: 1,
            },
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 128],
        };
        let bytes = png(&image).unwrap();

        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(&pixels[..frame.buffer_size()], &image.rgba[..]);
    }

    /// The encoder refuses a picture whose bytes do not fill its size, and
    /// that comes back as an error.
    #[test]
    fn a_picture_with_too_few_bytes_is_an_error() {
        let image = Image {
            size: ImageSize {
                width: 2,
                height: 2,
            },
            rgba: vec![0; 8],
        };
        assert!(matches!(png(&image), Err(CliError::Png(_))));
    }

    /// A joint that brings a peg: the peg is handed over with the post it
    /// sits in and drawn as an item of its own with the post's number, so
    /// the scene has three items and draws two parts, and the picture with
    /// it differs from the one without. A peg with no solid is not drawn.
    #[test]
    fn what_a_joint_brings_is_drawn_with_its_part_and_not_counted_as_one() {
        use crate::made_up::{Pegged, as_pegged};
        use kerf_joints::JointKind;
        let document = as_pegged(&kerf_joints::Butt.cases()[0].document);
        let registry = Registry::of(vec![Box::new(Pegged { bare: false })]);
        let handed = shapes(&document, &registry);
        assert_eq!(handed.accessories.len(), 1);
        let second = document.joints()[0].meeting.parts()[1];
        assert_eq!(handed.accessories[0].part, second);
        let build = |shapes: &Shapes| {
            SceneBuilder::new()
                .build_with_shapes(&document, &Showing::default(), shapes, None)
                .unwrap()
        };
        let with = build(&handed);
        assert_eq!(with.items.len(), 3);
        assert_eq!(parts_drawn(&with), 2);
        let mut bare_shapes = handed.clone();
        bare_shapes.accessories.clear();
        let without = build(&bare_shapes);
        assert_eq!(parts_drawn(&without), 2);
        // Both seen from where the scene with the peg is framed.
        let (lowest, highest) = with.bounds_mm().unwrap();
        let camera = Camera::home(lowest, highest);
        let one = render_scene_offscreen(&with, &camera, SIZE).unwrap();
        let other = render_scene_offscreen(&without, &camera, SIZE).unwrap();
        assert_ne!(one.image.rgba, other.image.rgba, "the peg does not show");

        let registry = Registry::of(vec![Box::new(Pegged { bare: true })]);
        assert!(shapes(&document, &registry).accessories.is_empty());
    }

    /// A metre is 1,000 mm each way from the origin, and the ground is at
    /// Z = 0.
    #[test]
    fn a_project_with_nothing_to_draw_is_seen_as_a_square_of_ground() {
        assert_eq!(
            empty_view(),
            ([-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 0.0])
        );
    }

    /// Every case of every kind in the registry: each part is handed the
    /// mesh of its finished solid, as the kernel makes it, and none is
    /// troubled.
    #[test]
    fn each_part_of_a_joint_that_fits_is_handed_its_finished_shape() {
        let registry = Registry::builtin();
        for kind in registry.kinds() {
            for case in kind.cases() {
                let document = &case.document;
                let shapes = shapes(document, &registry);
                assert!(shapes.troubled.is_empty(), "{}", case.name);
                assert_eq!(shapes.meshes.len(), document.parts().len(), "{}", case.name);
                let derived = derive(document, &registry);
                for (part, mesh) in &shapes.meshes {
                    let solid = &derived.parts[part].solid;
                    assert_eq!(
                        **mesh,
                        kerf_geom::solid_mesh(solid).unwrap(),
                        "{}",
                        case.name
                    );
                }
            }
        }
    }

    /// Every refusal of every kind: both parts of a joint that does not fit
    /// are troubled, and each is still handed a mesh, of its solid with
    /// nothing cut, so that it is drawn where it stands.
    #[test]
    fn both_parts_of_a_joint_that_does_not_fit_are_troubled() {
        let registry = Registry::builtin();
        for kind in registry.kinds() {
            for refusal in kind.refusals() {
                let document = &refusal.case.document;
                let shapes = shapes(document, &registry);
                let all: std::collections::BTreeSet<_> =
                    document.parts().iter().map(|part| part.id).collect();
                assert_eq!(shapes.troubled, all, "{}", refusal.case.name);
                assert_eq!(shapes.meshes.len(), all.len(), "{}", refusal.case.name);
            }
        }
    }

    /// Two layers named "Frame" and one named "Top": hiding "Frame" hides
    /// both, and a name no layer or part has is refused, by name.
    #[test]
    fn a_name_stands_for_every_layer_and_every_part_that_has_it() {
        use kerf_core::{Command, Layer, Units};
        let pine = kerf_core::Species {
            id: kerf_core::SpeciesId::new("pine"),
            name: "Pine".to_owned(),
            kind: kerf_core::SpeciesKind::Softwood,
            colour: kerf_core::Colour::new(200, 170, 120),
        };
        let mut document = Document::empty(Units::Millimetres, pine, "Frame").unwrap();
        document
            .apply(Command::All(vec![
                Command::AddLayer {
                    layer: Layer::new(LayerId::new(2), "Top"),
                    at: 1,
                },
                Command::AddLayer {
                    layer: Layer::new(LayerId::new(3), "Frame"),
                    at: 2,
                },
            ]))
            .unwrap();
        let leave = |hide: &[&str], ghost: &[&str]| Leave {
            hide: hide.iter().map(|name| (*name).to_owned()).collect(),
            ghost: ghost.iter().map(|name| (*name).to_owned()).collect(),
        };
        let (hidden, showing) = left_out(&document, &leave(&["Frame"], &[])).unwrap();
        assert_eq!(hidden, [LayerId::new(1), LayerId::new(3)]);
        assert!(showing.ghosted.is_empty());
        assert_eq!(
            left_out(&document, &leave(&["Top", "Frmae"], &[])).unwrap_err(),
            Missing::Layer("Frmae".to_owned())
        );
        // The document has no parts, so any part's name is missing.
        assert_eq!(
            left_out(&document, &leave(&["Top"], &["Leg"])).unwrap_err(),
            Missing::Part("Leg".to_owned())
        );
    }

    #[test]
    fn the_line_says_how_many_parts_wear_the_trouble_mark() {
        assert_eq!(troubled(0), "");
        assert_eq!(
            troubled(1),
            ", 1 of them marked because a joint in it does not fit or its shape cannot be worked \
             out"
        );
        assert_eq!(
            troubled(2),
            ", 2 of them marked because a joint in each does not fit or its shape cannot be \
             worked out"
        );
    }

    #[test]
    fn the_line_says_how_much_of_the_project_is_in_the_picture() {
        let bench = Path::new("bench.kerf");
        assert_eq!(drawn(bench, 13, 13), "13 parts of bench.kerf");
        assert_eq!(drawn(bench, 1, 1), "1 part of bench.kerf");
        assert_eq!(
            drawn(bench, 12, 13),
            "12 of the 13 parts of bench.kerf, the rest being in hidden layers"
        );
        assert_eq!(
            drawn(bench, 0, 13),
            "the ground alone, because every part of bench.kerf is in a hidden layer"
        );
        assert_eq!(
            drawn(bench, 0, 0),
            "the ground alone, because bench.kerf has no parts"
        );
    }
}
