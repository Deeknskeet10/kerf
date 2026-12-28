// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Binary STL (`docs/adr/0016-files-for-other-programs.md`, "STL and
//! 3MF").
//!
//! The form every reader knows: an 80-byte header, the number of triangles
//! as a little-endian `u32`, then 50 bytes for each triangle: its normal
//! and its three corners, each three little-endian 32-bit floats, and two
//! bytes of attributes that are left at zero. STL has no names and no
//! units, so the whole model is one body of separate shells, in
//! millimetres, and the header says so.

use super::{Body, ExportError, checked};

/// A number as STL holds it.
type Single = f32; // not a length: a coordinate kerf-geom has made in millimetres, written as given

/// A number as kerf-geom hands it over.
type Double = f64; // not a length: a coordinate kerf-geom has made in millimetres, written as given

/// The header: says what wrote the file and its unit. It must not start
/// with `solid`, which a reader takes for the text form of STL.
const HEADER: &[u8] = b"Kerf binary STL, units: millimetres, at zero fit clearance";

/// The bytes of one triangle: 12 numbers of 4 bytes, and 2 of attributes.
const TRIANGLE_BYTES: usize = 50;

/// The model as one binary STL file: every body's triangles, in the order
/// the bodies are given and each body's own order.
///
/// # Errors
///
/// [`ExportError`] for a body with no triangles, a corner that is not a
/// finite number or does not fit in a 32-bit float, a triangle that names
/// a corner the mesh lacks, or more triangles than a `u32` counts.
/// An empty buffer with room set aside for a file of `count` triangles,
/// or [`ExportError::TooLarge`] where that many bytes cannot be counted or
/// set aside, rather than ending the program.
fn room_for(count: usize) -> Result<Vec<u8>, ExportError> {
    let too_large = || ExportError::TooLarge { count };
    let size = count
        .checked_mul(TRIANGLE_BYTES)
        .and_then(|triangles| triangles.checked_add(84))
        .ok_or_else(too_large)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size).map_err(|_| too_large())?;
    Ok(bytes)
}

