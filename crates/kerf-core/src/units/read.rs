// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reading what the user types into a length field (ADR 0011).
//!
//! # What can be typed
//!
//! - **A number**: `28`, `28.5`, `.5`, a fraction `1/2` or `5/4`, or a
//!   whole number, a space and a fraction, `28 1/2`. A fraction written
//!   with no spaces is one number: `3 / 1/2` is three divided by a half,
//!   and `1/2"` is half an inch. The fraction after a whole number is less
//!   than one: `1 3/2` is refused as a slip, with how to write 2 1/2 if
//!   that was meant.
//! - **A unit after a number**, with or without a space: `in`, `inch`,
//!   `inches` or `"`; `ft`, `foot`, `feet` or `'`; `mm`, `cm` or `m`, in
//!   capitals or small letters. A number with no unit is in the project's
//!   units.
//! - **Feet and then inches** as one length: `2' 4 1/2"`, `2'4"`,
//!   `2 ft 4 1/2 in`, and with the inch mark left off, `2' 4`. A hyphen
//!   straight after the foot mark only keeps the two apart: `2'-4 1/2"`.
//! - **Arithmetic**: `+`, `-`, `*`, `/` and round brackets, with `*` and
//!   `/` worked out first. A length may be multiplied or divided by a plain
//!   number. A plain number added to a length is in the project's units:
//!   `10 + 5mm` in an inch project is 10 in and 5 mm.
//! - **A minus sign** before a number or a bracket: `-5`, `-(1 + 2)`.
//! - **A `~` in front**, which `show` writes before a rounded length, is
//!   passed over.
//!
//! # The hyphen
//!
//! Lumber is written `3-1/2` and `2'-4 1/2"`. Read as arithmetic those are
//! 2 1/2 in and 19 1/2 in, so a hyphen after a number is a minus only with
//! a space on both sides. Straight after a foot mark it is a separator.
//! Anywhere else it is refused, and between a whole number and a fraction
//! the message shows both readings.
//!
//! # The answer
//!
//! The arithmetic is done in exact fractions and rounded once, to the
//! nearest nanometre with a half going away from zero, only if the answer
//! falls between two. [`Read::exact`] says whether that happened. The value
//! is kept and the text is not: Kerf has no stored formulas.

use super::Units;
use super::error::{EntryError, MAX_CHARS, MAX_DEPTH};
use super::lex::{Lexeme, Token, Unit, lexemes};
use super::ratio::Ratio;
use crate::Length;

/// What a length field held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Read {
    /// The length, to the nearest nanometre.
    pub length: Length,
    /// False if what was typed falls between two nanometres, as `100/3` in
    /// inches does, and `length` is the nearer one.
    pub exact: bool,
}

/// Reads a length field. `units` are the project's, for a number typed with
/// no unit. The module's own text says what can be typed.
///
/// # Errors
///
/// An [`EntryError`] whose message says what is wrong with the text, in
/// words for the person who typed it. No text makes this panic.
pub fn read(text: &str, units: Units) -> Result<Read, EntryError> {
    let entered = text.trim();
    if entered.chars().nth(MAX_CHARS).is_some() {
        return Err(EntryError::TooLong);
    }
    let body = entered.strip_prefix('~').unwrap_or(entered);
    let lexemes = lexemes(body, entered)?;
    if lexemes.is_empty() {
        return Err(EntryError::Empty);
    }
    let mut reader = Reader {
        entered,
        body,
        lexemes,
        next: 0,
        plain: match units {
            Units::FractionalInches | Units::DecimalInches => Unit::Inch,
            Units::Millimetres => Unit::Millimetre,
        },
        depth: 0,
        lone_whole: None,
    };
    let value = reader.sum()?;
    reader.end()?;
    let nanometres = reader.as_length(value)?;
    let (nearest, exact) = nanometres.rounded().ok_or_else(|| reader.overflow())?;
    let nm = i64::try_from(nearest).map_err(|_| EntryError::TooLarge(entered.to_owned()))?;
    Ok(Read {
        length: Length::from_nm(nm),
        exact,
    })
}

