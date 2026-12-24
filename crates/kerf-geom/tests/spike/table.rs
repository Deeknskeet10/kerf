// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The whole spike: every run, its tallies, and the table.
//!
//! Nothing here decides anything. A row that is not clean is written down
//! with what is needed to run it again, and the plan's conditions for "Pass"
//! are listed with a yes or a no each.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use kerf_geom::Kernel;

use super::cuts::{
    BUILT, CUTS, Form, Kind, Sequence, Shape, corpus_hash, corpus_hash_of_the_first_run, in_nm,
};
use super::dice::Hash;
use super::grid::Contacts;
use super::judge::{
    Class, Judged, Measured, Points, Reference, against_reference, all_at_once, describe,
    disagreement, disagreement_by_reference, inside_out_words, measure, moved_results_fed_on,
    one_at_a_time, placed_piece_by_piece, placed_whole, placements, points_by_the_cutters,
    reference, shuffled_order, stock_mm3,
};
use super::surface::SNAP_MM;
use super::sweep::{self, Offset};
use super::{AREA_RULE, SEED, VOLUME_RULE};
use crate::common::watchdog::Watchdog;

/// Which parts of the spike to run.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// How many sequences of corpus 1. The plan's count is 1,000.
    pub corpus_1: u64,
    /// How many of corpus 2. The plan's count is 200.
    pub corpus_2: u64,
    /// How many of corpus 3. The amended plan's count is 200.
    pub corpus_3: u64,
    pub sweep: bool,
    /// The plan's "also recorded" list.
    pub also: bool,
}

impl Options {
    /// All of section 6A.
    pub const EVERYTHING: Self = Self {
        corpus_1: 1000,
        corpus_2: 200,
        corpus_3: 200,
        sweep: true,
        also: true,
    };

    /// Only the first sequences of corpus 1 against the reference.
    pub const fn first(sequences: u64) -> Self {
        Self {
            corpus_1: sequences,
            corpus_2: 0,
            corpus_3: 0,
            sweep: false,
            also: false,
        }
    }
}

/// Counts for one kernel in one form of one corpus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// A state is the solid after one cut of one sequence.
    pub states: u64,
    pub clean: u64,
    /// A moved result could not be handed back: not a boolean that failed.
    pub hand_back: u64,
    pub no_answer: u64,
    pub class: u64,
    pub unsound: u64,
    /// A solid with a negative volume.
    pub inside_out: u64,
    pub volume: u64,
    /// Neither pairing at a four-way segment.
    pub pairing: u64,
    /// Another number of shells than the reference's with the mesh's own
    /// pairings.
    pub shells: u64,
    /// A cell centre on the wrong side.
    pub position: u64,
    pub area: u64,
    pub sequences: u64,
    pub sequences_clean: u64,
    pub states_with_zero_area: u64,
    pub zero_area_triangles: u64,
    /// Of the answers on states whose reference has a four-way edge: meshes
    /// that pair every unit segment round the wood, every one round the
    /// air, some each way, and meshes that show neither pairing somewhere.
    pub four_way: [u64; 4],
    /// Unit segments by what the mesh shows there: round the wood, round
    /// the air, both, a sheet straight through, not joined.
    pub segments: [u64; 5],
    /// Cell centres tested, and how many were on the wrong side.
    pub cells: u64,
    pub cells_wrong: u64,
    /// The largest difference between a solid's area and the reference's,
    /// as a share of the reference's.
    pub worst_area: f64,
}

impl Tally {
    fn count(&mut self, judged: &Judged, measured: &Measured, reference: &Reference) {
        let faults = &judged.faults;
        self.states += 1;
        self.clean += u64::from(faults.clean());
        self.hand_back += u64::from(faults.hand_back);
        self.no_answer += u64::from(faults.no_answer);
        self.class += u64::from(faults.class);
        self.unsound += u64::from(faults.unsound);
        self.inside_out += u64::from(faults.inside_out);
        self.volume += u64::from(faults.volume);
        self.pairing += u64::from(faults.pairing);
        self.shells += u64::from(faults.shells);
        self.position += u64::from(faults.position);
        self.area += u64::from(faults.area);
        if !reference.four_way.is_empty() && measured.class.answered() {
            let [_, _, both, through, apart] = judged.shown;
            let which = if judged.all_around_wood() {
                0
            } else if judged.all_around_air() {
                1
            } else if through + apart == 0 {
                debug_assert!(both > 0 || judged.shown[0] * judged.shown[1] > 0);
                2
            } else {
                3
            };
            self.four_way[which] += 1;
            for (total, shown) in self.segments.iter_mut().zip(judged.shown) {
                *total += shown as u64;
            }
        }
        self.cells += judged.cells as u64;
        self.cells_wrong += judged.cells_wrong as u64;
        if measured.class == Class::Solid && reference.area_mm2 > 0.0 {
            let off = (measured.area_mm2 - reference.area_mm2).abs() / reference.area_mm2;
            // Not a number is larger than any number here.
            self.worst_area = if off.is_nan() {
                f64::INFINITY
            } else {
                self.worst_area.max(off)
            };
        }
        self.states_with_zero_area += u64::from(measured.zero_area > 0);
        self.zero_area_triangles += measured.zero_area as u64;
    }
}

/// States and how many of them were clean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    pub states: u64,
    pub clean: u64,
}

impl Share {
    fn count(&mut self, clean: bool) {
        self.states += 1;
        self.clean += u64::from(clean);
    }

    pub const fn all(&self) -> bool {
        self.states == self.clean
    }
}

/// What the cuts of a corpus are, counted from the cuts alone.
#[derive(Default)]
pub struct Drawn {
    pub kinds: BTreeMap<(Kind, &'static str), u64>,
    /// Cuts whose two forms differ: a face of the cutter lies in the plane
    /// of a face of the stock, low in low or high in high.
    pub forms_differ: u64,
    /// Of those, box cutters that share no volume with the stock.
    pub forms_differ_outside: u64,
    /// Box cutters that share no volume with the stock and, in the past
    /// form, still lie exactly against it: in a face, along an edge, at a
    /// corner.
    pub past_against_the_stock: [u64; 3],
}

impl Drawn {
    fn count(&mut self, sequence: &Sequence) {
        let stock = in_nm(&sequence.stock);
        for cut in &sequence.cuts {
            *self.kinds.entry((cut.kind, cut.variant)).or_default() += 1;
            let differ = cut.is_flush_with_the_stock();
            self.forms_differ += u64::from(differ);
            let (Shape::Box(flush), Shape::Box(past)) = (&cut.flush, &cut.past) else {
                continue;
            };
            if flush.meets(&stock) == Some(3) {
                continue;
            }
            self.forms_differ_outside += u64::from(differ);
            if let Some(shared @ 0..=2) = past.meets(&stock) {
                self.past_against_the_stock[2 - usize::from(shared)] += 1;
            }
        }
    }
}

/// One corpus that has an exact reference: corpus 1 or corpus 3.
#[derive(Default)]
pub struct Exact {
    pub corpus: u64,
    pub sequences: u64,
    pub hash: u64,
    /// The hash with the coverage of the first run, for a corpus that the
    /// first run had.
    pub hash_of_the_first_run: Option<u64>,
    pub drawn: Drawn,
    /// Cuts of the kind "sharing only an edge or a corner", by what the
    /// cutter shares with the part as it stood before the cut: volume, some
    /// area of a face, an edge or a corner only, nothing.
    pub edge_or_corner: [u64; 4],

    // From the reference alone.
    pub states: u64,
    pub empty_states: u64,
    /// States in which the newest cut removes no wood.
    pub unchanged_states: u64,
    /// States whose solid has a four-way edge, the unit segments of such
    /// edges in all, and the states in which the two pairings give
    /// different numbers of shells.
    pub four_way_states: u64,
    pub four_way_segments: u64,
    pub turning_states: u64,
    /// For each of [`Contacts::CLASSES`]: the states that hold it, and the
    /// sequences with at least one such state.
    pub census: [[u64; 2]; 8],
    /// Sequences by what they were built round (corpus 3).
    pub built: BTreeMap<&'static str, u64>,

