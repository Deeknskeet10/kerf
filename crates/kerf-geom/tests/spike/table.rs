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

use super::cuts::{CUTS, Form, Kind, Sequence, corpus_hash};
use super::dice::Hash;
use super::judge::{
    Class, Expected, Faults, Measured, against_reference, all_at_once, describe, disagreement,
    inside_out_words, measure, moved_results_fed_on, one_at_a_time, placed_piece_by_piece,
    placed_whole, placements, reference, shuffled_order, stock_mm3,
};
use super::sweep::{self, Offset};
use super::{SEED, VOLUME_RULE};
use crate::common::watchdog::Watchdog;

/// Which parts of the spike to run.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// How many sequences of corpus 1. The plan's count is 1,000.
    pub corpus_1: u64,
    /// How many of corpus 2. The plan's count is 200.
    pub corpus_2: u64,
    pub sweep: bool,
    /// The plan's "also recorded" list.
    pub also: bool,
}

impl Options {
    /// All of section 6A.
    pub const EVERYTHING: Self = Self {
        corpus_1: 1000,
        corpus_2: 200,
        sweep: true,
        also: true,
    };

    /// Only the first sequences of corpus 1 against the reference.
    pub const fn first(sequences: u64) -> Self {
        Self {
            corpus_1: sequences,
            corpus_2: 0,
            sweep: false,
            also: false,
        }
    }
}

/// Counts for one kernel in one form of one corpus.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    pub shells: u64,
    /// Of `shells`: the count is the one with edges paired around the air,
    /// and nothing else is wrong.
    pub shells_by_edge_pairing_only: u64,
    pub volume: u64,
    pub sequences: u64,
    pub sequences_clean: u64,
    pub states_with_zero_area: u64,
    pub zero_area_triangles: u64,
}

