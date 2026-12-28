// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The fonts the PDF is set in: the app window's own, from
//! `epaint_default_fonts` at the version of egui the workspace pins.
//!
//! egui 0.38.1 draws proportional text in Ubuntu Light, and a character
//! that font lacks in the first of its fallback fonts that has it:
//! `egui-icons`, then, where egui is built with its emoji fonts, Noto
//! Emoji and `emoji-icon-font`, each drawn a little smaller
//! (`epaint/src/text/font_definitions.rs`, `FontDefinitions::default`).
//! The PDF does the same, character by character, as egui does: no
//! shaping, no ligatures. A character none of them has is drawn as Ubuntu
//! Light's own mark for a missing glyph, and still takes its place in the
//! line, so nothing a name holds stops the export or drops a line.

use std::ops::Range;

use krilla::text::{Font, GlyphId, KrillaGlyph};
use skrifa::MetadataProvider as _;
use skrifa::instance::{LocationRef, Size};

use super::Pt;
use crate::export::ExportError;

/// One font, with what is needed to set text in it.
struct Face {
    /// The font as the PDF embeds it.
    pdf: Font,
    /// Which glyph the font has for each character.
    charmap: skrifa::charmap::Charmap<'static>,
    /// How wide each glyph is.
    metrics: skrifa::metrics::GlyphMetrics<'static>,
    /// How much smaller egui draws it than the size asked for.
    scale: Pt,
    /// Its units per em.
    units: Pt,
}

/// A run of characters set in one font.
#[derive(Debug, Clone)]
pub(super) struct Run {
    /// Which of [`Fonts`]' faces.
    pub(super) face: usize,
    /// The glyphs, each with its advance in ems of the size the run is
    /// drawn at, and the bytes of the text it stands for.
    pub(super) glyphs: Vec<KrillaGlyph>,
    /// The text the glyphs stand for: the run's own slice of the text.
    pub(super) text: Range<usize>,
}

/// The window's fonts, in the order egui falls back through them.
pub(super) struct Fonts {
    faces: Vec<Face>,
}

impl Fonts {
    /// The window's fonts, read from the bytes built into the program.
    ///
    /// # Errors
    ///
    /// [`ExportError::Pdf`] if a font cannot be read, which is a fault in
    /// the build and not in anything a user gave.
    pub(super) fn new() -> Result<Self, ExportError> {
        let faces = [
            (epaint_default_fonts::UBUNTU_LIGHT, 1.0),
            (epaint_default_fonts::EGUI_ICONS, 0.90),
            (epaint_default_fonts::NOTO_EMOJI_REGULAR, 0.81),
            (epaint_default_fonts::EMOJI_ICON, 0.90),
        ]
        .into_iter()
        .map(|(bytes, scale)| face(bytes, scale))
        .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { faces })
    }

    /// The font of a run, as the PDF embeds it, and the size to draw it
    /// at for text of `size`.
    pub(super) fn pdf(&self, run: &Run, size: Pt) -> (Font, Pt) {
        let face = &self.faces[run.face];
        (face.pdf.clone(), size * face.scale)
    }

    /// The glyph and font for one character: the first font that has it,
    /// or the first font's missing-glyph mark.
    fn glyph(&self, character: char) -> (usize, GlyphId, Pt) {
        for (index, face) in self.faces.iter().enumerate() {
            if let Some(glyph) = face.charmap.map(character)
                && glyph.to_u32() != 0
            {
                return (index, GlyphId::new(glyph.to_u32()), advance(face, glyph));
            }
        }
        let first = &self.faces[0];
        let missing = skrifa::GlyphId::NOTDEF;
        (0, GlyphId::new(0), advance(first, missing))
    }

    /// `text` as runs of glyphs, each run in one font.
    pub(super) fn runs(&self, text: &str) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for (at, character) in text.char_indices() {
            let (face, glyph, ems) = self.glyph(character);
            let range = at..at + character.len_utf8();
            // krilla takes the advance in ems of the size the glyph is
            // drawn at, which for a face drawn smaller is its own ems.
            let made = KrillaGlyph::new(glyph, ems, 0.0, 0.0, 0.0, 0..range.len(), None);
            match runs.last_mut() {
                Some(run) if run.face == face => {
                    let start = range.start - run.text.start;
                    run.glyphs.push(KrillaGlyph {
                        text_range: start..start + range.len(),
                        ..made
                    });
                    run.text.end = range.end;
                }
                _ => runs.push(Run {
                    face,
                    glyphs: vec![made],
                    text: range,
                }),
            }
        }
        runs
    }

    /// How wide `text` is set at `size`, in points.
    pub(super) fn width(&self, text: &str, size: Pt) -> Pt {
        self.runs(text)
            .iter()
            .map(|run| self.run_width(run, size))
            .sum()
    }

    /// How wide one run is set at `size`, in points.
    pub(super) fn run_width(&self, run: &Run, size: Pt) -> Pt {
        let drawn = size * self.faces[run.face].scale;
        run.glyphs.iter().map(|glyph| glyph.x_advance * drawn).sum()
    }
}

/// A font read from `bytes`, drawn at `scale` of the size asked for.
fn face(bytes: &'static [u8], scale: Pt) -> Result<Face, ExportError> {
    let unreadable = || ExportError::Pdf("a font built into Kerf cannot be read".to_owned());
    let font = skrifa::FontRef::new(bytes).map_err(|_| unreadable())?;
    let pdf = Font::new(bytes.into(), 0).ok_or_else(unreadable)?;
    let units = Pt::from(
        font.metrics(Size::unscaled(), LocationRef::default())
            .units_per_em,
    );
    if units <= 0.0 {
        return Err(unreadable());
    }
    Ok(Face {
        pdf,
        charmap: font.charmap(),
        metrics: font.glyph_metrics(Size::unscaled(), LocationRef::default()),
        scale,
        units,
    })
}

/// How far `glyph` moves the pen, in ems.
fn advance(face: &Face, glyph: skrifa::GlyphId) -> Pt {
    face.metrics.advance_width(glyph).unwrap_or(0.0) / face.units
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_in_the_windows_own_font() {
        let fonts = Fonts::new().unwrap();
        let runs = fonts.runs("Leg");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].face, 0);
        assert_eq!(runs[0].glyphs.len(), 3);
        assert!(
            runs[0]
                .glyphs
                .iter()
                .all(|glyph| glyph.glyph_id.to_u32() != 0)
        );
        assert!(fonts.width("Leg", 10.0) > 0.0);
    }

    /// Greek is in Ubuntu Light; an emoji is not, and falls to an emoji
    /// font; a character none has is the missing-glyph mark, and takes
    /// room.
    #[test]
    fn a_character_the_font_lacks_falls_back() {
        let fonts = Fonts::new().unwrap();
        let greek = fonts.runs("Πόδι");
        assert_eq!(greek.len(), 1);
        assert_eq!(greek[0].face, 0);
        assert!(
            greek[0]
                .glyphs
                .iter()
                .all(|glyph| glyph.glyph_id.to_u32() != 0)
        );

        let tree = fonts.runs("Leg 🌲");
        assert_eq!(tree.len(), 2);
        assert!(tree[1].face >= 2, "{}", tree[1].face);
        assert_eq!(&"Leg 🌲"[tree[1].text.clone()], "🌲");

        // A private-use character no font of the window's has.
        let missing = fonts.runs("\u{10fffd}");
        assert_eq!(missing[0].face, 0);
        assert_eq!(missing[0].glyphs[0].glyph_id.to_u32(), 0);
        assert!(fonts.width("\u{10fffd}", 10.0) > 0.0);
    }
}