    /// By form, then kernel.
    pub against_reference: [Vec<Tally>; 2],
    pub faulty_rows: Vec<String>,
    /// The kind of the first cut that is not clean, by form and kernel.
    pub first_fault: BTreeMap<(usize, usize, &'static str), u64>,
    /// By form.
    pub kernels_agree: [Share; 2],
    pub disagreements: Vec<String>,
}

impl Exact {
    /// What the cuts and the reference alone say of one sequence: what was
    /// drawn, and the census of its eight states. No kernel is involved.
    fn count_sequence(&mut self, sequence: &Sequence, references: &[Reference]) {
        self.drawn.count(sequence);
        if self.corpus == 3 {
            *self
                .built
                .entry(BUILT[(sequence.index % 20) as usize])
                .or_default() += 1;
        }
        let stock = stock_mm3(sequence);
        let mut seen = [false; 8];
        for (number, one) in references.iter().enumerate() {
            self.states += 1;
            self.empty_states += u64::from(one.class() == Class::Empty);
            let before = if number == 0 {
                stock
            } else {
                references[number - 1].volume_mm3
            };
            self.unchanged_states += u64::from(one.volume_mm3.to_bits() == before.to_bits());
            self.four_way_states += u64::from(!one.four_way.is_empty());
            self.four_way_segments += one.four_way.len() as u64;
            self.turning_states += u64::from(one.turns_on_an_edge());
            let contacts = one.filled.contacts();
            for (class, holds) in contacts.classes.iter().enumerate() {
                self.census[class][0] += u64::from(*holds);
                seen[class] |= *holds;
            }
        }
        for (class, seen) in seen.iter().enumerate() {
            self.census[class][1] += u64::from(*seen);
        }
        for (number, cut) in sequence.cuts.iter().enumerate() {
            let (Kind::EdgeOrCorner, Some(cutter)) = (cut.kind, cut.grid) else {
                continue;
            };
            // The most that the cutter shares with any wood of the part as
            // it stood before this cut.
            let shared = if number == 0 {
                cutter.meets(&sequence.stock)
            } else {
                references[number - 1]
                    .filled
                    .sized_cells()
                    .filter(|(_, wood)| *wood)
                    .filter_map(|(cell, _)| cutter.meets(&cell))
                    .max()
            };
            self.edge_or_corner[match shared {
                Some(3) => 0,
                Some(2) => 1,
                Some(_) => 2,
                None => 3,
            }] += 1;
        }
    }

    /// The census of the first `sequences` sequences of a corpus of box
    /// cuts, from the cuts and the exact reference alone. No kernel is run.
    pub fn census(corpus: u64, sequences: u64) -> Self {
        let mut exact = Self {
            corpus,
            sequences,
            hash: corpus_hash(corpus, sequences),
            ..Self::default()
        };
        for index in 0..sequences {
            let sequence = Sequence::draw(corpus, index);
            exact.count_sequence(&sequence, &reference(&sequence));
        }
        exact
    }

    /// The census in words.
    pub fn census_table(&self) -> String {
        let mut out = String::new();
        self.write_census(&mut out)
            .expect("writing to a string does not fail");
        out
    }

    fn write_census(&self, out: &mut String) -> std::fmt::Result {
        writeln!(
            out,
            "\n   census of the {} states, from the reference alone:",
            self.states
        )?;
        writeln!(
            out,
            "      nothing left {}; the newest cut removes no wood {}; a four-way edge {} ({} unit \
             segments in all); the two pairings give different numbers of shells {}",
            self.empty_states,
            self.unchanged_states,
            self.four_way_states,
            self.four_way_segments,
            self.turning_states
        )?;
        writeln!(
            out,
            "      what the state holds                                        states  sequences"
        )?;
        for (class, [in_states, in_sequences]) in Contacts::CLASSES.iter().zip(self.census) {
            writeln!(out, "      {class:<58} {in_states:>7} {in_sequences:>10}")?;
        }
        if !self.built.is_empty() {
            writeln!(
                out,
                "   what each sequence is built round (sequence i takes entry i mod 20 of a fixed list):"
            )?;
            for (what, count) in &self.built {
                writeln!(out, "      {what:<40} {count:>4} sequences")?;
            }
        }
        Ok(())
    }
}

/// Points tested against the cutters as drawn, summed over states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointsTotal {
    pub tried: u64,
    pub wrong: u64,
    pub skipped: u64,
    pub states_with_a_wrong_point: u64,
}

/// Everything the spike found.
#[derive(Default)]
pub struct Spike {
    pub kernels: Vec<&'static str>,
    pub release: bool,

    pub corpus_1: Exact,
    pub corpus_3: Exact,

    // Corpus 2.
    pub sequences_2: u64,
    pub hash_2: u64,
    pub hash_2_of_the_first_run: u64,
    pub drawn_2: Drawn,
    /// By form, then kernel: an answer and a sound mesh.
    pub sound_2: [Vec<Share>; 2],
    /// By form, then kernel: points against the cutters as drawn.
    pub points_2: [Vec<PointsTotal>; 2],
    pub kernels_agree_2: [Share; 2],
    /// By kernel: the two forms give the same solid.
    pub forms_agree_2: Vec<Share>,
    pub rows_2: Vec<String>,

    // The sweep.
    pub sweep: Vec<sweep::Row>,
    /// Where the first kernel stops answering as if faces were flush.
    pub flush_ends: Vec<sweep::FlushEnds>,