impl Tally {
    fn count(&mut self, faults: &Faults, measured: &Measured, expected: Option<&Expected>) {
        self.states += 1;
        self.clean += u64::from(faults.clean());
        self.hand_back += u64::from(faults.hand_back);
        self.no_answer += u64::from(faults.no_answer);
        self.class += u64::from(faults.class);
        self.unsound += u64::from(faults.unsound);
        self.inside_out += u64::from(faults.inside_out);
        self.shells += u64::from(faults.shells);
        self.volume += u64::from(faults.volume);
        let only_shells = Faults {
            shells: true,
            ..Faults::default()
        };
        if *faults == only_shells
            && expected.is_some_and(|expected| measured.shells == expected.shells_around_air)
        {
            self.shells_by_edge_pairing_only += 1;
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

/// Everything the spike found.
#[derive(Default)]
pub struct Spike {
    pub kernels: Vec<&'static str>,
    pub release: bool,

    // Corpus 1.
    pub sequences_1: u64,
    pub hash_1: u64,
    pub kinds_1: BTreeMap<(Kind, &'static str), u64>,
    pub flush_with_stock_1: u64,
    /// By form, then kernel.
    pub against_reference: [Vec<Tally>; 2],
    pub faulty_rows: Vec<String>,
    /// The kind of the first cut that is not clean, by form and kernel.
    pub first_fault: BTreeMap<(usize, usize, &'static str), u64>,
    /// By form.
    pub kernels_agree_1: [Share; 2],
    pub disagreements_1: Vec<String>,
    /// States in which the two pairings of an edge give different counts:
    /// first those where two pieces of wood touch along an edge only (the
    /// reference has the larger count), then those where a hollow touches
    /// other air along an edge only (the reference has the smaller). And
    /// for each kernel and each of the two, how many results had the
    /// reference's count, the other pairing's, or neither.
    pub edge_states: [u64; 2],
    pub edge_followed: Vec<[[u64; 3]; 2]>,

    // Corpus 2.
    pub sequences_2: u64,
    pub hash_2: u64,
    pub kinds_2: BTreeMap<(Kind, &'static str), u64>,
    pub flush_with_stock_2: u64,
    /// By form, then kernel: an answer and a sound mesh.
    pub sound_2: [Vec<Share>; 2],
    pub kernels_agree_2: [Share; 2],
    /// By kernel: the two forms give the same solid.
    pub forms_agree_2: Vec<Share>,
    pub rows_2: Vec<String>,

    // The sweep.
    pub sweep: Vec<sweep::Row>,

    // Also recorded. By what was varied, form and kernel.
    pub also: BTreeMap<(&'static str, usize, usize), Share>,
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
    /// States on which two results were not compared, because one of them
    /// was a hand-back that failed. Not agreement and not disagreement.
    pub not_compared: u64,
    /// Solid results with a negative volume, by part of the spike and
    /// kernel: first those further below zero than rounding can have moved
    /// the sum, then the rest. And each of them.
    pub inside_out: BTreeMap<(&'static str, usize), [u64; 2]>,
    pub inside_out_rows: Vec<String>,
    /// Seconds for one evaluation, by kernel, tree shape and number of cuts.
    pub seconds: BTreeMap<(usize, &'static str, usize), Vec<f64>>,
    /// A hash of every mesh of the main runs, by kernel.
    pub digest: Vec<u64>,
}

fn form_index(form: Form) -> usize {
    match form {
        Form::Flush => 0,
        Form::Past => 1,
    }
}

fn count_kinds(
    sequence: &Sequence,
    kinds: &mut BTreeMap<(Kind, &'static str), u64>,
    flush_with_stock: &mut u64,
) {
    for cut in &sequence.cuts {
        *kinds.entry((cut.kind, cut.variant)).or_default() += 1;
        *flush_with_stock += u64::from(cut.is_flush_with_the_stock());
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
        let mut spike = Self {
            kernels: kernels.iter().map(|kernel| kernel.name()).collect(),
            release: !cfg!(debug_assertions),
            sequences_1: options.corpus_1,
            sequences_2: options.corpus_2,
            hash_1: corpus_hash(1, options.corpus_1),
            hash_2: corpus_hash(2, options.corpus_2),
            against_reference: [vec![Tally::default(); count], vec![Tally::default(); count]],
            edge_followed: vec![[[0; 3]; 2]; count],
            sound_2: [vec![Share::default(); count], vec![Share::default(); count]],
            forms_agree_2: vec![Share::default(); count],
            twice: vec![Share::default(); count],
            ..Self::default()
        };
        let mut digests: Vec<Hash> = (0..count).map(|_| Hash::new()).collect();
        for index in 0..options.corpus_1 {
            spike.sequence_1(watchdog, kernels, index, options.also, &mut digests);
        }
        for index in 0..options.corpus_2 {
            spike.sequence_2(watchdog, kernels, index, options.also, &mut digests);
        }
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
        }
        spike.digest = digests.iter().map(Hash::finish).collect();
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

    /// Counts whether two results of one solid agree, unless one of them is
    /// a hand-back that failed: then they are not compared, and the
    /// hand-back is in its own list.
    fn compare(&mut self, one: &Measured, other: &Measured, stock: f64) -> Option<Option<String>> {
        if one.class == Class::HandBack || other.class == Class::HandBack {
            self.not_compared += 1;
            return None;
        }
        Some(disagreement(one, other, stock))
    }

    /// Evaluates `tree` a second time and notes whether the bits are the
    /// same as `first`.
    fn again(
        &mut self,
        watchdog: &mut Watchdog,
        kernels: &[Box<dyn Kernel>],
        what: &str,
        tree: &kerf_geom::SolidMm,
        first: &[Measured],
    ) {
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
        }
    }

    fn sequence_1(
        &mut self,
        watchdog: &mut Watchdog,
        kernels: &[Box<dyn Kernel>],
        index: u64,
        also: bool,
        digests: &mut [Hash],
    ) {
        let sequence = Sequence::draw(1, index);
        count_kinds(&sequence, &mut self.kinds_1, &mut self.flush_with_stock_1);
        let expected = reference(&sequence);
        let stock = stock_mm3(&sequence);
        let in_order: Vec<usize> = (0..CUTS).collect();

        for expected in &expected {
            if expected.turns_on_an_edge() {
                self.edge_states[edge_kind(expected)] += 1;
            }
        }

        for form in Form::BOTH {
            let f = form_index(form);
            let mut clean_so_far = vec![true; kernels.len()];
            for cut in 1..=CUTS {
                let expected = &expected[cut - 1];
                let at = place(&sequence, form, cut);
                let tree = sequence.tree(form, cut).to_mm();
                self.note_tree("corpus 1", &tree);
                let measured: Vec<Measured> = kernels
                    .iter()
                    .map(|kernel| measure(watchdog, kernel.as_ref(), &at, &tree))
                    .collect();
                for (kernel, one) in measured.iter().enumerate() {
                    digests[kernel].bits(one.bits);
                    self.note("corpus 1", kernel, &at, one);
                    let faults = against_reference(one, expected, stock);
                    self.against_reference[f][kernel].count(&faults, one, Some(expected));
                    if !faults.clean() {
                        self.faulty_rows.push(format!(
                            "{at}: {}: {}",
                            self.kernels[kernel],
                            describe(&faults, one, expected)
                        ));
                        if clean_so_far[kernel] {
                            let kind = sequence.cuts[cut - 1].kind.name();
                            *self.first_fault.entry((f, kernel, kind)).or_default() += 1;
                        }
                        clean_so_far[kernel] = false;
                    }
                    if expected.turns_on_an_edge() && form == Form::Flush && one.class.answered() {
                        let followed = if one.shells == expected.shells {
                            0
                        } else if one.shells == expected.shells_around_air {
                            1
                        } else {
                            2
                        };
                        self.edge_followed[kernel][edge_kind(expected)][followed] += 1;
                    }
                    self.seconds
                        .entry((kernel, "all at once", cut))
                        .or_default()
                        .push(one.seconds);
                }
                if let [first, second] = measured.as_slice()
                    && let Some(reason) = self.compare(first, second, stock)
                {
                    self.kernels_agree_1[f].count(reason.is_none());
                    if let Some(reason) = reason {
                        self.disagreements_1.push(format!("{at}: {reason}"));
                    }
                }
                if !also {
                    continue;
                }
                self.again(watchdog, kernels, &at, &tree, &measured);

                // The same solid reached other ways, each against the
                // reference.
                let mut varied = vec![(
                    "one cut at a time",
                    one_at_a_time(&sequence, form, &in_order[..cut]).to_mm(),
                )];
                for (name, rigid) in placements() {
                    let (whole, pieces) = match name {
                        "moved" => ("own frame, then moved", "every piece moved first"),
                        _ => (
                            "own frame, then turned and moved",
                            "every piece turned and moved first",
                        ),
                    };
                    varied.push((whole, placed_whole(&tree, &rigid)));
                    varied.push((pieces, placed_piece_by_piece(&tree, &rigid)));
                }
                if cut == CUTS {
                    let order = shuffled_order(&sequence);
                    varied.push((
                        "shuffled, all at once",
                        all_at_once(&sequence, form, &order).to_mm(),
                    ));
                    varied.push((
                        "shuffled, one cut at a time",
                        one_at_a_time(&sequence, form, &order).to_mm(),
                    ));
                }
                for (name, tree) in &varied {
                    let what = format!("{at}, {name}");
                    self.note_tree("also recorded", tree);
                    for (kernel, one) in kernels.iter().enumerate() {
                        let measured = measure(watchdog, one.as_ref(), &what, tree);
                        self.note("also recorded", kernel, &what, &measured);
                        let faults = against_reference(&measured, expected, stock);
                        self.also
                            .entry((*name, f, kernel))
                            .or_default()
                            .count(faults.clean());
                        if !faults.clean() {
                            self.also_rows.push(format!(
                                "{what}: {}: {}",
                                one.name(),
                                describe(&faults, &measured, expected)
                            ));
                        }
                        if *name == "one cut at a time" {
                            self.seconds
                                .entry((kernel, "one cut at a time", cut))
                                .or_default()
                                .push(measured.seconds);
                        }
                    }
                }
            }
            for (kernel, clean) in clean_so_far.iter().enumerate() {
                self.against_reference[f][kernel].sequences += 1;
                self.against_reference[f][kernel].sequences_clean += u64::from(*clean);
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
        count_kinds(&sequence, &mut self.kinds_2, &mut self.flush_with_stock_2);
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
                for (kernel, one) in measured.iter().enumerate() {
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
                }
                if let [first, second] = measured.as_slice()
                    && let Some(reason) = self.compare(first, second, stock)
                {
                    self.kernels_agree_2[f].count(reason.is_none());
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
                let Some(reason) = self.compare(flush, past, stock) else {
                    continue;
                };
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

    /// The plan's conditions for "Pass" that this run can speak to, each
    /// with whether it holds. The rule is applied to the first kernel.
    pub fn conditions(&self) -> Vec<(String, bool)> {
        let mut conditions = Vec::new();
        let first = self.kernels.first().copied().unwrap_or("the first kernel");
        if self.sequences_1 > 0 {
            for (f, form) in Form::BOTH.iter().enumerate() {
                let tally = &self.against_reference[f][0];
                conditions.push((
                    format!(
                        "{first} matches the exact reference on all {} sequences of corpus 1, {} form",
                        self.sequences_1,
                        form.name()
                    ),
                    tally.clean == tally.states,
                ));
            }
            if self.kernels.len() > 1 {
                conditions.push((
                    "the two kernels agree on corpus 1, both forms".to_owned(),
                    self.kernels_agree_1.iter().all(Share::all),
                ));
            }
        }
        if self.sequences_2 > 0 {
            conditions.push((
                "corpus 2 agrees: the two kernels with each other, both forms".to_owned(),
                self.kernels_agree_2.iter().all(Share::all),
            ));
        }
        if !self.sweep.is_empty() {
            conditions.push((
                format!("the sweep stays inside its bound ({first})"),
                self.sweep.iter().all(|row| row.outside[0].is_none()),
            ));
        }
        if self.twice.first().is_some_and(|share| share.states > 0) {
            conditions.push((
                format!("two runs of {first} give the same bits"),
                self.twice[0].all(),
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
        writeln!(out, "KERNEL SPIKE (milestone 0, plan section 6A)")?;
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
             Hang: no result in 10 s ends the run."
        )?;
        writeln!(
            out,
            "A state is the solid after one cut of one sequence. Forms: flush = a cutter stops \
             exactly in each face of the stock it comes out of; past = it reaches 1 mm past."
        )?;
        writeln!(
            out,
            "Shells: groups of triangles joined through shared edges. The reference pairs the \
             surface around the wood where wood touches wood along an edge only, and a corner \
             joins nothing."
        )?;

        if self.sequences_1 > 0 {
            writeln!(
                out,
                "\n== CORPUS 1: {} sequences, one box and {CUTS} box cuts each, against the exact reference",
                self.sequences_1
            )?;
            writeln!(out, "   corpus hash {:#018x}", self.hash_1)?;
            writeln!(
                out,
                "   cuts drawn, by kind (and by the way the kind was made):"
            )?;
            kinds_table(out, &self.kinds_1, &Kind::BOXES)?;
            writeln!(
                out,
                "   cuts that stop in an open face of the stock, so that their two forms differ: {} of {}",
                self.flush_with_stock_1,
                self.sequences_1 * CUTS as u64
            )?;
            writeln!(
                out,
                "   states in which the shell count turns on how an edge is paired: {} of {}. What each kernel returned (flush form):",
                self.edge_states.iter().sum::<u64>(),
                self.sequences_1 * CUTS as u64
            )?;
            for (kind, what) in [
                "two pieces of wood touch along an edge only (the reference: two shells there)",
                "a hollow touches other air along an edge only (the reference: no shell of its own)",
            ]
            .iter()
            .enumerate()
            {
                writeln!(out, "      {what}: {} states", self.edge_states[kind])?;
                for (kernel, name) in self.kernels.iter().enumerate() {
                    let [wood, air, neither] = self.edge_followed[kernel][kind];
                    writeln!(
                        out,
                        "         {name:<9} the reference's count {wood}, the other pairing's {air}, neither {neither}"
                    )?;
                }
            }
            writeln!(
                out,
                "\n   form  kernel    states  clean | hand-back  no answer  class  unsound  inside out  shells (edge pairing only)  volume | sequences clean | zero-area: states, triangles"
            )?;
            for (f, form) in Form::BOTH.iter().enumerate() {
                for (kernel, name) in self.kernels.iter().enumerate() {
                    let t = &self.against_reference[f][kernel];
                    writeln!(
                        out,
                        "   {:<5} {name:<9} {:>6} {:>6} | {:>9} {:>10} {:>6} {:>8} {:>11} {:>7} {:>20} {:>7} | {:>6} of {:<6} | {:>6}, {}",
                        form.name(),
                        t.states,
                        t.clean,
                        t.hand_back,
                        t.no_answer,
                        t.class,
                        t.unsound,
                        t.inside_out,
                        t.shells,
                        t.shells_by_edge_pairing_only,
                        t.volume,
                        t.sequences_clean,
                        t.sequences,
                        t.states_with_zero_area,
                        t.zero_area_triangles
                    )?;
                }
            }
            if !self.first_fault.is_empty() {
                writeln!(
                    out,
                    "\n   the kind of the first cut that is not clean in a sequence:"
                )?;
                for ((f, kernel, kind), count) in &self.first_fault {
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
                    let share = self.kernels_agree_1[f];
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
                "corpus 1, every row that is not clean against the reference",
                &self.faulty_rows,
            )?;
            rows(
                out,
                "corpus 1, every state on which the two kernels do not agree",
                &self.disagreements_1,
            )?;
        }

        if self.sequences_2 > 0 {
            writeln!(
                out,
                "\n== CORPUS 2: {} sequences with slanted prism cuts, kernel against kernel",
                self.sequences_2
            )?;
            writeln!(out, "   corpus hash {:#018x}", self.hash_2)?;
            writeln!(out, "   cuts drawn, by kind:")?;
            let all: Vec<Kind> = Kind::BOXES.into_iter().chain(Kind::PRISMS).collect();
            kinds_table(out, &self.kinds_2, &all)?;
            writeln!(
                out,
                "   cuts whose two forms differ: {} of {}",
                self.flush_with_stock_2,
                self.sequences_2 * CUTS as u64
            )?;
            for (f, form) in Form::BOTH.iter().enumerate() {
                for (kernel, name) in self.kernels.iter().enumerate() {
                    let share = self.sound_2[f][kernel];
                    writeln!(
                        out,
                        "   {:<5} {name:<9} an answer and a sound mesh: {} of {} states",
                        form.name(),
                        share.clean,
                        share.states
                    )?;
                }
                let share = self.kernels_agree_2[f];
                writeln!(
                    out,
                    "   {:<5} the two kernels agree: {} of {} states",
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

        if !self.sweep.is_empty() {
            self.write_sweep(out)?;
        }

        if !self.also.is_empty() || self.twice.iter().any(|share| share.states > 0) {
            writeln!(
                out,
                "\n== ALSO RECORDED (corpus 1 unless said, against the exact reference)"
            )?;
            writeln!(
                out,
                "   what was varied                       form  kernel    states  clean"
            )?;
            for ((name, f, kernel), share) in &self.also {
                writeln!(
                    out,
                    "   {name:<37} {:<5} {:<9} {:>6} {:>6}{}",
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
                "\n   two runs of the same tree in one process (both corpora, both forms):"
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
            for (kernel, name) in self.kernels.iter().enumerate() {
                writeln!(out, "   {name:<9} {:#018x}", self.digest[kernel])?;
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
                "   kernel    tree               cuts   evaluations   median     95th      max   5 ms or more"
            )?;
            for ((kernel, shape, cuts), seconds) in &self.seconds {
                if ![1, 4, 8].contains(cuts) {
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
            "\n== THE PLAN'S CONDITIONS FOR \"PASS\" that this run can speak to"
        )?;
        for (condition, holds) in self.conditions() {
            writeln!(
                out,
                "   [{}] {condition}",
                if holds { "yes" } else { "NO " }
            )?;
        }
        let whole = self.sequences_1 == Options::EVERYTHING.corpus_1
            && self.sequences_2 == Options::EVERYTHING.corpus_2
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

    /// The two things that are counted on their own wherever they turn up:
    /// a hand-back that failed, and a solid with a negative volume.
    fn write_noted(&self, out: &mut String) -> std::fmt::Result {
        writeln!(
            out,
            "\n== A MOVED RESULT THAT FEEDS ANOTHER OPERATION (boolmesh has no move: its adapter takes the result out, moves it and hands it back)"
        )?;
        writeln!(
            out,
            "   A hand-back that fails is not a boolean that failed. It is counted here, on its own, and is no disagreement between the kernels."
        )?;
        writeln!(
            out,
            "   part of the spike   trees   with a moved result that feeds another operation   hand-backs that failed, by kernel"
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
                "   {part:<17} {trees:>7}   {fed_on:>48}   {}",
                failed.join(", ")
            )?;
        }
        writeln!(
            out,
            "   states on which two results were not compared because one was a hand-back that failed: {}",
            self.not_compared
        )?;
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
            "   part of the spike   kernel      more than rounding can do   within rounding"
        )?;
        for part in self.fed_on.keys() {
            for (kernel, name) in self.kernels.iter().enumerate() {
                let [beyond, within] = self
                    .inside_out
                    .get(&(*part, kernel))
                    .copied()
                    .unwrap_or_default();
                writeln!(out, "   {part:<17}   {name:<9} {beyond:>27}   {within:>15}")?;
            }
        }
        rows(
            out,
            "every solid with a negative volume",
            &self.inside_out_rows,
        )
    }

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
            "   With no offset the class and the shell count must be the reference's as well. A solid with a negative volume is outside whatever its size."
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
            "\n   rows inside the bound, of the 31 offsets of each line:"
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
            let label = match row.offset {
                Offset::Steps(_) | Offset::Mm(_) => row.offset.label(),
            };
            writeln!(
                out,
                "   {:<18} {:<12} {:<38} {:>10} | {} | bound {:.3e}",
                row.pair,
                row.op.name(),
                row.placement,
                label,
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
    let expected = if corpus == 1 {
        reference(&sequence)
    } else {
        Vec::new()
    };
    for form in Form::BOTH {
        for cut in 1..=CUTS {
            let at = place(&sequence, form, cut);
            let _ = writeln!(out, "{at}");
            if let Some(expected) = expected.get(cut - 1) {
                let _ = writeln!(
                    out,
                    "   reference: volume {:.9}, shells {} (with edges paired around the air: {})",
                    expected.volume_mm3, expected.shells, expected.shells_around_air
                );
            }
            let tree = sequence.tree(form, cut).to_mm();
            for kernel in kernels {
                let measured = measure(watchdog, kernel.as_ref(), &at, &tree);
                let verdict = expected.get(cut - 1).map_or(String::new(), |expected| {
                    let faults = against_reference(&measured, expected, stock);
                    if faults.clean() {
                        "  clean".to_owned()
                    } else {
                        format!("  NOT CLEAN: {}", describe(&faults, &measured, expected))
                    }
                });
                let _ = writeln!(
                    out,
                    "   {:<9} {}, {} triangles, {} of zero area{verdict}",
                    kernel.name(),
                    measured.brief(),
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
    faults: &Faults,
    measured: &Measured,
    expected: &Expected,
) {
    tally.count(faults, measured, Some(expected));
}

/// Which of the two ways a count can turn on an edge: 0 if the reference
/// has the larger count (two pieces of wood touch along an edge only), 1 if
/// the smaller (a hollow touches other air along an edge only).
fn edge_kind(expected: &Expected) -> usize {
    usize::from(expected.shells < expected.shells_around_air)
}
