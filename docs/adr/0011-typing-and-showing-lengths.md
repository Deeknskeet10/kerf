# 0011. How lengths are typed and shown

Status: accepted on 2026-12-26, at the start of milestone 1. It settles item B5 of `docs/spec-risks.md`, which ADR 0002 left for this milestone.

## Context

The SPEC asks that a length field accept `28 1/2`, `28.5"`, `2' 4 1/2"`, `724mm` and simple arithmetic such as `96/3 - 1/8`, and that a typed unit always wins over the project's. A hyphen is the trap: lumber is written `3-1/2` and `2'-4 1/2"`, and read as arithmetic those are 2 1/2 in and 19 1/2 in. The standard Kerf takes its sizes from prints `1-1/2` itself.

Showing has the opposite problem. A length is a whole number of nanometres, and most of them are not a fraction a tape measure has.

## Decision

- **One module, `kerf_core::units`, reads every length field and writes every length the app shows.**
- **A number with no unit is in the project's units**: inches in either inch setting, millimetres in the metric one. A typed unit wins: `724mm` in an inch project is 724 mm. Units read are `in`, `inch`, `inches` and `"`; `ft`, `foot`, `feet` and `'`; `mm`, `cm` and `m`.
- **Feet and inches together are one length**: `2' 4 1/2"`, `2'4"`, `2 ft 4 1/2 in`, and with a hyphen straight after the foot mark, `2'-4 1/2"`.
- **Subtraction needs a space on both sides**, as in the SPEC's own example. A hyphen with no spaces between a whole number and a fraction (`3-1/2`) is refused with a message that shows both readings and how to write each.
- **Arithmetic is `+`, `-`, `*`, `/` and brackets.** A length may be multiplied or divided by a plain number. Two lengths cannot be multiplied, and a length cannot be divided by a length.
- **Arithmetic is done in exact fractions and rounded once**, to the nearest nanometre, only if the result falls between two. The reader says when it rounded.
- **The value is stored, not the text.** `96/3 - 1/8` becomes 31 7/8 in and the expression is gone. Kerf has no stored formulas (SPEC section 7).
- **Fractional inches show the nearest 1/64 in**, as a whole number and a fraction in lowest terms, with the inch mark. **Decimal inches show at most four places, millimetres at most three.**
- **A shown length that is not exact is marked with `~`.** A field shows the value it read, so `11/2` typed in an inch project comes back as `5 1/2"`.
- **Lengths are shown in inches only, without feet**, in the inch settings. Lumber and sheets are named in inches up to 96 and beyond, and one unit in a column is easier to compare.
- **Messages show the user's text in quotes with control characters escaped.**
- **Angles are typed and shown in degrees with a decimal point**, down to a millionth of a degree.
- **Files do not use this module.** They hold the exact spelling of ADR 0010.

## Consequences

- A project in millimetres built from inch stock shows `88.9 mm` for 3 1/2 in, which is exact, and `~1.588 mm` for 1/16 in, where three places are not enough.
- The fraction a project rounds its display to is 1/64 in for now. A coarser choice (1/16, 1/32) can be added as a setting without changing stored lengths.
- `3-1/2` costs the user one retype, once, in exchange for never silently reading 3 1/2 as 2 1/2.

## Settled while building it (2026-12-26)

The module was built to this record, and these points, which the record left open, were decided in the build. They are held by tests in `crates/kerf-core/src/units/`.

- **Three limits keep a field from being a way to stall the app:** text over 200 characters, a number of more than 24 digits, and brackets more than 16 deep are each refused with their own message.
- **Units are read in capitals as well:** `724 MM`, `2 IN`.
- **A fraction written with no spaces is one number.** `3 / 1/2` is 6. That is what lets `28 1/2` and `1/2"` read as people write them.
- **Nothing is divided by a length**, a plain number included: `6 / 2 in` is refused, as is a length times a length.
- **After feet, the inch mark may be left off:** `2' 4` is 2 ft 4 in. The hyphen joins feet and inches only straight after the `'` mark.
- **Refused, with a message that says why:** a unit after a bracket, a leading `+`, `x` for times, and the typographic marks ′ ″ ’ ”.
- **Messages show the user's text between curved quotation marks**, so that an inch mark inside it needs no escaping.
- **After a whole number, a fraction of one or more is refused** (added after the code review of milestone 1). `1 3/2` was read as 2 1/2 in. Nobody writes a size that way on purpose, so it is almost always a slip at the keyboard, and the field would have taken it without a word. The message says how to type that amount if it was meant: `2 1/2`, or `1 + 3/2`, each with the unit that was typed. A fraction that stands alone is still read, so `11/2` is 5 1/2 and `5/4` is 1 1/4, and so is one in a sum with its sign written.