/// A value on the way to the answer.
#[derive(Debug, Clone, Copy)]
enum Value {
    /// A number with no unit. It becomes a length in the project's units
    /// when it is added to a length, or if it is the answer.
    Number(Ratio),
    /// A length, in nanometres.
    Length(Ratio),
}

/// The largest number that divides both. Neither is nothing where this is
/// used: `one` is what is left of a division by `other`.
const fn greatest_common_divisor(mut one: u128, mut other: u128) -> u128 {
    while other != 0 {
        (one, other) = (other, one % other);
    }
    one
}

/// Whether a token starts a number.
const fn is_number(token: Token<'_>) -> bool {
    matches!(token, Token::Whole(_) | Token::Decimal { .. })
}

/// Works through the pieces of the text from left to right, working the
/// value out as it goes.
struct Reader<'a> {
    /// What was typed, for a message.
    entered: &'a str,
    /// What is read: `entered` less a leading `~`.
    body: &'a str,
    /// The pieces of `body`.
    lexemes: Vec<Lexeme<'a>>,
    /// The index of the piece to read next.
    next: usize,
    /// The unit of a number typed with none: the project's.
    plain: Unit,
    /// How many brackets are open.
    depth: usize,
    /// The index just past the last number that was a whole number and
    /// nothing else: no point, no fraction. A hyphen at this index stands
    /// straight after it, which is how `3-1/2` is told from `3.5-1/2`.
    lone_whole: Option<usize>,
}

