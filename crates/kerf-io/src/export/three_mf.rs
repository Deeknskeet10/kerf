// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! 3MF (`docs/adr/0016-files-for-other-programs.md`, "STL and 3MF").
//!
//! A zip archive of the three parts the 3MF core specification asks for
//! and nothing more: `[Content_Types].xml`, `_rels/.rels` and
//! `3D/3dmodel.model`. The model is in millimetres. Each body is one
//! `<object type="model">` with the part's name, and one `<item>` of the
//! build. Its corners are already where the part stands, so no item has a
//! transform.
//!
//! # Numbers
//!
//! The core specification (version 1.4.0, the schema's `ST_Number`) takes
//! a coordinate as `xs:double` with the pattern
//! `((\-|\+)?(([0-9]+(\.[0-9]+)?)|(\.[0-9]+))((e|E)(\-|\+)?[0-9]+)?)`,
//! written in the en-US locale. An exponent is allowed, then; a point with
//! no digit after it (`1.`), a comma, `NaN` and `INF` are not. Rust's
//! `Display` for `f64` writes the shortest digits that read back as the
//! same number, never with an exponent and never with a bare point, so
//! that is what is written. Corners that are not finite are refused before
//! anything is written.
//!
//! # The same bytes
//!
//! Every member has the zip format's earliest time, 1980-01-01 00:00:00,
//! Unix as its system, the permissions `rw-r--r--` and deflate at level 6,
//! and the members are always in the order above.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipWriter};

use super::{Body, ExportError, checked};

/// What each member's name ends in, and the type of its content.
pub(super) const CONTENT_TYPES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n \
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n \
<Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>\n\
</Types>\n";

/// The package's one relationship: the model is where its 3D content
/// starts.
pub(super) const RELATIONSHIPS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n \
<Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" \
Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
</Relationships>\n";

/// The model as a 3MF file: one object for each body, with its name, in
/// the order given.
///
/// # Errors
///
/// [`ExportError`] for a body with no triangles, a corner that is not a
/// finite number, a triangle that names a corner the mesh lacks, a name
/// with a control character in it, or an archive the zip library will not
/// write.
pub fn three_mf(bodies: &[Body<'_>]) -> Result<Vec<u8>, ExportError> {
    let model = model(bodies)?;
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(6))
        .last_modified_time(DateTime::default())
        .system(System::Unix)
        .unix_permissions(0o644)
        .large_file(model.len() > u32::MAX as usize / 2);
    let zipped = |error: zip::result::ZipError| ExportError::Zip(error.to_string());
    let written = |error: std::io::Error| ExportError::Zip(error.to_string());

    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", RELATIONSHIPS),
        ("3D/3dmodel.model", model.as_str()),
    ] {
        archive.start_file(name, options).map_err(zipped)?;
        archive.write_all(text.as_bytes()).map_err(written)?;
    }
    Ok(archive.finish().map_err(zipped)?.into_inner())
}

/// The text of `3D/3dmodel.model`.
pub(super) fn model(bodies: &[Body<'_>]) -> Result<String, ExportError> {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" \
         xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n \
         <resources>\n",
    );
    for (index, body) in bodies.iter().enumerate() {
        let mesh = checked(body)?;
        let name = escaped(body.name).ok_or_else(|| ExportError::ControlCharacter {
            name: body.name.to_owned(),
        })?;
        // Writing to a String cannot fail.
        let _ = writeln!(
            text,
            "  <object id=\"{}\" type=\"model\" name=\"{name}\">\n   <mesh>\n    <vertices>",
            index + 1
        );
        for [x, y, z] in &mesh.positions {
            let _ = writeln!(text, "     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>");
        }
        text.push_str("    </vertices>\n    <triangles>\n");
        for [one, two, three] in &mesh.triangles {
            let _ = writeln!(
                text,
                "     <triangle v1=\"{one}\" v2=\"{two}\" v3=\"{three}\"/>"
            );
        }
        text.push_str("    </triangles>\n   </mesh>\n  </object>\n");
    }
    text.push_str(" </resources>\n <build>\n");
    for index in 1..=bodies.len() {
        let _ = writeln!(text, "  <item objectid=\"{index}\"/>");
    }
    text.push_str(" </build>\n</model>\n");
    Ok(text)
}