pub fn stl(bodies: &[Body<'_>]) -> Result<Vec<u8>, ExportError> {
    let meshes = bodies
        .iter()
        .map(|body| checked(body).map(|mesh| (body.name, mesh)))
        .collect::<Result<Vec<_>, _>>()?;
    let count: usize = meshes.iter().map(|(_, mesh)| mesh.triangles.len()).sum();
    let counted = u32::try_from(count).map_err(|_| ExportError::TooManyTriangles { count })?;

    let mut bytes = room_for(count)?;
    bytes.extend_from_slice(HEADER);
    bytes.resize(80, 0);
    bytes.extend_from_slice(&counted.to_le_bytes());
    for (name, mesh) in meshes {
        for triangle in &mesh.triangles {
            // `checked` has seen that every index names a corner.
            let corners = triangle.map(|index| mesh.positions[index as usize]);
            for value in normal(corners)
                .into_iter()
                .chain(corners.into_iter().flatten())
            {
                let single = value as Single;
                if !single.is_finite() {
                    return Err(ExportError::NotFinite {
                        name: name.to_owned(),
                    });
                }
                bytes.extend_from_slice(&single.to_le_bytes());
            }
            bytes.extend_from_slice(&[0, 0]);
        }
    }
    Ok(bytes)
}

/// The unit normal of a triangle by the right-hand rule, from its corners,
/// or zero for a triangle with no area.
fn normal([a, b, c]: [[Double; 3]; 3]) -> [Double; 3] {
    let along = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let across = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let cross = [
        along[1] * across[2] - along[2] * across[1],
        along[2] * across[0] - along[0] * across[2],
        along[0] * across[1] - along[1] * across[0],
    ];
    let size = cross
        .iter()
        .map(|value| value * value)
        .sum::<Double>()
        .sqrt();
    if size > 0.0 && size.is_finite() {
        cross.map(|value| value / size)
    } else {
        [0.0; 3]
    }
}

#[cfg(test)]
mod tests {
    use kerf_geom::Mesh;

    use super::*;

    /// A count of triangles whose bytes cannot even be counted is refused,
    /// not aborted on: 50 x usize::MAX is past usize::MAX.
    #[test]
    fn a_file_too_large_to_hold_is_refused() {
        assert_eq!(
            room_for(usize::MAX),
            Err(ExportError::TooLarge { count: usize::MAX })
        );
        assert!(room_for(2).unwrap().capacity() >= 84 + 2 * 50);
    }

    /// The 80 bytes of the header, worked out by hand: the text, then
    /// zeros.
    fn header() -> Vec<u8> {
        let mut header = b"Kerf binary STL, units: millimetres, at zero fit clearance".to_vec();
        header.resize(80, 0);
        header
    }

    /// The four little-endian bytes of the floats 0, 1 and -1, written out
    /// by hand from IEEE 754: 1.0 is 0x3F80_0000 and -1.0 is 0xBF80_0000.
    const ZERO: [u8; 4] = [0, 0, 0, 0];
    const ONE: [u8; 4] = [0, 0, 0x80, 0x3F];
    const MINUS_ONE: [u8; 4] = [0, 0, 0x80, 0xBF];

    fn triangle_mesh() -> Mesh {
        Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
        }
    }

    #[test]
    fn the_header_does_not_say_solid() {
        assert!(!HEADER.starts_with(b"solid"));
        assert!(HEADER.len() <= 80);
    }

    /// One triangle in the XY plane, counter-clockwise seen from +Z: its
    /// normal is +Z. 80 + 4 + 50 = 134 bytes.
    #[test]
    fn one_triangle() {
        let mesh = triangle_mesh();
        let bytes = stl(&[Body {
            name: "One",
            mesh: &mesh,
        }])
        .unwrap();
        let mut expected = header();
        expected.extend_from_slice(&[1, 0, 0, 0]);
        for number in [
            ZERO, ZERO, ONE, // the normal
            ZERO, ZERO, ZERO, // first corner
            ONE, ZERO, ZERO, // second
            ZERO, ONE, ZERO, // third
        ] {
            expected.extend_from_slice(&number);
        }
        expected.extend_from_slice(&[0, 0]);
        assert_eq!(bytes.len(), 134);
        assert_eq!(bytes, expected);
    }

    /// The unit cube from 0 to 1, as two triangles a face: 12 triangles,
    /// 80 + 4 + 12 x 50 = 684 bytes, the count 12, and each face's normal
    /// along its axis.
    #[test]
    fn a_unit_cube() {
        let positions = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        // Counter-clockwise seen from outside.
        let triangles = vec![
            [0, 2, 1], // bottom, -Z
            [0, 3, 2],
            [4, 5, 6], // top, +Z
            [4, 6, 7],
            [0, 1, 5], // front, -Y
            [0, 5, 4],
            [3, 6, 2], // back, +Y
            [3, 7, 6],
            [0, 4, 7], // left, -X
            [0, 7, 3],
            [1, 2, 6], // right, +X
            [1, 6, 5],
        ];
        let mesh = Mesh {
            positions,
            triangles,
        };
        let bytes = stl(&[Body {
            name: "Cube",
            mesh: &mesh,
        }])
        .unwrap();
        assert_eq!(bytes.len(), 684);
        assert_eq!(&bytes[..80], &header()[..]);
        assert_eq!(&bytes[80..84], &[12, 0, 0, 0]);
        let normal_of = |triangle: usize| {
            let at = 84 + triangle * 50;
            [
                &bytes[at..at + 4],
                &bytes[at + 4..at + 8],
                &bytes[at + 8..at + 12],
            ]
        };
        let expected = [
            [ZERO, ZERO, MINUS_ONE],
            [ZERO, ZERO, ONE],
            [ZERO, MINUS_ONE, ZERO],
            [ZERO, ONE, ZERO],
            [MINUS_ONE, ZERO, ZERO],
            [ONE, ZERO, ZERO],
        ];
        for (face, normal) in expected.iter().enumerate() {
            for triangle in [2 * face, 2 * face + 1] {
                assert_eq!(
                    normal_of(triangle),
                    [&normal[0][..], &normal[1][..], &normal[2][..]],
                    "{triangle}"
                );
            }
        }
        // Every triangle ends in two zero bytes of attributes.
        for triangle in 0..12 {
            let end = 84 + triangle * 50 + 50;
            assert_eq!(&bytes[end - 2..end], &[0, 0]);
        }
    }

    /// Two bodies: one file, the count 2, the first body's triangle and
    /// then the second's, which is the first moved 2 along X and turned
    /// over so that its normal is -Z.
    #[test]
    fn two_bodies() {
        let first = triangle_mesh();
        let second = Mesh {
            positions: vec![[2.0, 0.0, 0.0], [2.0, 1.0, 0.0], [3.0, 0.0, 0.0]],
            triangles: vec![[0, 1, 2]],
        };
        let bytes = stl(&[
            Body {
                name: "First",
                mesh: &first,
            },
            Body {
                name: "Second",
                mesh: &second,
            },
        ])
        .unwrap();
        assert_eq!(bytes.len(), 80 + 4 + 2 * 50);
        assert_eq!(&bytes[80..84], &[2, 0, 0, 0]);
        let one_alone = stl(&[Body {
            name: "First",
            mesh: &first,
        }])
        .unwrap();
        assert_eq!(&bytes[84..134], &one_alone[84..134]);
        // 2.0 is 0x4000_0000.
        let two = [0, 0, 0, 0x40];
        let mut second_triangle = Vec::new();
        for number in [ZERO, ZERO, MINUS_ONE, two, ZERO, ZERO, two, ONE, ZERO] {
            second_triangle.extend_from_slice(&number);
        }
        assert_eq!(&bytes[134..134 + 36], &second_triangle[..]);
    }

    /// A triangle with two corners in one place has no area and a zero
    /// normal, and is written all the same.
    #[test]
    fn a_triangle_with_no_area_has_a_zero_normal() {
        let mesh = Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            triangles: vec![[0, 1, 2]],
        };
        let bytes = stl(&[Body {
            name: "Flat",
            mesh: &mesh,
        }])
        .unwrap();
        assert_eq!(&bytes[84..96], &[0; 12]);
    }

    #[test]
    fn what_cannot_be_written_is_an_error() {
        let mut nan = triangle_mesh();
        nan.positions[1][2] = Double::NAN;
        assert_eq!(
            stl(&[Body {
                name: "Bad",
                mesh: &nan
            }]),
            Err(ExportError::NotFinite {
                name: "Bad".to_owned()
            })
        );
        let mut huge = triangle_mesh();
        huge.positions[1][0] = 1e300;
        assert_eq!(
            stl(&[Body {
                name: "Huge",
                mesh: &huge
            }]),
            Err(ExportError::NotFinite {
                name: "Huge".to_owned()
            })
        );
        let mut past = triangle_mesh();
        past.triangles[0][2] = 3;
        assert_eq!(
            stl(&[Body {
                name: "Past",
                mesh: &past
            }]),
            Err(ExportError::NoSuchCorner {
                name: "Past".to_owned(),
                index: 3,
                corners: 3
            })
        );
        let empty = Mesh::default();
        assert_eq!(
            stl(&[Body {
                name: "Gone",
                mesh: &empty
            }]),
            Err(ExportError::Empty {
                name: "Gone".to_owned()
            })
        );
        assert_eq!(
            ExportError::TooManyTriangles {
                count: 5_000_000_000
            }
            .to_string(),
            "the model has 5000000000 triangles, more than an STL file can count (4,294,967,295)"
        );
    }
}