impl<'a> Reader<'a> {
    /// The piece `by` places on from the next one.
    fn ahead(&self, by: usize) -> Option<Lexeme<'a>> {
        self.lexemes.get(self.next.checked_add(by)?).copied()
    }

    /// The next piece.
    fn peek(&self) -> Option<Lexeme<'a>> {
        self.ahead(0)
    }

    /// The next piece's token.
    fn token(&self) -> Option<Token<'a>> {
        self.peek().map(|lexeme| lexeme.token)
    }

    /// What was typed, to go in an error.
    fn text(&self) -> String {
        self.entered.to_owned()
    }

    /// The error for a step that does not fit the arithmetic.
    fn overflow(&self) -> EntryError {
        EntryError::ArithmeticOverflow(self.text())
    }

    /// The error for anything but a number where a number has to stand.
    fn no_number(&self) -> EntryError {
        match self.peek() {
            Some(lexeme) => EntryError::ExpectedNumber {
                text: self.text(),
                found: lexeme.source.to_owned(),
            },
            None => EntryError::EndsEarly(self.text()),
        }
    }

    /// The error for text that follows a whole length, from `from` on.
    fn left_over(&self, from: Lexeme<'a>) -> EntryError {
        EntryError::LeftOver {
            text: self.text(),
            rest: self.body.get(from.start..).unwrap_or_default().to_owned(),
        }
    }

    /// Checks that nothing follows the length.
    fn end(&self) -> Result<(), EntryError> {
        match self.peek() {
            None => Ok(()),
            Some(lexeme) if lexeme.token == Token::Close => {
                Err(EntryError::UnopenedBracket(self.text()))
            }
            Some(lexeme) => Err(self.left_over(lexeme)),
        }
    }

    /// Products added and subtracted, from left to right.
    fn sum(&mut self) -> Result<Value, EntryError> {
        let mut total = self.product()?;
        loop {
            match self.token() {
                Some(Token::Plus) => {
                    self.next += 1;
                    let right = self.product()?;
                    total = self.add(total, right)?;
                }
                Some(Token::Hyphen) => {
                    self.check_minus()?;
                    self.next += 1;
                    let right = self.product()?;
                    let right = self.negate(right)?;
                    total = self.add(total, right)?;
                }
                _ => return Ok(total),
            }
        }
    }

    /// Values multiplied and divided, from left to right.
    fn product(&mut self) -> Result<Value, EntryError> {
        let mut total = self.signed()?;
        loop {
            match self.token() {
                Some(Token::Times) => {
                    self.next += 1;
                    let right = self.signed()?;
                    total = self.multiply(total, right)?;
                }
                Some(Token::Stroke) => {
                    self.next += 1;
                    let right = self.signed()?;
                    total = self.divide(total, right)?;
                }
                _ => return Ok(total),
            }
        }
    }

    /// A value, with a minus sign before it or without. Positions and
    /// distances can be below zero.
    fn signed(&mut self) -> Result<Value, EntryError> {
        if self.token() == Some(Token::Hyphen) {
            self.next += 1;
            let value = self.operand()?;
            self.negate(value)
        } else {
            self.operand()
        }
    }

    /// A bracketed sum, or a number with its unit.
    fn operand(&mut self) -> Result<Value, EntryError> {
        match self.token() {
            Some(Token::Open) => {
                if self.depth == MAX_DEPTH {
                    return Err(EntryError::TooDeep(self.text()));
                }
                self.depth += 1;
                self.next += 1;
                let inside = self.sum()?;
                match self.peek() {
                    Some(closing) if closing.token == Token::Close => {
                        self.depth -= 1;
                        self.next += 1;
                        Ok(inside)
                    }
                    Some(other) => Err(self.left_over(other)),
                    None => Err(EntryError::UnclosedBracket(self.text())),
                }
            }
            Some(token) if is_number(token) => self.quantity(),
            _ => Err(self.no_number()),
        }
    }

    /// A number, with its unit if one follows, and with the inches that
    /// follow feet.
    fn quantity(&mut self) -> Result<Value, EntryError> {
        let number = self.number("")?;
        let Some(Lexeme {
            token: Token::Unit(unit),
            source,
            ..
        }) = self.peek()
        else {
            return Ok(Value::Number(number));
        };
        self.next += 1;
        let mut length = self.in_unit(number, unit)?;
        if unit == Unit::Foot
            && let Some(inches) = self.inches_after_feet(source == "'")?
        {
            length = length.plus(inches).ok_or_else(|| self.overflow())?;
        }
        Ok(Value::Length(length))
    }

    /// The inches that belong to the feet just read, in nanometres, if the
    /// text goes on as feet and inches do: `2' 4 1/2"`, `2'4"`, `2' 4`.
    /// `after_mark` says the feet were written with the mark `'` and not a
    /// word; only then may a hyphen stand between the two (ADR 0011).
    fn inches_after_feet(&mut self, after_mark: bool) -> Result<Option<Ratio>, EntryError> {
        let before = (self.next, self.lone_whole);
        if after_mark
            && let (Some(hyphen), Some(after)) = (self.peek(), self.ahead(1))
            && hyphen.token == Token::Hyphen
            && !hyphen.spaced
            && !after.spaced
            && is_number(after.token)
        {
            self.next += 1;
        }
        if !self.token().is_some_and(is_number) {
            // Nothing was passed over: a hyphen is passed only when a
            // number follows it.
            return Ok(None);
        }
        // With no unit after them these are inches all the same, whatever
        // the project's units.
        let inches = self.number("\"")?;
        match self.token() {
            Some(Token::Unit(Unit::Inch)) => self.next += 1,
            Some(Token::Unit(_)) => {
                // `2' 4mm` is not feet and inches. Go back, so that the
                // text is read as if this had not been tried and the fault
                // is reported where it stands.
                (self.next, self.lone_whole) = before;
                return Ok(None);
            }
            _ => {}
        }
        self.in_unit(inches, Unit::Inch).map(Some)
    }

    /// A number: digits, a decimal, a fraction, or a whole number and a
    /// fraction of less than one.
    ///
    /// `bare` is the unit this number is in if none is typed after it,
    /// where that is not the project's: the inch mark for the inches after
    /// feet, and nothing otherwise. It is only used to say what to type.
    fn number(&mut self, bare: &str) -> Result<Ratio, EntryError> {
        match self.token() {
            Some(Token::Decimal { whole, places }) => {
                self.next += 1;
                Ratio::from_decimal(whole, places).ok_or_else(|| self.overflow())
            }
            Some(Token::Whole(digits)) => {
                if let Some(fraction) = self.fraction()? {
                    return Ok(fraction);
                }
                self.next += 1;
                let whole = Ratio::from_decimal(digits, "").ok_or_else(|| self.overflow())?;
                // `28 1/2`: the space is what makes it one number.
                if self.peek().is_some_and(|lexeme| lexeme.spaced) {
                    if let Some(slip) = self.fraction_of_one_or_more(digits, bare) {
                        return Err(slip);
                    }
                    if let Some(fraction) = self.fraction()? {
                        return whole.plus(fraction).ok_or_else(|| self.overflow());
                    }
                }
                self.lone_whole = Some(self.next);
                Ok(whole)
            }
            _ => Err(self.no_number()),
        }
    }

    /// The refusal for a fraction of one or more that starts at the next
    /// piece, straight after the whole number `whole`: `1 3/2`. `None` if
    /// no fraction starts there, if it is less than one, or if it is over
    /// nothing, which is refused for that.
    ///
    /// Read as it stands, `1 3/2` is 2 1/2. Nobody writes that on purpose,
    /// and a size that is an inch out is wood lost, so it is taken for a
    /// slip. The message gives the amount in the two ways it can be typed:
    /// as it is usually written, a whole number and a fraction of less than
    /// one in lowest terms, and as a sum. A unit typed after the two goes
    /// with each number in what is offered, since a number with no unit in
    /// a sum is in the project's units.
    fn fraction_of_one_or_more(&self, whole: &str, bare: &str) -> Option<EntryError> {
        let (above, below) = self.fraction_ahead(0)?;
        // No number has more digits than fit here (`MAX_DIGITS`).
        let (wholes, over, under) = (
            whole.parse::<u128>().ok()?,
            above.parse::<u128>().ok()?,
            below.parse::<u128>().ok()?,
        );
        if under == 0 || over < under {
            return None;
        }
        // 3/2 is 1 and 1/2: the ones join the whole number, and what is
        // left is brought to lowest terms.
        let wholes = wholes.checked_add(over / under)?;
        let left = over % under;
        let amount = if left == 0 {
            wholes.to_string()
        } else {
            let shared = greatest_common_divisor(left, under);
            format!("{wholes} {}/{}", left / shared, under / shared)
        };
        let unit = match self.ahead(3) {
            Some(Lexeme {
                token: Token::Unit(_),
                source,
                spaced,
                ..
            }) => format!("{}{source}", if spaced { " " } else { "" }),
            _ => bare.to_owned(),
        };
        let fraction = format!("{above}/{below}");
        Some(EntryError::FractionOfOneOrMore {
            text: self.text(),
            usual: format!("{amount}{unit}"),
            sum: format!("{whole}{unit} + {fraction}{unit}"),
            whole: whole.to_owned(),
            fraction,
        })
    }

    /// The fraction that starts at the next piece, if one does, read and
    /// passed over.
    fn fraction(&mut self) -> Result<Option<Ratio>, EntryError> {
        let Some((above, below)) = self.fraction_ahead(0) else {
            return Ok(None);
        };
        self.next += 3;
        let above = Ratio::from_decimal(above, "").ok_or_else(|| self.overflow())?;
        let below = Ratio::from_decimal(below, "").ok_or_else(|| self.overflow())?;
        if below.is_zero() {
            return Err(EntryError::DivisionByZero(self.text()));
        }
        above
            .divided_by(below)
            .map(Some)
            .ok_or_else(|| self.overflow())
    }

    /// The digits above and below the stroke of a fraction that starts `by`
    /// pieces on: a whole number, a stroke and a whole number with no space
    /// between them.
    fn fraction_ahead(&self, by: usize) -> Option<(&'a str, &'a str)> {
        let first = self.ahead(by)?;
        let stroke = self.ahead(by.checked_add(1)?)?;
        let last = self.ahead(by.checked_add(2)?)?;
        match (first.token, stroke.token, last.token) {
            (Token::Whole(above), Token::Stroke, Token::Whole(below))
                if !stroke.spaced && !last.spaced =>
            {
                Some((above, below))
            }
            _ => None,
        }
    }

    /// Decides whether the hyphen that is the next piece, coming after a
    /// value, is a minus. It is one only with a space on both sides.
    fn check_minus(&self) -> Result<(), EntryError> {
        let spaced_before = self.peek().is_some_and(|hyphen| hyphen.spaced);
        // At the end of the text there is nothing after it to touch; the
        // missing number is reported instead.
        let spaced_after = self.ahead(1).is_none_or(|after| after.spaced);
        if spaced_before && spaced_after {
            return Ok(());
        }
        // `3-1/2`: three and a half as lumber is written, or three less a
        // half. Show both.
        if !spaced_before
            && !spaced_after
            && self.lone_whole == Some(self.next)
            && let Some(whole) = self
                .next
                .checked_sub(1)
                .and_then(|before| self.lexemes.get(before))
            && let Some((above, below)) = self.fraction_ahead(1)
        {
            return Err(EntryError::AmbiguousHyphen {
                text: self.text(),
                whole: whole.source.to_owned(),
                fraction: format!("{above}/{below}"),
            });
        }
        Err(EntryError::MinusNeedsSpaces(self.text()))
    }

    /// `number` of `unit`, in nanometres.
    fn in_unit(&self, number: Ratio, unit: Unit) -> Result<Ratio, EntryError> {
        number
            .times(Ratio::whole(unit.nanometres()))
            .ok_or_else(|| self.overflow())
    }

    /// `value` as a length in nanometres: a plain number is in the
    /// project's units.
    fn as_length(&self, value: Value) -> Result<Ratio, EntryError> {
        match value {
            Value::Length(length) => Ok(length),
            Value::Number(number) => self.in_unit(number, self.plain),
        }
    }

    /// The sum. Two plain numbers stay a plain number; anything added to a
    /// length is a length.
    fn add(&self, left: Value, right: Value) -> Result<Value, EntryError> {
        let sum = match (left, right) {
            (Value::Number(left), Value::Number(right)) => left.plus(right).map(Value::Number),
            _ => self
                .as_length(left)?
                .plus(self.as_length(right)?)
                .map(Value::Length),
        };
        sum.ok_or_else(|| self.overflow())
    }

    /// The same value the other way.
    fn negate(&self, value: Value) -> Result<Value, EntryError> {
        let negated = match value {
            Value::Number(number) => number.negated().map(Value::Number),
            Value::Length(length) => length.negated().map(Value::Length),
        };
        negated.ok_or_else(|| self.overflow())
    }

    /// The product. A length times a plain number is a length. Two lengths
    /// make an area, which no length field holds.
    fn multiply(&self, left: Value, right: Value) -> Result<Value, EntryError> {
        let product = match (left, right) {
            (Value::Number(left), Value::Number(right)) => left.times(right).map(Value::Number),
            (Value::Number(number), Value::Length(length))
            | (Value::Length(length), Value::Number(number)) => {
                length.times(number).map(Value::Length)
            }
            (Value::Length(_), Value::Length(_)) => {
                return Err(EntryError::LengthTimesLength(self.text()));
            }
        };
        product.ok_or_else(|| self.overflow())
    }

    /// `left` divided by `right`, which has to be a plain number.
    fn divide(&self, left: Value, right: Value) -> Result<Value, EntryError> {
        let Value::Number(divisor) = right else {
            return Err(EntryError::DividedByLength(self.text()));
        };
        if divisor.is_zero() {
            return Err(EntryError::DivisionByZero(self.text()));
        }
        let quotient = match left {
            Value::Number(number) => number.divided_by(divisor).map(Value::Number),
            Value::Length(length) => length.divided_by(divisor).map(Value::Length),
        };
        quotient.ok_or_else(|| self.overflow())
    }
}

#[cfg(test)]
mod tests;