    // Also recorded. By corpus, what was varied, form and kernel.
    pub also: BTreeMap<(u64, &'static str, usize, usize), Share>,
    pub also_rows: Vec<String>,
    /// By kernel: evaluations made twice, and how many gave the same bits.
    pub twice: Vec<Share>,
    pub twice_rows: Vec<String>,
    /// Trees in which a moved result feeds another operation, and trees in
    /// all, by part of the spike. A tree counts once, not once a kernel.
    pub fed_on: BTreeMap<&'static str, [u64; 2]>,
    /// Evaluations in which an adapter could not hand a moved result back,
    /// by part of the spike and kernel, and each of them.
    pub hand_backs: BTreeMap<(&'static str, usize), u64>,
    pub hand_back_rows: Vec<String>,
    /// Solid results with a negative volume, by part of the spike and
    /// kernel: first those further below zero than rounding can have moved
    /// the sum, then the rest. And each of them.
    pub inside_out: BTreeMap<(&'static str, usize), [u64; 2]>,
    pub inside_out_rows: Vec<String>,
    /// Seconds for one evaluation, by kernel, tree shape and number of cuts.
    /// Where a tree was evaluated twice, the smaller of the two times.
    pub seconds: BTreeMap<(usize, &'static str, usize), Vec<f64>>,
    /// True if the trees of the main runs were evaluated twice.
    pub timed_twice: bool,
    /// A hash of every mesh of the main runs of corpus 1 and corpus 2, by
    /// kernel: the number the first run printed. And one of corpus 3.
    pub digest: Vec<u64>,
    pub digest_3: Vec<u64>,
}

fn form_index(form: Form) -> usize {
    match form {
        Form::Flush => 0,
        Form::Past => 1,
    }
}

/// Where a row is, in the words needed to run it again.
fn place(sequence: &Sequence, form: Form, cut: usize) -> String {
    format!(
        "corpus {} seed {SEED:#018x} sequence {} form {} cut {} ({})",
        sequence.corpus,
        sequence.index,
        form.name(),
        cut,
        sequence.cuts[cut - 1].kind.name()
    )
}

impl Spike {
    /// Runs what `options` asks for on `kernels`, the first of which is the
    /// one the rule is applied to.
    pub fn run(watchdog: &mut Watchdog, kernels: &[Box<dyn Kernel>], options: Options) -> Self {
        let count = kernels.len();
        let exact = |corpus: u64, sequences: u64| Exact {
            corpus,
            sequences,
            hash: corpus_hash(corpus, sequences),
            hash_of_the_first_run: (corpus == 1)
                .then(|| corpus_hash_of_the_first_run(corpus, sequences)),
            against_reference: [vec![Tally::default(); count], vec![Tally::default(); count]],
            ..Exact::default()
        };
        let mut spike = Self {
            kernels: kernels.iter().map(|kernel| kernel.name()).collect(),
            release: !cfg!(debug_assertions),
            corpus_1: exact(1, options.corpus_1),
            corpus_3: exact(3, options.corpus_3),
            sequences_2: options.corpus_2,
            hash_2: corpus_hash(2, options.corpus_2),
            hash_2_of_the_first_run: corpus_hash_of_the_first_run(2, options.corpus_2),
            sound_2: [vec![Share::default(); count], vec![Share::default(); count]],
            points_2: [
                vec![PointsTotal::default(); count],
                vec![PointsTotal::default(); count],
            ],
            forms_agree_2: vec![Share::default(); count],
            twice: vec![Share::default(); count],
            timed_twice: options.also,
            ..Self::default()
        };
        let mut digests: Vec<Hash> = (0..count).map(|_| Hash::new()).collect();
        let mut corpus_1 = std::mem::take(&mut spike.corpus_1);
        for index in 0..options.corpus_1 {
            spike.sequence_exact(
                &mut corpus_1,
                watchdog,
                kernels,
                index,
                options.also,
                &mut digests,
            );
        }
        spike.corpus_1 = corpus_1;
        for index in 0..options.corpus_2 {
            spike.sequence_2(watchdog, kernels, index, options.also, &mut digests);
        }
        spike.digest = digests.iter().map(Hash::finish).collect();

        let mut digests: Vec<Hash> = (0..count).map(|_| Hash::new()).collect();
        let mut corpus_3 = std::mem::take(&mut spike.corpus_3);
        for index in 0..options.corpus_3 {
            spike.sequence_exact(
                &mut corpus_3,
                watchdog,
                kernels,
                index,
                options.also,
                &mut digests,
            );
        }
        spike.corpus_3 = corpus_3;
        spike.digest_3 = digests.iter().map(Hash::finish).collect();

        if options.sweep {
            spike.sweep = sweep::run(watchdog, kernels);
            for row in std::mem::take(&mut spike.sweep) {
                let entry = spike.fed_on.entry("the sweep").or_default();
                entry[0] += u64::from(row.fed_on > 0);
                entry[1] += 1;
                for (kernel, one) in row.measured.iter().enumerate() {
                    spike.note("the sweep", kernel, &row.what, one);
                }
                spike.sweep.push(row);
            }
            if let Some(first) = kernels.first() {
                spike.flush_ends = sweep::where_flush_ends(watchdog, first.as_ref());
            }
        }
        spike
    }

    /// Notes a tree: whether a moved result in it feeds another operation.
    fn note_tree(&mut self, part: &'static str, tree: &kerf_geom::SolidMm) {
        let entry = self.fed_on.entry(part).or_default();
        entry[0] += u64::from(moved_results_fed_on(tree) > 0);
        entry[1] += 1;
    }

    /// Notes one result. A hand-back that failed and a solid with a negative
    /// volume are each counted and listed on their own, wherever in the
    /// spike they turn up.
    fn note(&mut self, part: &'static str, kernel: usize, what: &str, measured: &Measured) {
        if measured.class == Class::HandBack {
            *self.hand_backs.entry((part, kernel)).or_default() += 1;
            self.hand_back_rows.push(format!(
                "{what}: {}: {}",
                self.kernels[kernel],
                measured.brief()
            ));
        }
        if measured.inside_out() {
            let entry = self.inside_out.entry((part, kernel)).or_default();
            entry[usize::from(!measured.beyond_rounding())] += 1;
            self.inside_out_rows.push(format!(
                "{what}: {}: {}",
                self.kernels[kernel],
                inside_out_words(measured)
            ));
        }
    }

    /// Evaluates `tree` a second time and notes whether the bits are the
    /// same as `first`. Gives the seconds of the second evaluations.
    fn again(
        &mut self,
        watchdog: &mut Watchdog,
        kernels: &[Box<dyn Kernel>],
        what: &str,
        tree: &kerf_geom::SolidMm,
        first: &[Measured],
    ) -> Vec<f64> {
        let mut seconds = Vec::new();
        for (kernel, one) in kernels.iter().enumerate() {
            let second = measure(watchdog, one.as_ref(), what, tree);
            let same = second.bits == first[kernel].bits && second.class == first[kernel].class;
            self.twice[kernel].count(same);
            if !same {
                self.twice_rows.push(format!(
                    "{what}: {} gave other bits the second time",
                    one.name()
                ));
            }
            seconds.push(second.seconds);
        }
        seconds
    }

    /// One sequence of a corpus that has an exact reference.
    #[allow(clippy::too_many_lines)]
    fn sequence_exact(
        &mut self,
        exact: &mut Exact,
        watchdog: &mut Watchdog,
        kernels: &[Box<dyn Kernel>],
        index: u64,
        also: bool,
        digests: &mut [Hash],
    ) {
        let (part, part_also): (&'static str, &'static str) = if exact.corpus == 1 {
            ("corpus 1", "also recorded, corpus 1")
        } else {
            ("corpus 3", "also recorded, corpus 3")
        };
        let sequence = Sequence::draw(exact.corpus, index);
        let references = reference(&sequence);
        exact.count_sequence(&sequence, &references);
        let stock = stock_mm3(&sequence);
        let in_order: Vec<usize> = (0..CUTS).collect();

        for form in Form::BOTH {
            let f = form_index(form);
            let mut clean_so_far = vec![true; kernels.len()];
            for cut in 1..=CUTS {
                let expected = &references[cut - 1];
                let at = place(&sequence, form, cut);
                let tree = sequence.tree(form, cut).to_mm();
                self.note_tree(part, &tree);
                let measured: Vec<Measured> = kernels
                    .iter()
                    .map(|kernel| measure(watchdog, kernel.as_ref(), &at, &tree))
                    .collect();
                let judged: Vec<Judged> = measured
                    .iter()
                    .map(|one| against_reference(one, expected, stock, None))
                    .collect();
                for (kernel, (one, judged)) in measured.iter().zip(&judged).enumerate() {
                    digests[kernel].bits(one.bits);
                    self.note(part, kernel, &at, one);
                    exact.against_reference[f][kernel].count(judged, one, expected);
                    if !judged.clean() {
                        exact.faulty_rows.push(format!(
                            "{at}: {}: {}",
                            self.kernels[kernel],
                            describe(judged, one, expected)
                        ));
                        if clean_so_far[kernel] {
                            let kind = sequence.cuts[cut - 1].kind.name();
                            *exact.first_fault.entry((f, kernel, kind)).or_default() += 1;
                        }
                        clean_so_far[kernel] = false;
                    }
                }
                if let ([first, second], [judged_first, judged_second]) =
                    (measured.as_slice(), judged.as_slice())
                {
                    let reason = disagreement_by_reference(
                        (first, judged_first),
                        (second, judged_second),
                        stock,
                    );
                    exact.kernels_agree[f].count(reason.is_none());
                    if let Some(reason) = reason {
                        exact.disagreements.push(format!("{at}: {reason}"));
                    }
                }
                let second_times = if also {
                    self.again(watchdog, kernels, &at, &tree, &measured)
                } else {
                    Vec::new()
                };
                for (kernel, one) in measured.iter().enumerate() {
                    // The smaller of the two times, where there are two:
                    // what else the machine is doing can only add to one.
                    let seconds = second_times
                        .get(kernel)
                        .map_or(one.seconds, |second| second.min(one.seconds));
                    if exact.corpus == 1 {
                        self.seconds
                            .entry((kernel, "all at once", cut))
                            .or_default()
                            .push(seconds);
                    }
                }
                if !also {
                    continue;
                }

                // The same solid reached other ways, each against the
                // reference. With one cut, "one cut at a time" is the tree
                // of the main run again, so it starts at the second cut.
                let mut varied = Vec::new();
                if cut > 1 {
                    varied.push((
                        "one cut at a time",
                        one_at_a_time(&sequence, form, &in_order[..cut]).to_mm(),
                        None,
                    ));
                }
                for (name, rigid) in placements() {
                    let (whole, pieces) = match name {
                        "moved" => ("own frame, then moved", "every piece moved first"),
                        _ => (
                            "own frame, then turned and moved",
                            "every piece turned and moved first",
                        ),
                    };
                    varied.push((whole, placed_whole(&tree, &rigid), Some(rigid)));
                    varied.push((pieces, placed_piece_by_piece(&tree, &rigid), Some(rigid)));
                }
                if cut == CUTS {
                    let order = shuffled_order(&sequence);
                    varied.push((
                        "shuffled, all at once",
                        all_at_once(&sequence, form, &order).to_mm(),
                        None,
                    ));
                    varied.push((
                        "shuffled, one cut at a time",
                        one_at_a_time(&sequence, form, &order).to_mm(),
                        None,
                    ));
                }
                for (name, tree, placement) in &varied {
                    let what = format!("{at}, {name}");
                    self.note_tree(part_also, tree);
                    for (kernel, one) in kernels.iter().enumerate() {
                        let measured = measure(watchdog, one.as_ref(), &what, tree);
                        self.note(part_also, kernel, &what, &measured);
                        let judged =
                            against_reference(&measured, expected, stock, placement.as_ref());
                        self.also
                            .entry((exact.corpus, *name, f, kernel))
                            .or_default()
                            .count(judged.clean());
                        if !judged.clean() {
                            self.also_rows.push(format!(
                                "{what}: {}: {}",
                                one.name(),
                                describe(&judged, &measured, expected)
                            ));
                        }
                        if *name == "one cut at a time" && exact.corpus == 1 {
                            self.seconds
                                .entry((kernel, "one cut at a time", cut))
                                .or_default()
                                .push(measured.seconds);
                        }
                    }
                }
            }
            for (kernel, clean) in clean_so_far.iter().enumerate() {
                exact.against_reference[f][kernel].sequences += 1;
                exact.against_reference[f][kernel].sequences_clean += u64::from(*clean);
            }
        }
    }

    fn sequence_2(
        &mut self,
        watchdog: &mut Watchdog,
        kernels: &[Box<dyn Kernel>],
        index: u64,
        also: bool,
        digests: &mut [Hash],
    ) {
        let sequence = Sequence::draw(2, index);
        self.drawn_2.count(&sequence);
        let stock = stock_mm3(&sequence);
        let mut by_form: Vec<Vec<Vec<Measured>>> = Vec::new();
        for form in Form::BOTH {
            let f = form_index(form);
            let mut by_cut = Vec::new();
            for cut in 1..=CUTS {
                let at = place(&sequence, form, cut);
                let tree = sequence.tree(form, cut).to_mm();
                self.note_tree("corpus 2", &tree);
                let measured: Vec<Measured> = kernels
                    .iter()
                    .map(|kernel| measure(watchdog, kernel.as_ref(), &at, &tree))
                    .collect();
                // Each mesh at points whose side the cutters as drawn decide.
                let meshes: Vec<&kerf_geom::Mesh> = measured.iter().map(|one| &one.mesh).collect();
                let points: Vec<Points> = points_by_the_cutters(&sequence, form, cut, &meshes);
                for (kernel, (one, points)) in measured.iter().zip(&points).enumerate() {
                    digests[kernel].bits(one.bits);
                    self.note("corpus 2", kernel, &at, one);
                    let sound = one.class.answered() && one.sound() && !one.inside_out();
                    self.sound_2[f][kernel].count(sound);
                    if !sound {
                        self.rows_2.push(format!(
                            "{at}: {}: {}",
                            self.kernels[kernel],
                            one.brief()
                        ));
                    }
                    let total = &mut self.points_2[f][kernel];
                    total.tried += points.tried;
                    total.wrong += points.wrong;
                    total.skipped += points.skipped;
                    total.states_with_a_wrong_point += u64::from(points.wrong > 0);
                    if let Some(first) = &points.first_wrong {
                        self.rows_2.push(format!(
                            "{at}: {}: {} of {} points are on the wrong side, the first: {first}",
                            self.kernels[kernel], points.wrong, points.tried
                        ));
                    }
                }
                if let [first, second] = measured.as_slice() {
                    let reason = disagreement(first, second, stock);
                    let points_right = points.iter().all(|one| one.wrong == 0);
                    self.kernels_agree_2[f].count(reason.is_none() && points_right);
                    if let Some(reason) = reason {
                        self.rows_2.push(format!("{at}: kernels: {reason}"));
                    }
                }
                if also {
                    self.again(watchdog, kernels, &at, &tree, &measured);
                }
                by_cut.push(measured);
            }
            by_form.push(by_cut);
        }
        // The two forms cut the same solid, so each kernel must agree with
        // itself across them.
        for cut in 1..=CUTS {
            let both = by_form[0][cut - 1].iter().zip(&by_form[1][cut - 1]);
            for (kernel, (flush, past)) in both.enumerate() {
                let reason = disagreement(flush, past, stock);
                self.forms_agree_2[kernel].count(reason.is_none());
                if let Some(reason) = reason {
                    self.rows_2.push(format!(
                        "{}: {}: flush form against past form: {reason}",
                        place(&sequence, Form::Flush, cut),
                        self.kernels[kernel]
                    ));
                }
            }
        }
    }

    /// The amended plan's conditions for "Pass" that this run can speak to,
    /// each with what was counted and whether it holds. The rule is applied
    /// to the first kernel.
    pub fn conditions(&self) -> Vec<(String, bool)> {
        let mut conditions = Vec::new();
        let first = self.kernels.first().copied().unwrap_or("the first kernel");
        for exact in [&self.corpus_1, &self.corpus_3] {
            if exact.sequences == 0 {
                continue;
            }
            for (f, form) in Form::BOTH.iter().enumerate() {
                let Some(tally) = exact.against_reference[f].first() else {
                    continue;
                };
                conditions.push((
                    format!(
                        "{first} matches the exact reference on all {} sequences of corpus {}, {} form \
                         ({} of {} states clean; of the {} with a four-way edge, shells counted with the \
                         mesh's own pairings on {} and neither pairing shown on {}; {} of {} cell centres \
                         on the wrong side; largest area difference {:.1e} of the exact area)",
                        exact.sequences,
                        exact.corpus,
                        form.name(),
                        tally.clean,
                        tally.states,
                        tally.four_way.iter().sum::<u64>(),
                        tally.four_way[0] + tally.four_way[1] + tally.four_way[2],
                        tally.four_way[3],
                        tally.cells_wrong,
                        tally.cells,
                        tally.worst_area
                    ),
                    tally.clean == tally.states,
                ));
            }
            if self.kernels.len() > 1 {
                let (clean, states) = exact
                    .kernels_agree
                    .iter()
                    .fold((0, 0), |(clean, states), share| {
                        (clean + share.clean, states + share.states)
                    });
                conditions.push((
                    format!(
                        "the two kernels agree on corpus {}, both forms ({clean} of {states} states: \
                         an answer of one class from each, both meshes sound, each mesh's shells the \
                         reference's with its own pairings, volumes within the rule of each other)",
                        exact.corpus
                    ),
                    exact.kernels_agree.iter().all(Share::all),
                ));
            }
        }
        if self.sequences_2 > 0 {
            let (clean, states) = self
                .kernels_agree_2
                .iter()
                .fold((0, 0), |(clean, states), share| {
                    (clean + share.clean, states + share.states)
                });
            let points =
                self.points_2
                    .iter()
                    .flatten()
                    .fold(PointsTotal::default(), |mut sum, one| {
                        sum.tried += one.tried;
                        sum.wrong += one.wrong;
                        sum.skipped += one.skipped;
                        sum
                    });
            conditions.push((
                format!(
                    "corpus 2 agrees: the two kernels with each other, both forms ({clean} of {states} \
                     states: equal shell counts, volumes within the rule, and no point on the wrong \
                     side; {} points tested against the cutters as drawn, {} on the wrong side, {} \
                     more within a nanometre of a face and not tested)",
                    points.tried, points.wrong, points.skipped
                ),
                self.kernels_agree_2.iter().all(Share::all),
            ));
        }
        if !self.sweep.is_empty() {
            let inside = self
                .sweep
                .iter()
                .filter(|row| row.outside.first().is_some_and(Option::is_none))
                .count();
            let there = self
                .sweep
                .iter()
                .filter(|row| matches!(row.offset, Offset::StepsThere(_)));
            conditions.push((
                format!(
                    "the sweep stays inside its bound ({first}: {inside} of {} rows, of which {} of \
                     {} are float steps of the moved coordinate 10 m from the origin)",
                    self.sweep.len(),
                    there
                        .clone()
                        .filter(|row| row.outside.first().is_some_and(Option::is_none))
                        .count(),
                    there.count()
                ),
                self.sweep.iter().all(|row| row.outside[0].is_none()),
            ));
        }
        if let Some(share) = self.twice.first().filter(|share| share.states > 0) {
            conditions.push((
                format!(
                    "two runs of {first} give the same bits ({} of {} evaluations)",
                    share.clean, share.states
                ),
                share.all(),
            ));
        }
        conditions
    }

    /// True if every condition this run can speak to holds.
    pub fn every_condition_holds(&self) -> bool {
        self.conditions().iter().all(|(_, holds)| *holds)
    }
}

/// The SPEC's figure for a part with 8 cuts: "under 5 ms".
const SPEC_SECONDS: f64 = 5e-3;

/// The middle, the 95th of a hundred and the largest of some times, in
/// milliseconds, and how many of them are not under the SPEC's figure.
fn spread(seconds: &[f64]) -> (f64, f64, f64, usize) {
    let mut sorted = seconds.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |hundredths: usize| {
        sorted
            .get((sorted.len() * hundredths / 100).min(sorted.len().saturating_sub(1)))
            .copied()
            .unwrap_or(f64::NAN)
            * 1e3
    };
    let slow = seconds
        .iter()
        .filter(|seconds| **seconds >= SPEC_SECONDS)
        .count();
    (at(50), at(95), at(100), slow)
}

fn kinds_table(
    out: &mut String,
    kinds: &BTreeMap<(Kind, &'static str), u64>,
    listed: &[Kind],
) -> std::fmt::Result {
    for kind in listed {
        let total: u64 = kinds
            .iter()
            .filter(|((one, _), _)| one == kind)
            .map(|(_, count)| count)
            .sum();
        let ways: Vec<String> = kinds
            .iter()
            .filter(|((one, _), _)| one == kind)
            .map(|((_, way), count)| format!("{way} {count}"))
            .collect();
        let gap = if total == 0 { "  <-- NEVER DRAWN" } else { "" };
        writeln!(
            out,
            "   {:<34} {total:>5}   ({}){gap}",
            kind.name(),
            ways.join(", ")
        )?;
    }
    Ok(())
}

fn rows(out: &mut String, title: &str, rows: &[String]) -> std::fmt::Result {
    writeln!(out, "\n-- {title}: {}", rows.len())?;
    for row in rows {
        writeln!(out, "   {row}")?;
    }
    Ok(())
}

impl Spike {
    /// The table.
    pub fn table(&self) -> String {
        let mut out = String::new();
        self.write(&mut out)
            .expect("writing to a string does not fail");
        out
    }

    #[allow(clippy::too_many_lines)]
    fn write(&self, out: &mut String) -> std::fmt::Result {
        let names = self.kernels.join(" and ");
        writeln!(
            out,
            "KERNEL SPIKE (milestone 0, plan section 6A as amended on 2026-12-24)"
        )?;
        writeln!(
            out,
            "Kernels: {names}. The rule is applied to {}. Build: {}.",
            self.kernels.first().copied().unwrap_or("none"),
            if self.release {
                "release"
            } else {
                "debug (times mean little)"
            }
        )?;
        writeln!(
            out,
            "Seed {SEED:#018x}. Volume rule: within {VOLUME_RULE:e} of the stock volume. \
             Area rule: within {AREA_RULE:e} of the exact area. Hang: no result in 10 s ends the run."
        )?;
        writeln!(
            out,
            "A state is the solid after one cut of one sequence. Forms: flush = a cutter stops \
             exactly in each face of the stock it comes out of; past = it reaches 1 mm past."
        )?;
        writeln!(
            out,
            "Shells: groups of triangles joined through shared edges. A four-way edge is an edge \
             with wood, air, wood and air round it in turn. A sound mesh joins the four faces there \
             round the wood or round the air, and the solid does not say which."
        )?;
        writeln!(
            out,
            "Against the exact reference a result is clean if: it is an answer of the reference's \
             class; the mesh is closed, consistently oriented and finite, with a volume that is not \
             negative and is within the volume rule; at every unit segment of a four-way edge the \
             mesh shows one of the two pairings, and its shells are the reference's counted with \
             those pairings; the centre of every cell of the reference's grid is inside the mesh if \
             the cell is wood and outside if it is air; and the area is within the area rule."
        )?;
        writeln!(
            out,
            "The pairing is read from the mesh's indices. A corner counts as lying in a plane of \
             the grid if it is within {SNAP_MM:e} mm of it; planes are at least 0.396875 mm apart. \
             Inside and outside are told by counting, with signs, the triangles a ray from the \
             point crosses."
        )?;

        self.write_exact(out, &self.corpus_1)?;

        if self.sequences_2 > 0 {
            writeln!(
                out,
                "\n== CORPUS 2: {} sequences with slanted prism cuts, kernel against kernel",
                self.sequences_2
            )?;
            writeln!(
                out,
                "   corpus hash {:#018x} (with the coverage of the first run, which left out the way \
                 each kind was made and the box the reference reads: {:#018x})",
                self.hash_2, self.hash_2_of_the_first_run
            )?;
            writeln!(out, "   cuts drawn, by kind:")?;
            let all: Vec<Kind> = Kind::BOXES.into_iter().chain(Kind::PRISMS).collect();
            kinds_table(out, &self.drawn_2.kinds, &all)?;
            Self::write_drawn(out, &self.drawn_2, self.sequences_2)?;
            writeln!(
                out,
                "   There is no exact reference here. Each mesh is tested at points whose side is \
                 decided by whole-number arithmetic on the stock and the cutters as drawn: the eight \
                 octants round every corner of the stock, of each cutter and of both meshes, about \
                 0.1 mm and about 1 micrometre away. A point within a nanometre of a face decides \
                 nothing and is not tested."
            )?;
            for (f, form) in Form::BOTH.iter().enumerate() {
                for (kernel, name) in self.kernels.iter().enumerate() {
                    let share = self.sound_2[f][kernel];
                    let points = self.points_2[f][kernel];
                    writeln!(
                        out,
                        "   {:<5} {name:<9} an answer and a sound mesh: {} of {} states; points on \
                         the wrong side: {} of {} tested, in {} states ({} more not tested)",
                        form.name(),
                        share.clean,
                        share.states,
                        points.wrong,
                        points.tried,
                        points.states_with_a_wrong_point,
                        points.skipped
                    )?;
                }
                let share = self.kernels_agree_2[f];
                writeln!(
                    out,
                    "   {:<5} the two kernels agree, and neither has a point on the wrong side: {} \
                     of {} states",
                    form.name(),
                    share.clean,
                    share.states
                )?;
            }
            for (kernel, name) in self.kernels.iter().enumerate() {
                let share = self.forms_agree_2[kernel];
                writeln!(
                    out,
                    "   {name:<9} its flush form agrees with its past form: {} of {} states",
                    share.clean, share.states
                )?;
            }
            rows(out, "corpus 2, every row that is not clean", &self.rows_2)?;
        }

        self.write_exact(out, &self.corpus_3)?;

        if !self.sweep.is_empty() {
            self.write_sweep(out)?;
        }

        if !self.also.is_empty() || self.twice.iter().any(|share| share.states > 0) {
            writeln!(
                out,
                "\n== ALSO RECORDED (each against the exact reference, by the same rule as the main runs)"
            )?;
            writeln!(
                out,
                "   \"One cut at a time\" starts at the second cut: with one cut it is the main \
                 run's tree again. A result that was moved is moved back before it is read."
            )?;
            writeln!(
                out,
                "   corpus  what was varied                       form  kernel    states  clean"
            )?;
            for ((corpus, name, f, kernel), share) in &self.also {
                writeln!(
                    out,
                    "   {corpus:<7} {name:<37} {:<5} {:<9} {:>6} {:>6}{}",
                    Form::BOTH[*f].name(),
                    self.kernels[*kernel],
                    share.states,
                    share.clean,
                    if share.all() { "" } else { "  <-- not all" }
                )?;
            }
            rows(
                out,
                "also recorded, every row that is not clean",
                &self.also_rows,
            )?;
            writeln!(
                out,
                "\n   two runs of the same tree in one process (every corpus, both forms):"
            )?;
            for (kernel, name) in self.kernels.iter().enumerate() {
                let share = self.twice[kernel];
                writeln!(
                    out,
                    "      {name:<9} the same bits both times: {} of {} evaluations",
                    share.clean, share.states
                )?;
            }
            rows(
                out,
                "two runs, every evaluation that differed",
                &self.twice_rows,
            )?;
        }

        self.write_noted(out)?;

        if !self.digest.is_empty() {
            writeln!(
                out,
                "\n== ONE NUMBER FOR ALL THE MESHES of the main runs, to compare one run of this command with another"
            )?;
            writeln!(
                out,
                "   kernel    corpus 1 and corpus 2 (the number the first run printed)   corpus 3"
            )?;
            for (kernel, name) in self.kernels.iter().enumerate() {
                writeln!(
                    out,
                    "   {name:<9} {:#018x}                                         {:#018x}",
                    self.digest[kernel],
                    self.digest_3.get(kernel).copied().unwrap_or(0)
                )?;
            }
        }

        if !self.seconds.is_empty() {
            writeln!(
                out,
                "\n== TIME for one evaluation of a whole tree, corpus 1, milliseconds (the SPEC's figure: 8 cuts in under 5 ms){}",
                if self.release { "" } else { " -- DEBUG BUILD" }
            )?;
            writeln!(
                out,
                "   Wall clock. {} The middle is steady; the largest and the count of slow ones \
                 still depend on what else the machine is doing, and are no condition.",
                if self.timed_twice {
                    "For \"all at once\" each tree was evaluated twice and the smaller time is the one counted, because other work on the machine can only add to a time."
                } else {
                    "Each tree was evaluated once."
                }
            )?;
            writeln!(
                out,
                "   kernel    tree               cuts   evaluations   median     95th      max   5 ms or more"
            )?;
            for ((kernel, shape, cuts), seconds) in &self.seconds {
                if ![1, 2, 4, 8].contains(cuts) || (*cuts == 2 && *shape == "all at once") {
                    continue;
                }
                let (median, high, max, slow) = spread(seconds);
                writeln!(
                    out,
                    "   {:<9} {shape:<18} {cuts:>4} {:>13} {median:>8.3} {high:>8.3} {max:>8.3} {slow:>14}",
                    self.kernels[*kernel],
                    seconds.len()
                )?;
            }
        }

        writeln!(
            out,
            "\n== WHICH INPUT FACE A TRIANGLE CAME FROM (what each library offers; nothing was run)"
        )?;
        writeln!(
            out,
            "   manifold  yes: a face ID per input triangle is carried to the output, with the ID of the input solid and whether the triangle comes from its back side"
        )?;
        writeln!(
            out,
            "   boolmesh  no: the public result has no source face; only per-corner values that are interpolated"
        )?;

        writeln!(
            out,
            "\n== THE AMENDED PLAN'S CONDITIONS FOR \"PASS\" that this run can speak to, each with what was counted"
        )?;
        for (condition, holds) in self.conditions() {
            writeln!(
                out,
                "   [{}] {condition}",
                if holds { "yes" } else { "NO " }
            )?;
        }
        let whole = self.corpus_1.sequences == Options::EVERYTHING.corpus_1
            && self.sequences_2 == Options::EVERYTHING.corpus_2
            && self.corpus_3.sequences == Options::EVERYTHING.corpus_3
            && !self.sweep.is_empty()
            && self.twice.first().is_some_and(|share| share.states > 0);
        writeln!(
            out,
            "   {}",
            if whole {
                "This run is the whole of section 6A."
            } else {
                "This run is NOT the whole of section 6A: it speaks only to the conditions above."
            }
        )?;
        Ok(())
    }

    /// What the cuts of a corpus are in their two forms.
    fn write_drawn(out: &mut String, drawn: &Drawn, sequences: u64) -> std::fmt::Result {
        let [face, edge, corner] = drawn.past_against_the_stock;
        writeln!(
            out,
            "   cuts whose two forms differ, because a face of the cutter lies in the plane of a \
             face of the stock, low in low or high in high: {} of {}. Of these, box cutters that \
             share no volume with the stock: {}.",
            drawn.forms_differ,
            sequences * CUTS as u64,
            drawn.forms_differ_outside
        )?;
        writeln!(
            out,
            "   The past form does not take every cutter off the stock's faces: a box cutter that \
             shares no volume with the stock still lies exactly against it in a face ({face} \
             cuts), along an edge ({edge}) or at a corner ({corner}), because it cannot reach past \
             without cutting."
        )
    }

    /// One corpus with an exact reference.
    #[allow(clippy::too_many_lines)]
    fn write_exact(&self, out: &mut String, exact: &Exact) -> std::fmt::Result {
        if exact.sequences == 0 {
            return Ok(());
        }
        if exact.corpus == 1 {
            writeln!(
                out,
                "\n== CORPUS 1: {} sequences, one box and {CUTS} box cuts each, against the exact reference",
                exact.sequences
            )?;
        } else {
            writeln!(
                out,
                "\n== CORPUS 3: {} sequences, one box and {CUTS} box cuts each on a lattice of \
                 5 x 5 x 5 cells, built to leave closed hollows and contacts along an edge only or \
                 at a corner only, against the exact reference",
                exact.sequences
            )?;
        }
        match exact.hash_of_the_first_run {
            Some(first_run) => writeln!(
                out,
                "   corpus hash {:#018x} (with the coverage of the first run, which left out the \
                 way each kind was made and the box the reference reads: {first_run:#018x})",
                exact.hash
            )?,
            None => writeln!(out, "   corpus hash {:#018x}", exact.hash)?,
        }
        if exact.corpus == 1 {
            writeln!(
                out,
                "   cuts drawn, by kind (and by the way the kind was made):"
            )?;
            kinds_table(out, &exact.drawn.kinds, &Kind::BOXES)?;
            let [volume, face, edge, nothing] = exact.edge_or_corner;
            writeln!(
                out,
                "   \"sharing only an edge or a corner\" is said of the cutter against the stock box \
                 or against one earlier cutter, not against the part. Against the part as it stood \
                 before the cut, of these {}: {edge} touch it along an edge or at a corner only, \
                 {volume} remove wood, {face} lie against wood in a face, and {nothing} touch no wood.",
                volume + face + edge + nothing
            )?;
        } else {
            writeln!(out, "   cuts drawn, by kind:")?;
            kinds_table(out, &exact.drawn.kinds, &Kind::CORPUS_3)?;
        }
        Self::write_drawn(out, &exact.drawn, exact.sequences)?;

        exact.write_census(out)?;
        writeln!(
            out,
            "\n   form  kernel    states  clean | hand-back  no answer  class  unsound  inside out  volume  pairing  shells  position    area | sequences clean | zero-area: states, triangles"
        )?;
        for (f, form) in Form::BOTH.iter().enumerate() {
            for (kernel, name) in self.kernels.iter().enumerate() {
                let t = &exact.against_reference[f][kernel];
                writeln!(
                    out,
                    "   {:<5} {name:<9} {:>6} {:>6} | {:>9} {:>10} {:>6} {:>8} {:>11} {:>7} {:>8} {:>7} {:>9} {:>7} | {:>6} of {:<6} | {:>6}, {}",
                    form.name(),
                    t.states,
                    t.clean,
                    t.hand_back,
                    t.no_answer,
                    t.class,
                    t.unsound,
                    t.inside_out,
                    t.volume,
                    t.pairing,
                    t.shells,
                    t.position,
                    t.area,
                    t.sequences_clean,
                    t.sequences,
                    t.states_with_zero_area,
                    t.zero_area_triangles
                )?;
            }
        }
        writeln!(
            out,
            "\n   the {} states with a four-way edge: what each mesh shows at its unit segments",
            exact.four_way_states
        )?;
        writeln!(
            out,
            "   form  kernel    meshes: all round the wood, all round the air, some each way, neither somewhere | unit segments: round the wood, round the air, both, a sheet straight through, not joined"
        )?;
        for (f, form) in Form::BOTH.iter().enumerate() {
            for (kernel, name) in self.kernels.iter().enumerate() {
                let t = &exact.against_reference[f][kernel];
                let [wood, air, mixed, neither] = t.four_way;
                let [s_wood, s_air, s_both, s_through, s_apart] = t.segments;
                writeln!(
                    out,
                    "   {:<5} {name:<9} {wood:>6} {air:>6} {mixed:>6} {neither:>6} | {s_wood:>7} {s_air:>7} {s_both:>5} {s_through:>5} {s_apart:>5}",
                    form.name()
                )?;
            }
        }
        writeln!(
            out,
            "\n   where the wood is, and the area: cell centres tested, on the wrong side, and the largest area difference as a share of the exact area"
        )?;
        for (f, form) in Form::BOTH.iter().enumerate() {
            for (kernel, name) in self.kernels.iter().enumerate() {
                let t = &exact.against_reference[f][kernel];
                writeln!(
                    out,
                    "   {:<5} {name:<9} {:>10} {:>8}   {:.2e}",
                    form.name(),
                    t.cells,
                    t.cells_wrong,
                    t.worst_area
                )?;
            }
        }
        if !exact.first_fault.is_empty() {
            writeln!(
                out,
                "\n   the kind of the first cut that is not clean in a sequence:"
            )?;
            for ((f, kernel, kind), count) in &exact.first_fault {
                writeln!(
                    out,
                    "      {:<5} {:<9} {kind:<34} {count}",
                    Form::BOTH[*f].name(),
                    self.kernels[*kernel]
                )?;
            }
        }
        if self.kernels.len() > 1 {
            for (f, form) in Form::BOTH.iter().enumerate() {
                let share = exact.kernels_agree[f];
                writeln!(
                    out,
                    "   the two kernels agree, {} form: {} of {} states",
                    form.name(),
                    share.clean,
                    share.states
                )?;
            }
        }
        rows(
            out,
            &format!(
                "corpus {}, every row that is not clean against the reference",
                exact.corpus
            ),
            &exact.faulty_rows,
        )?;
        rows(
            out,
            &format!(
                "corpus {}, every state on which the two kernels do not agree",
                exact.corpus
            ),
            &exact.disagreements,
        )
    }

    /// The two things that are counted on their own wherever they turn up:
    /// a hand-back that failed, and a solid with a negative volume.
    fn write_noted(&self, out: &mut String) -> std::fmt::Result {
        writeln!(
            out,
            "\n== A MOVED RESULT THAT FEEDS ANOTHER OPERATION (boolmesh has no move: its adapter takes the result out, moves it and hands it back)"
        )?;
        writeln!(
            out,
            "   A hand-back that fails is not a boolean that failed. It is counted here, on its own. Where two results are compared, it is a disagreement: \"agree\" needs an answer from both."
        )?;
        writeln!(
            out,
            "   part of the spike          trees   with a moved result that feeds another operation   hand-backs that failed, by kernel"
        )?;
        for (part, [fed_on, trees]) in &self.fed_on {
            let failed: Vec<String> = self
                .kernels
                .iter()
                .enumerate()
                .map(|(kernel, name)| {
                    let count = self.hand_backs.get(&(*part, kernel)).copied().unwrap_or(0);
                    format!("{name} {count}")
                })
                .collect();
            writeln!(
                out,
                "   {part:<24} {trees:>7}   {fed_on:>48}   {}",
                failed.join(", ")
            )?;
        }
        rows(out, "every hand-back that failed", &self.hand_back_rows)?;

        writeln!(
            out,
            "\n== SOLIDS WITH A NEGATIVE VOLUME (closed and consistently oriented, so the three flags pass; only the sign shows it)"
        )?;
        writeln!(
            out,
            "   Each is a fault. The volume is a sum of large terms, so a sliver's sign is dependable only if it is further below zero than rounding can move the sum."
        )?;
        writeln!(
            out,
            "   part of the spike          kernel      more than rounding can do   within rounding"
        )?;
        for part in self.fed_on.keys() {
            for (kernel, name) in self.kernels.iter().enumerate() {
                let [beyond, within] = self
                    .inside_out
                    .get(&(*part, kernel))
                    .copied()
                    .unwrap_or_default();
                writeln!(out, "   {part:<24}   {name:<9} {beyond:>27}   {within:>15}")?;
            }
        }
        rows(
            out,
            "every solid with a negative volume",
            &self.inside_out_rows,
        )
    }

    #[allow(clippy::too_many_lines)]
    fn write_sweep(&self, out: &mut String) -> std::fmt::Result {
        writeln!(
            out,
            "\n== NEAR-COINCIDENT SWEEP: {} rows on each kernel",
            self.sweep.len()
        )?;
        writeln!(
            out,
            "   Bound: |volume - exact volume with no offset| <= 2 x contact area x offset + 1e-9 x stock volume, and a sound mesh."
        )?;
        writeln!(
            out,
            "   With no offset the class and the shell count must be the reference's as well. No pair has a four-way edge with no offset, so that count does not turn on a pairing. A solid with a negative volume is outside whatever its size."
        )?;
        writeln!(
            out,
            "   Offsets: none, 1 to 4 float steps of each face's coordinate as built, and 1e-13 to 1e-3 mm, each way: 31 for each placement. {} from the origin there are 8 more: 1 to 4 float steps each way of the coordinate as it is after the move (\"steps there\").",
            sweep::FAR
        )?;
        for pair in sweep::pairs() {
            writeln!(
                out,
                "   {}: {}. Contact area {:.4} mm2. Offset +: {}; -: {}.",
                pair.name,
                pair.about,
                pair.exact(pair.ops[0]).contact_mm2,
                pair.plus,
                pair.minus
            )?;
        }

        writeln!(
            out,
            "\n   rows inside the bound, of the offsets of each line (31, or 39 ten metres from the origin):"
        )?;
        writeln!(
            out,
            "   pair               operation     placement                               {}",
            self.kernels
                .iter()
                .map(|name| format!("{name:>9}"))
                .collect::<Vec<_>>()
                .join(" ")
        )?;
        let mut lines: Vec<(&str, sweep::Op, &str)> = Vec::new();
        for row in &self.sweep {
            if !lines.contains(&(row.pair, row.op, row.placement)) {
                lines.push((row.pair, row.op, row.placement));
            }
        }
        for (pair, op, placement) in &lines {
            let of_line = || {
                self.sweep
                    .iter()
                    .filter(|row| (row.pair, row.op, row.placement) == (*pair, *op, *placement))
            };
            let inside: Vec<String> = (0..self.kernels.len())
                .map(|kernel| {
                    let count = of_line()
                        .filter(|row| row.outside[kernel].is_none())
                        .count();
                    let all = of_line().count();
                    format!(
                        "{:>9}",
                        if count == all {
                            format!("{count}")
                        } else {
                            format!("{count} <--")
                        }
                    )
                })
                .collect();
            writeln!(
                out,
                "   {pair:<18} {:<13} {placement:<39} {}",
                op.name(),
                inside.join(" ")
            )?;
        }

        let there = |kernel: usize| {
            let rows = self
                .sweep
                .iter()
                .filter(|row| matches!(row.offset, Offset::StepsThere(_)));
            (
                rows.clone()
                    .filter(|row| row.outside[kernel].is_none())
                    .count(),
                rows.count(),
            )
        };
        writeln!(
            out,
            "\n   the rows of float steps of the moved coordinate, {} from the origin, inside the bound: {}",
            sweep::FAR,
            self.kernels
                .iter()
                .enumerate()
                .map(|(kernel, name)| {
                    let (inside, all) = there(kernel);
                    format!("{name} {inside} of {all}")
                })
                .collect::<Vec<_>>()
                .join(", ")
        )?;

        if !self.flush_ends.is_empty() {
            let (low, high) = sweep::FLUSH_SEARCH_MM;
            writeln!(
                out,
                "\n   where {} stops answering as if the faces were flush: the largest offset at which the class and the shell count are still those of the row with no offset, measured by halving between {low:e} and {high:e} mm forty times",
                self.kernels.first().copied().unwrap_or("the first kernel")
            )?;
            writeln!(
                out,
                "   pair               operation     way   placement    flush up to, mm   first not flush, mm   largest coordinate, mm   flush up to, as a share of it"
            )?;
            for one in &self.flush_ends {
                let way = if one.sign > 0.0 { "+" } else { "-" };
                match one.between_mm {
                    Some((flush, not)) => writeln!(
                        out,
                        "   {:<18} {:<13} {way:<5} {:<12} {flush:>15.3e} {not:>21.3e} {:>24.3} {:>31.2e}",
                        one.pair,
                        one.op.name(),
                        one.placement,
                        one.largest_mm,
                        flush / one.largest_mm
                    )?,
                    None => writeln!(
                        out,
                        "   {:<18} {:<13} {way:<5} {:<12} the two ends of the search gave no change of answer; largest coordinate {:.3} mm",
                        one.pair,
                        one.op.name(),
                        one.placement,
                        one.largest_mm
                    )?,
                }
            }
        }

        let outside: Vec<String> = self
            .sweep
            .iter()
            .flat_map(|row| {
                row.outside.iter().enumerate().filter_map(|(kernel, why)| {
                    why.as_ref().map(|why| {
                        format!(
                            "sweep: {}, {}, {}, offset {}: {}: {why}",
                            row.pair,
                            row.op.name(),
                            row.placement,
                            row.offset.label(),
                            self.kernels[kernel]
                        )
                    })
                })
            })
            .collect();
        rows(out, "sweep, every row outside the bound", &outside)?;

        writeln!(
            out,
            "\n-- sweep, every row (class, flags, shells, triangles, volume less the exact volume with no offset; then the bound)"
        )?;
        for row in &self.sweep {
            let cells: Vec<String> = row
                .measured
                .iter()
                .zip(&row.outside)
                .map(|(one, why)| match &one.message {
                    Some(_) => format!("{:<40}", one.class.name()),
                    None => format!(
                        "{:<5} {} {:>2} {:>4} {:>+11.3e} {:<3}",
                        one.class.name(),
                        one.flags(),
                        one.shells,
                        one.triangles,
                        one.volume_mm3 - row.exact_mm3,
                        if why.is_some() { "OUT" } else { "in" }
                    ),
                })
                .collect();
            writeln!(
                out,
                "   {:<18} {:<12} {:<38} {:>14} | {} | bound {:.3e}",
                row.pair,
                row.op.name(),
                row.placement,
                row.offset.label(),
                cells.join(" | "),
                row.bound_mm3
            )?;
        }
        Ok(())
    }
}

/// One sequence in full: what was drawn, and what each kernel made of every
/// cut in both forms. For running one row of the table again.
pub fn replay(
    watchdog: &mut Watchdog,
    kernels: &[Box<dyn Kernel>],
    corpus: u64,
    index: u64,
) -> String {
    let mut out = String::new();
    let sequence = Sequence::draw(corpus, index);
    let stock = stock_mm3(&sequence);
    let _ = writeln!(
        out,
        "corpus {corpus} seed {SEED:#018x} sequence {index}\nstock, in steps of 1/64 in: {:?} to {:?} ({stock:.9} mm3)",
        sequence.stock.min, sequence.stock.max
    );
    if corpus == 3 {
        let _ = writeln!(out, "built round: {}", BUILT[(index % 20) as usize]);
    }
    for (number, cut) in sequence.cuts.iter().enumerate() {
        let _ = writeln!(
            out,
            "cut {}: {} ({})\n   in steps: {:?}\n   flush form, nm: {:?}\n   past form, nm:  {:?}",
            number + 1,
            cut.kind.name(),
            cut.variant,
            cut.grid.map(|grid| (grid.min, grid.max)),
            cut.flush,
            cut.past
        );
    }
    let references = if corpus == 2 {
        Vec::new()
    } else {
        reference(&sequence)
    };
    for form in Form::BOTH {
        for cut in 1..=CUTS {
            let at = place(&sequence, form, cut);
            let _ = writeln!(out, "{at}");
            let expected = references.get(cut - 1);
            if let Some(expected) = expected {
                let contacts = expected.filled.contacts();
                let _ = writeln!(
                    out,
                    "   reference: volume {:.9}, area {:.9}, {} pieces, {} closed hollows, {} unit segments of four-way edges; shells {} with every one paired round the wood, {} round the air",
                    expected.volume_mm3,
                    expected.area_mm2,
                    contacts.pieces,
                    contacts.hollows,
                    expected.four_way.len(),
                    expected.shells_around_wood,
                    expected.shells_around_air
                );
            }
            let tree = sequence.tree(form, cut).to_mm();
            let measured: Vec<Measured> = kernels
                .iter()
                .map(|kernel| measure(watchdog, kernel.as_ref(), &at, &tree))
                .collect();
            let points = if expected.is_none() {
                let meshes: Vec<&kerf_geom::Mesh> = measured.iter().map(|one| &one.mesh).collect();
                points_by_the_cutters(&sequence, form, cut, &meshes)
            } else {
                Vec::new()
            };
            for (number, (kernel, measured)) in kernels.iter().zip(&measured).enumerate() {
                let verdict = match (expected, points.get(number)) {
                    (Some(expected), _) => {
                        let judged = against_reference(measured, expected, stock, None);
                        let [wood, air, both, through, apart] = judged.shown;
                        let shown = if expected.four_way.is_empty() {
                            String::new()
                        } else {
                            format!(
                                " (unit segments paired round the wood {wood}, round the air {air}, both {both}, straight through {through}, not joined {apart})"
                            )
                        };
                        if judged.clean() {
                            format!("  clean{shown}")
                        } else {
                            format!(
                                "  NOT CLEAN{shown}: {}",
                                describe(&judged, measured, expected)
                            )
                        }
                    }
                    (None, Some(points)) => format!(
                        "  points on the wrong side: {} of {} ({} not tested){}",
                        points.wrong,
                        points.tried,
                        points.skipped,
                        points
                            .first_wrong
                            .as_ref()
                            .map_or(String::new(), |first| format!(", the first: {first}"))
                    ),
                    (None, None) => String::new(),
                };
                let _ = writeln!(
                    out,
                    "   {:<9} {}, area {:.9}, {} triangles, {} of zero area{verdict}",
                    kernel.name(),
                    measured.brief(),
                    measured.area_mm2,
                    measured.triangles,
                    measured.zero_area
                );
            }
        }
    }
    out
}

/// [`Tally::count`] for the test of the harness.
pub fn count_for_test(
    tally: &mut Tally,
    judged: &Judged,
    measured: &Measured,
    reference: &Reference,
) {
    tally.count(judged, measured, reference);
}