/// `name` made safe inside an XML attribute in quotation marks, or `None`
/// if it holds a control character, or U+FFFE or U+FFFF, none of which
/// XML 1.0 can hold at all.
fn escaped(name: &str) -> Option<String> {
    let mut safe = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&apos;"),
            // Tab, line feed and carriage return are allowed in XML, but a
            // reader turns them into spaces inside an attribute; a name
            // never holds them.
            control if control.is_control() => return None,
            // Two characters XML 1.0 leaves out of its range: everything
            // from U+E000 to U+10FFFF is allowed but these.
            '\u{fffe}' | '\u{ffff}' => return None,
            other => safe.push(other),
        }
    }
    Some(safe)
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use kerf_geom::Mesh;

    use super::*;

    /// A tetrahedron with corners at the origin and 1 along each axis, and
    /// a corner at a third of a millimetre, so that a number with many
    /// digits is written.
    fn tetrahedron() -> Mesh {
        Mesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0 / 3.0, 0.0],
                [0.0, 0.0, -2.5],
            ],
            triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        }
    }

    /// The archive's members, by name, in the order they are in.
    fn members(bytes: &[u8]) -> Vec<(String, String)> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        (0..archive.len())
            .map(|index| {
                let mut member = archive.by_index(index).unwrap();
                let mut text = String::new();
                member.read_to_string(&mut text).unwrap();
                (member.name().unwrap().into_owned(), text)
            })
            .collect()
    }

    #[test]
    fn the_archive_holds_the_three_members_and_their_xml() {
        let mesh = tetrahedron();
        let bytes = three_mf(&[Body {
            name: "Leg",
            mesh: &mesh,
        }])
        .unwrap();
        let found = members(&bytes);
        let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"]
        );
        assert_eq!(
            found[0].1,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#
        );
        assert_eq!(
            found[1].1,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#
        );
        // 1/3 as the nearest double is 0.333...3 with sixteen threes: the
        // shortest digits that read back as it.
        assert_eq!(
            found[2].1,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>
  <object id="1" type="model" name="Leg">
   <mesh>
    <vertices>
     <vertex x="0" y="0" z="0"/>
     <vertex x="1" y="0" z="0"/>
     <vertex x="0" y="0.3333333333333333" z="0"/>
     <vertex x="0" y="0" z="-2.5"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1"/>
     <triangle v1="0" v2="1" v3="3"/>
     <triangle v1="0" v2="3" v3="2"/>
     <triangle v1="1" v2="2" v3="3"/>
    </triangles>
   </mesh>
  </object>
 </resources>
 <build>
  <item objectid="1"/>
 </build>
</model>
"#
        );
    }

    /// Every number reads back as the same double, and none has an
    /// exponent, also for numbers Rust's `{:?}` would write with one.
    #[test]
    fn numbers_read_back_as_written_and_have_no_exponent() {
        for value in [
            1e-7,
            123_456_789.123_456_78,
            1e21,
            -0.1,
            Double::powi(2.0, -30),
        ] {
            let written = format!("{value}");
            assert!(!written.contains(['e', 'E']), "{written}");
            assert_eq!(written.parse::<Double>().unwrap(), value, "{written}");
        }
    }

    /// The type of a corner's number, for the test above.
    type Double = f64; // not a length: a test of how numbers are written

    #[test]
    fn the_same_bodies_give_the_same_bytes() {
        let mesh = tetrahedron();
        let body = [Body {
            name: "Leg",
            mesh: &mesh,
        }];
        assert_eq!(three_mf(&body).unwrap(), three_mf(&body).unwrap());
    }

    #[test]
    fn two_parts_with_one_name_are_two_objects() {
        let mesh = tetrahedron();
        let bodies = [
            Body {
                name: "Leg",
                mesh: &mesh,
            },
            Body {
                name: "Leg",
                mesh: &mesh,
            },
        ];
        let text = model(&bodies).unwrap();
        assert_eq!(text.matches("<object ").count(), 2);
        assert!(text.contains("<object id=\"1\" type=\"model\" name=\"Leg\">"));
        assert!(text.contains("<object id=\"2\" type=\"model\" name=\"Leg\">"));
        assert!(text.contains("  <item objectid=\"1\"/>\n  <item objectid=\"2\"/>\n"));
    }

    #[test]
    fn a_name_is_escaped() {
        let mesh = tetrahedron();
        let text = model(&[Body {
            name: "Tom & Jerry's <\"best\"> leg",
            mesh: &mesh,
        }])
        .unwrap();
        assert!(
            text.contains("name=\"Tom &amp; Jerry&apos;s &lt;&quot;best&quot;&gt; leg\""),
            "{text}"
        );
    }

    #[test]
    fn a_name_with_a_control_character_is_refused() {
        let mesh = tetrahedron();
        assert_eq!(
            three_mf(&[Body {
                name: "Leg\u{7}",
                mesh: &mesh,
            }]),
            Err(ExportError::ControlCharacter {
                name: "Leg\u{7}".to_owned()
            })
        );
    }

    /// XML 1.0 holds every character from U+E000 to U+FFFD, and none of
    /// U+FFFE and U+FFFF; U+FFFD and U+10000 are on either side of them and
    /// are written as they are.
    #[test]
    fn a_name_with_a_character_xml_does_not_allow_is_refused() {
        let mesh = tetrahedron();
        for name in ["Leg\u{fffe}", "Leg\u{ffff}"] {
            let refused = three_mf(&[Body { name, mesh: &mesh }]);
            assert_eq!(
                refused,
                Err(ExportError::ControlCharacter {
                    name: name.to_owned()
                }),
                "{name:?}"
            );
            assert_eq!(
                refused.unwrap_err().to_string(),
                format!(
                    "the part \"{}\" cannot be written: its name holds a character XML cannot \
                     hold",
                    name.escape_debug()
                )
            );
        }
        assert_eq!(
            escaped("a\u{fffd}\u{10000}"),
            Some("a\u{fffd}\u{10000}".to_owned())
        );
    }
}
