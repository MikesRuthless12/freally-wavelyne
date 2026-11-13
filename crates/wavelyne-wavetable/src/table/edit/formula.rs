//! ⛔⛔ **A formula: a pure math expression filling a frame or the whole table** (TASK-663).
//!
//! ⛔ **Never a patching or scripting language.** An expression of numbers, `+ − × ÷ ^`,
//! parentheses, a few functions and five variables — no assignment, no loop, no condition, no
//! call out, nothing that remembers between samples. It is read once ([`Formula::parse`]) into a
//! short program and run per sample off the audio thread ([`fill`]).
//!
//! ## The language
//!
//! - **Numbers** `2`, `0.5`, `.5`, `1e-3`; the constants `pi` and `e`.
//! - **Operators** `+`, `-` (or `−`), `*` (or `×`), `/` (or `÷`), `^` (power, right to left:
//!   `2^3^2` is `2^9`; `-x^2` is `-(x^2)`), and parentheses.
//! - **Functions** `sin cos tan abs sign floor exp log sqrt` of one argument, `min max pow` of
//!   two. `log` is the natural logarithm; `sign` is −1, 0 or 1.
//! - **Variables**:
//!   - `x` — the phase through the frame, `0` at its first sample up to (not reaching) `1`;
//!   - `t` — the frame's position in the table, `0` for the first frame and `1` for the last;
//!   - `h` — the harmonic's number, `1, 2, 3 …` (the harmonic domain only);
//!   - `w` — what is there now: the frame's sample at `x`, or harmonic `h`'s magnitude — so a
//!     formula can reshape the table it is run on (`w^3`, `w * (1 - t)`).
//! - **Two domains** ([`Domain`]): in **samples** the formula is each sample's value; in
//!   **harmonics** it is each harmonic's amplitude (a sine at phase zero; negative inverts it), and
//!   the frame is made from them, band-limited by construction.
//!
//! ## ⛔ Bounded, and refused when it cannot be read
//!
//! - **Refused** ([`FormulaError`]): more than [`MAX_TEXT`] bytes; more than [`MAX_DEPTH`]
//!   levels of nesting (parentheses, calls, signs or powers inside each other); more than
//!   [`MAX_NODES`] steps; a number too large to hold (`1e999`); anything it does not know, with
//!   where it is.
//! - **Bounded** when it runs: a value that is not a number (a division by zero, `log(0)`, a
//!   power past every float — `pow(10, 1e300)`) is silence at that sample, and a table that comes
//!   out louder than full scale is brought down to it as a whole ([`fill`]). The work is at most
//!   [`MAX_NODES`] steps a sample, so a whole table is bounded too.

use super::spectrum::{self, Bins, PARTIALS};
use super::{EditError, Frames, Target};
use crate::table::build::Fourier;
use crate::table::FRAME;

/// ⛔ The longest formula read, in bytes.
pub const MAX_TEXT: usize = 1_000;

/// ⛔ The deepest nesting read: parentheses, calls, signs and powers inside one another.
pub const MAX_DEPTH: usize = 32;

/// ⛔ The most steps a formula compiles to.
pub const MAX_NODES: usize = 256;

/// ⛔ What a formula's value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Domain {
    /// Each sample's value.
    #[default]
    Samples,
    /// Each harmonic's amplitude.
    Harmonics,
}

impl Domain {
    /// Both, in the menu's order.
    pub const ALL: [Self; 2] = [Self::Samples, Self::Harmonics];
}

/// ⛔ Why a formula was refused, and where (a byte offset into its text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormulaError {
    /// Nothing to read.
    Empty,
    /// Longer than [`MAX_TEXT`].
    TooLong,
    /// Nested deeper than [`MAX_DEPTH`].
    TooDeep {
        /// Where.
        at: usize,
    },
    /// More than [`MAX_NODES`] steps.
    TooComplex,
    /// A character or a token that does not belong there.
    Unexpected {
        /// Where.
        at: usize,
    },
    /// A name that is neither a variable, a constant nor a function.
    UnknownName {
        /// Where.
        at: usize,
    },
    /// A function given the wrong number of arguments.
    Arguments {
        /// Where.
        at: usize,
        /// How many it takes.
        wanted: u8,
    },
    /// A number too large to hold.
    NumberOutOfRange {
        /// Where.
        at: usize,
    },
    /// A variable this domain does not have (`h` among samples, `x` among harmonics).
    NotInThisDomain {
        /// Where.
        at: usize,
    },
    /// An opening parenthesis never closed.
    Unclosed {
        /// Where it opened.
        at: usize,
    },
}

impl FormulaError {
    /// ⛔ A stable key for the face to say it in words (`wavetableEditor.formula.<key>`).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "tooLong",
            Self::TooDeep { .. } => "tooDeep",
            Self::TooComplex => "tooComplex",
            Self::Unexpected { .. } => "unexpected",
            Self::UnknownName { .. } => "unknownName",
            Self::Arguments { .. } => "arguments",
            Self::NumberOutOfRange { .. } => "numberOutOfRange",
            Self::NotInThisDomain { .. } => "notInThisDomain",
            Self::Unclosed { .. } => "unclosed",
        }
    }

    /// Where in the text, when it is one place.
    #[must_use]
    pub const fn at(self) -> Option<usize> {
        match self {
            Self::Empty | Self::TooLong | Self::TooComplex => None,
            Self::TooDeep { at }
            | Self::Unexpected { at }
            | Self::UnknownName { at }
            | Self::Arguments { at, .. }
            | Self::NumberOutOfRange { at }
            | Self::NotInThisDomain { at }
            | Self::Unclosed { at } => Some(at),
        }
    }
}

/// A variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Var {
    /// The phase.
    X,
    /// The frame's position.
    T,
    /// The harmonic's number.
    H,
    /// What is there now.
    W,
}

/// A function of one argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fn1 {
    Sin,
    Cos,
    Tan,
    Abs,
    Sign,
    Floor,
    Exp,
    Log,
    Sqrt,
}

/// A function of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fn2 {
    Min,
    Max,
    Pow,
}

/// One step of the compiled program (a stack machine).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Number(f64),
    Var(Var),
    Neg,
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Call1(Fn1),
    Call2(Fn2),
}

/// ⛔ The values a formula is run with.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inputs {
    /// The phase through the frame, `0 ..< 1`.
    pub x: f64,
    /// The frame's position in the table, `0 ..= 1`.
    pub t: f64,
    /// The harmonic's number.
    pub h: f64,
    /// What is there now.
    pub w: f64,
}

/// ⛔⛔ **A formula, read** — ready to run.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    /// The program.
    ops: Vec<Op>,
    /// What its value is.
    domain: Domain,
    /// The deepest the stack goes.
    stack: usize,
    /// Whether it reads `w` (so a fill measures what is there only when it is asked).
    reads_now: bool,
}

/// A token: what it is, and where it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Token<'a> {
    Number(f64),
    Name(&'a str),
    Symbol(char),
    End,
}

/// The tokens of a formula's text.
fn tokens(text: &str) -> Result<Vec<(Token<'_>, usize)>, FormulaError> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some(&(at, c)) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let mut end = at;
            let mut seen_exponent = false;
            let mut previous = ' ';
            while let Some(&(here, d)) = chars.peek() {
                let sign_of_exponent =
                    (d == '+' || d == '-') && (previous == 'e' || previous == 'E');
                if d.is_ascii_digit() || d == '.' || sign_of_exponent {
                    end = here + d.len_utf8();
                } else if (d == 'e' || d == 'E') && !seen_exponent {
                    seen_exponent = true;
                    end = here + d.len_utf8();
                } else {
                    break;
                }
                previous = d;
                chars.next();
            }
            let number: f64 = text[at..end]
                .parse()
                .map_err(|_| FormulaError::Unexpected { at })?;
            if !number.is_finite() {
                return Err(FormulaError::NumberOutOfRange { at });
            }
            out.push((Token::Number(number), at));
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let mut end = at;
            while let Some(&(here, d)) = chars.peek() {
                if d.is_ascii_alphanumeric() || d == '_' {
                    end = here + d.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            out.push((Token::Name(&text[at..end]), at));
            continue;
        }
        let symbol = match c {
            '+' | '-' | '*' | '/' | '^' | '(' | ')' | ',' => c,
            '\u{2212}' => '-',
            '\u{00D7}' | '\u{22C5}' | '\u{00B7}' => '*',
            '\u{00F7}' => '/',
            _ => return Err(FormulaError::Unexpected { at }),
        };
        out.push((Token::Symbol(symbol), at));
        chars.next();
    }
    out.push((Token::End, text.len()));
    Ok(out)
}

/// The recursive-descent reader.
struct Parser<'a> {
    tokens: Vec<(Token<'a>, usize)>,
    next: usize,
    ops: Vec<Op>,
    domain: Domain,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> (Token<'a>, usize) {
        self.tokens
            .get(self.next)
            .copied()
            .unwrap_or((Token::End, 0))
    }

    fn advance(&mut self) -> (Token<'a>, usize) {
        let token = self.peek();
        self.next += 1;
        token
    }

    fn emit(&mut self, op: Op) -> Result<(), FormulaError> {
        if self.ops.len() >= MAX_NODES {
            return Err(FormulaError::TooComplex);
        }
        self.ops.push(op);
        Ok(())
    }

    /// `sum := product (('+' | '-') product)*`
    fn sum(&mut self, depth: usize) -> Result<(), FormulaError> {
        self.product(depth)?;
        loop {
            match self.peek().0 {
                Token::Symbol('+') => {
                    self.advance();
                    self.product(depth)?;
                    self.emit(Op::Add)?;
                }
                Token::Symbol('-') => {
                    self.advance();
                    self.product(depth)?;
                    self.emit(Op::Sub)?;
                }
                _ => return Ok(()),
            }
        }
    }

    /// `product := unary (('*' | '/') unary)*`
    fn product(&mut self, depth: usize) -> Result<(), FormulaError> {
        self.unary(depth)?;
        loop {
            match self.peek().0 {
                Token::Symbol('*') => {
                    self.advance();
                    self.unary(depth)?;
                    self.emit(Op::Mul)?;
                }
                Token::Symbol('/') => {
                    self.advance();
                    self.unary(depth)?;
                    self.emit(Op::Div)?;
                }
                _ => return Ok(()),
            }
        }
    }

    /// `unary := ('-' | '+') unary | power` — each sign one level deeper.
    fn unary(&mut self, depth: usize) -> Result<(), FormulaError> {
        let (token, at) = self.peek();
        match token {
            Token::Symbol('-') => {
                self.advance();
                self.deeper(depth, at)?;
                self.unary(depth + 1)?;
                self.emit(Op::Neg)
            }
            Token::Symbol('+') => {
                self.advance();
                self.deeper(depth, at)?;
                self.unary(depth + 1)
            }
            _ => self.power(depth),
        }
    }

    /// `power := atom ('^' unary)?` — right to left, the exponent one level deeper.
    fn power(&mut self, depth: usize) -> Result<(), FormulaError> {
        self.atom(depth)?;
        let (token, at) = self.peek();
        if token == Token::Symbol('^') {
            self.advance();
            self.deeper(depth, at)?;
            self.unary(depth + 1)?;
            self.emit(Op::Pow)?;
        }
        Ok(())
    }

    /// ⛔ Refuse one more level past [`MAX_DEPTH`].
    fn deeper(&self, depth: usize, at: usize) -> Result<(), FormulaError> {
        if depth + 1 > MAX_DEPTH {
            Err(FormulaError::TooDeep { at })
        } else {
            Ok(())
        }
    }

    /// `atom := number | name | name '(' args ')' | '(' sum ')'`
    fn atom(&mut self, depth: usize) -> Result<(), FormulaError> {
        let (token, at) = self.advance();
        match token {
            Token::Number(value) => self.emit(Op::Number(value)),
            Token::Symbol('(') => {
                self.deeper(depth, at)?;
                self.sum(depth + 1)?;
                match self.advance().0 {
                    Token::Symbol(')') => Ok(()),
                    Token::End => Err(FormulaError::Unclosed { at }),
                    _ => Err(FormulaError::Unexpected {
                        at: self.tokens.get(self.next - 1).map_or(at, |(_, at)| *at),
                    }),
                }
            }
            Token::Name(name) => {
                if self.peek().0 == Token::Symbol('(') {
                    self.call(name, at, depth)
                } else {
                    self.name(name, at)
                }
            }
            Token::End | Token::Symbol(_) => Err(FormulaError::Unexpected { at }),
        }
    }

    /// A variable or a constant.
    fn name(&mut self, name: &str, at: usize) -> Result<(), FormulaError> {
        let op = match name.to_ascii_lowercase().as_str() {
            "pi" => Op::Number(core::f64::consts::PI),
            "e" => Op::Number(core::f64::consts::E),
            "x" if self.domain == Domain::Samples => Op::Var(Var::X),
            "h" if self.domain == Domain::Harmonics => Op::Var(Var::H),
            "x" | "h" => return Err(FormulaError::NotInThisDomain { at }),
            "t" => Op::Var(Var::T),
            "w" => Op::Var(Var::W),
            _ => return Err(FormulaError::UnknownName { at }),
        };
        self.emit(op)
    }

    /// A function call: `name ( sum (, sum)* )`.
    fn call(&mut self, name: &str, at: usize, depth: usize) -> Result<(), FormulaError> {
        let lower = name.to_ascii_lowercase();
        let one = match lower.as_str() {
            "sin" => Some(Fn1::Sin),
            "cos" => Some(Fn1::Cos),
            "tan" => Some(Fn1::Tan),
            "abs" => Some(Fn1::Abs),
            "sign" => Some(Fn1::Sign),
            "floor" => Some(Fn1::Floor),
            "exp" => Some(Fn1::Exp),
            "log" => Some(Fn1::Log),
            "sqrt" => Some(Fn1::Sqrt),
            _ => None,
        };
        let two = match lower.as_str() {
            "min" => Some(Fn2::Min),
            "max" => Some(Fn2::Max),
            "pow" => Some(Fn2::Pow),
            _ => None,
        };
        if one.is_none() && two.is_none() {
            return Err(FormulaError::UnknownName { at });
        }
        self.deeper(depth, at)?;
        // The '('.
        let (_, open) = self.advance();
        let mut count: u8 = 0;
        if self.peek().0 != Token::Symbol(')') {
            loop {
                self.sum(depth + 1)?;
                count = count.saturating_add(1);
                match self.peek().0 {
                    Token::Symbol(',') => {
                        self.advance();
                    }
                    _ => break,
                }
            }
        }
        match self.advance().0 {
            Token::Symbol(')') => {}
            Token::End => return Err(FormulaError::Unclosed { at: open }),
            _ => {
                return Err(FormulaError::Unexpected {
                    at: self.tokens.get(self.next - 1).map_or(at, |(_, at)| *at),
                })
            }
        }
        match (one, two) {
            (Some(function), _) if count == 1 => self.emit(Op::Call1(function)),
            (Some(_), _) => Err(FormulaError::Arguments { at, wanted: 1 }),
            (None, Some(function)) if count == 2 => self.emit(Op::Call2(function)),
            _ => Err(FormulaError::Arguments { at, wanted: 2 }),
        }
    }
}

impl Formula {
    /// ⛔⛔ **Read a formula, or refuse it** — see the module header for the language and its
    /// bounds.
    ///
    /// # Errors
    ///
    /// [`FormulaError`]: what it could not read, and where.
    pub fn parse(text: &str, domain: Domain) -> Result<Self, FormulaError> {
        if text.len() > MAX_TEXT {
            return Err(FormulaError::TooLong);
        }
        if text.trim().is_empty() {
            return Err(FormulaError::Empty);
        }
        let mut parser = Parser {
            tokens: tokens(text)?,
            next: 0,
            ops: Vec::new(),
            domain,
        };
        parser.sum(0)?;
        let (token, at) = parser.peek();
        if token != Token::End {
            return Err(FormulaError::Unexpected { at });
        }
        // The stack's depth, and a check that every step has what it takes.
        let mut depth = 0_usize;
        let mut deepest = 0_usize;
        for op in &parser.ops {
            match op {
                Op::Number(_) | Op::Var(_) => depth += 1,
                Op::Neg | Op::Call1(_) => {}
                Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Pow | Op::Call2(_) => {
                    depth = depth.saturating_sub(1);
                }
            }
            deepest = deepest.max(depth);
        }
        let reads_now = parser.ops.contains(&Op::Var(Var::W));
        Ok(Self {
            ops: parser.ops,
            domain,
            stack: deepest,
            reads_now,
        })
    }

    /// What its value is.
    #[must_use]
    pub const fn domain(&self) -> Domain {
        self.domain
    }

    /// How many steps it runs a sample.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.ops.len()
    }

    /// ⛔ **Its value at `inputs`** — silence where it is not a number. `stack` is reused
    /// between calls (a fill makes it once).
    pub fn evaluate(&self, inputs: Inputs, stack: &mut Vec<f64>) -> f64 {
        stack.clear();
        for op in &self.ops {
            let value = match *op {
                Op::Number(value) => value,
                Op::Var(Var::X) => inputs.x,
                Op::Var(Var::T) => inputs.t,
                Op::Var(Var::H) => inputs.h,
                Op::Var(Var::W) => inputs.w,
                Op::Neg => -stack.pop().unwrap_or(0.0),
                Op::Call1(function) => {
                    let a = stack.pop().unwrap_or(0.0);
                    match function {
                        Fn1::Sin => a.sin(),
                        Fn1::Cos => a.cos(),
                        Fn1::Tan => a.tan(),
                        Fn1::Abs => a.abs(),
                        Fn1::Sign => {
                            if a > 0.0 {
                                1.0
                            } else if a < 0.0 {
                                -1.0
                            } else {
                                0.0
                            }
                        }
                        Fn1::Floor => a.floor(),
                        Fn1::Exp => a.exp(),
                        Fn1::Log => a.ln(),
                        Fn1::Sqrt => a.sqrt(),
                    }
                }
                Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Pow | Op::Call2(_) => {
                    let b = stack.pop().unwrap_or(0.0);
                    let a = stack.pop().unwrap_or(0.0);
                    match *op {
                        Op::Add => a + b,
                        Op::Sub => a - b,
                        Op::Mul => a * b,
                        Op::Div => a / b,
                        Op::Pow | Op::Call2(Fn2::Pow) => a.powf(b),
                        Op::Call2(Fn2::Min) => a.min(b),
                        Op::Call2(Fn2::Max) => a.max(b),
                        _ => 0.0,
                    }
                }
            };
            stack.push(value);
        }
        let value = stack.pop().unwrap_or(0.0);
        if value.is_finite() {
            value
        } else {
            0.0
        }
    }
}

/// ⛔⛔ **Fill frames from a formula** — one frame or the whole table, each written as a
/// keyframe. ⚠ Bounded: a table that comes out louder than full scale is brought down to it,
/// every frame filled by the same factor (their balance kept); one that does not is left as the
/// formula made it, to the bit.
///
/// # Errors
///
/// [`EditError::NoSuchFrame`] for a frame past the end.
pub fn fill(
    frames: &mut Frames,
    formula: &Formula,
    target: Target,
    fourier: &mut dyn Fourier,
) -> Result<(), EditError> {
    let count = frames.count();
    let range = target.range(count)?;
    let mut stack = Vec::with_capacity(formula.stack + 1);
    let mut made: Vec<(usize, Vec<f64>)> = Vec::with_capacity(range.len());
    for index in range {
        let t = if count > 1 {
            index as f64 / (count - 1) as f64
        } else {
            0.0
        };
        let values = match formula.domain {
            Domain::Samples => {
                let now = frames.frame(index).ok_or(EditError::NoSuchFrame)?;
                (0..FRAME)
                    .map(|n| {
                        let inputs = Inputs {
                            x: n as f64 / FRAME as f64,
                            t,
                            h: 0.0,
                            w: f64::from(now[n]),
                        };
                        formula.evaluate(inputs, &mut stack)
                    })
                    .collect()
            }
            Domain::Harmonics => {
                let now = if formula.reads_now {
                    spectrum::analyse(frames.frame(index).ok_or(EditError::NoSuchFrame)?, fourier)
                } else {
                    Bins::default()
                };
                let mut bins = Bins::default();
                for h in 1..=PARTIALS {
                    let inputs = Inputs {
                        x: 0.0,
                        t,
                        h: h as f64,
                        w: now.magnitude[h - 1],
                    };
                    let amplitude = formula.evaluate(inputs, &mut stack);
                    bins.magnitude[h - 1] = amplitude.abs();
                    bins.phase[h - 1] = if amplitude < 0.0 {
                        core::f64::consts::PI
                    } else {
                        0.0
                    };
                }
                spectrum::synthesise(&bins, fourier)
            }
        };
        made.push((index, values));
    }
    let peak = made
        .iter()
        .flat_map(|(_, values)| values.iter())
        .fold(0.0_f64, |peak, value| peak.max(value.abs()));
    for (index, mut values) in made {
        if peak > 1.0 {
            for value in &mut values {
                *value /= peak;
            }
        }
        frames.write(index, &values)?;
    }
    Ok(())
}

/// ⛔ A formula the editor offers in its menu — ours, written for this synth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    /// Its name in the menu.
    pub name: &'static str,
    /// What its value is.
    pub domain: Domain,
    /// The formula.
    pub text: &'static str,
}

/// ⛔ **The factory formulas** — each our own, each meant for a whole table (it reads `t`).
pub const FACTORY: &[Preset] = &[
    Preset {
        name: "Sine to Ramp",
        domain: Domain::Harmonics,
        text: "min(1, max(0, 2 + 1022 * t ^ 2 - h)) / h",
    },
    Preset {
        name: "Ramp Brightening",
        domain: Domain::Harmonics,
        text: "exp(-(h - 1) * (1 - t) * 0.5) / h",
    },
    Preset {
        name: "Odd Partials Rising",
        domain: Domain::Harmonics,
        text: "(h - 2 * floor(h / 2)) / h * min(1, max(0, 2 + 40 * t - h))",
    },
    Preset {
        name: "Moving Formant",
        domain: Domain::Harmonics,
        text: "exp(-((h - 2 - 30 * t) ^ 2) / 18) + 0.05 / h",
    },
    Preset {
        name: "Phase Bend",
        domain: Domain::Samples,
        text: "sin(2 * pi * x ^ (1 + 3 * t))",
    },
    Preset {
        name: "Self Modulated Sine",
        domain: Domain::Samples,
        text: "sin(2 * pi * x + 4 * t * sin(2 * pi * x))",
    },
    Preset {
        name: "Squaring Sine",
        domain: Domain::Samples,
        text: "max(-1, min(1, (1 + 20 * t) * sin(2 * pi * x)))",
    },
    Preset {
        name: "Narrowing Pulse",
        domain: Domain::Samples,
        text: "sign(sin(2 * pi * x) + 0.95 * t)",
    },
    Preset {
        name: "Folding Ramp",
        domain: Domain::Samples,
        text: "sin(pi * (1 + 6 * t) * (2 * x - 1))",
    },
    Preset {
        name: "Stepped Ramp",
        domain: Domain::Samples,
        text: "2 * floor(x * (2 + floor(30 * t))) / (1 + floor(30 * t)) - 1",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::edit::narrow;
    use crate::testing::TestFourier;

    fn read(text: &str) -> Formula {
        Formula::parse(text, Domain::Samples).unwrap_or_else(|e| panic!("{text}: {e:?}"))
    }

    fn at(text: &str, x: f64) -> f64 {
        read(text).evaluate(
            Inputs {
                x,
                t: 0.25,
                h: 0.0,
                w: 0.5,
            },
            &mut Vec::new(),
        )
    }

    #[test]
    fn the_arithmetic_reads_as_mathematics_does() {
        assert_eq!(at("1 + 2 * 3", 0.0), 7.0);
        assert_eq!(at("(1 + 2) * 3", 0.0), 9.0);
        assert_eq!(at("2 ^ 3 ^ 2", 0.0), 512.0);
        assert_eq!(at("-2 ^ 2", 0.0), -4.0);
        assert_eq!(at("2 ^ -1", 0.0), 0.5);
        assert_eq!(at("8 / 2 / 2", 0.0), 2.0);
        assert_eq!(at("10 - 3 - 2", 0.0), 5.0);
        assert_eq!(at("3 \u{00D7} 4 \u{2212} 2 \u{00F7} 4", 0.0), 11.5);
        assert_eq!(at("x * 4", 0.5), 2.0);
        assert_eq!(at("t + w", 0.0), 0.75);
        assert_eq!(at("min(3, 2) + max(3, 2) + pow(2, 3)", 0.0), 13.0);
        assert_eq!(at("sign(-3) + sign(0) + sign(2)", 0.0), 0.0);
        assert_eq!(at("floor(-1.5) + abs(-2) + sqrt(9)", 0.0), 3.0);
        assert!((at("log(e) + exp(0) + cos(0) + tan(0) + sin(0)", 0.0) - 3.0).abs() < 1e-15);
        assert_eq!(at("PI", 0.0), core::f64::consts::PI);
        assert_eq!(at("1.5e1 + .5", 0.0), 15.5);
        assert_eq!(at("2E-1", 0.0), 0.2);
    }

    #[test]
    fn a_formulas_table_is_its_closed_form_to_the_bit() {
        // ⛔⛔ TASK-663's Verify: a formula's table against its closed form.
        type ClosedForm = fn(f64, f64) -> f64;
        let cases: [(&str, ClosedForm); 4] = [
            ("sin(2 * pi * x)", |x, _| {
                (2.0 * core::f64::consts::PI * x).sin()
            }),
            ("2 * x - 1", |x, _| 2.0 * x - 1.0),
            ("sin(2 * pi * x) * (1 - t)", |x, t| {
                (2.0 * core::f64::consts::PI * x).sin() * (1.0 - t)
            }),
            ("sin(2 * pi * x + 4 * t * sin(2 * pi * x))", |x, t| {
                (2.0 * core::f64::consts::PI * x
                    + 4.0 * t * (2.0 * core::f64::consts::PI * x).sin())
                .sin()
            }),
        ];
        for (text, closed) in cases {
            let mut frames = Frames::silent(5);
            fill(&mut frames, &read(text), Target::Whole, &mut TestFourier).expect("fills");
            for index in 0..5 {
                let t = index as f64 / 4.0;
                let frame = frames.frame(index).expect("a frame");
                for (n, value) in frame.iter().enumerate() {
                    let want = narrow(closed(n as f64 / FRAME as f64, t));
                    assert_eq!(
                        value.to_bits(),
                        want.to_bits(),
                        "{text}: frame {index} sample {n}"
                    );
                }
            }
            assert_eq!(frames.keys(), vec![0, 1, 2, 3, 4]);
        }
    }

    #[test]
    fn a_harmonic_formula_makes_its_series() {
        // `1/h`: a ramp's series, brought down to full scale as a whole.
        let mut frames = Frames::silent(1);
        let formula = Formula::parse("1 / h", Domain::Harmonics).expect("reads");
        fill(&mut frames, &formula, Target::Whole, &mut TestFourier).expect("fills");
        let frame = frames.frame(0).expect("a frame");
        let series = |theta: f64| -> f64 {
            (1..=PARTIALS)
                .map(|h| (core::f64::consts::TAU * h as f64 * theta).sin() / h as f64)
                .sum()
        };
        let peak = (0..FRAME)
            .map(|n| series(n as f64 / FRAME as f64).abs())
            .fold(0.0_f64, f64::max);
        for n in (0..FRAME).step_by(37) {
            let want = series(n as f64 / FRAME as f64) / peak;
            assert!((f64::from(frame[n]) - want).abs() < 1e-5, "{n}");
        }
        // A negative amplitude turns the partial over.
        let mut flipped = Frames::silent(1);
        let formula = Formula::parse("-(h == 1) + 0 * h", Domain::Harmonics);
        assert!(formula.is_err(), "no comparisons in the language");
        let formula = Formula::parse("-max(0, 1 - abs(h - 1))", Domain::Harmonics).expect("reads");
        fill(&mut flipped, &formula, Target::Whole, &mut TestFourier).expect("fills");
        assert!(flipped.frame(0).expect("a frame")[512] < -0.999);
    }

    #[test]
    fn w_reshapes_the_table_it_is_run_on() {
        let mut frames = Frames::silent(1);
        fill(
            &mut frames,
            &read("sin(2 * pi * x)"),
            Target::Whole,
            &mut TestFourier,
        )
        .expect("fills");
        fill(
            &mut frames,
            &read("w * w * w"),
            Target::Whole,
            &mut TestFourier,
        )
        .expect("fills");
        let frame = frames.frame(0).expect("a frame");
        let n = 300;
        let s = narrow((2.0 * core::f64::consts::PI * n as f64 / FRAME as f64).sin());
        let want = narrow(f64::from(s) * f64::from(s) * f64::from(s));
        assert_eq!(frame[n].to_bits(), want.to_bits());
    }

    #[test]
    fn a_hostile_formula_is_refused_or_bounded() {
        // ⛔⛔ TASK-663's Verify: deep nesting, huge exponents, division by zero.
        let deep = format!("{}x{}", "(".repeat(5_000), ")".repeat(5_000));
        assert_eq!(
            Formula::parse(&deep, Domain::Samples),
            Err(FormulaError::TooLong)
        );
        let deep = format!("{}x{}", "(".repeat(40), ")".repeat(40));
        assert!(matches!(
            Formula::parse(&deep, Domain::Samples),
            Err(FormulaError::TooDeep { .. })
        ));
        let signs = format!("{}x", "-".repeat(200));
        assert!(matches!(
            Formula::parse(&signs, Domain::Samples),
            Err(FormulaError::TooDeep { .. })
        ));
        let tower = format!("2{}", "^2".repeat(100));
        assert!(matches!(
            Formula::parse(&tower, Domain::Samples),
            Err(FormulaError::TooDeep { .. })
        ));
        let calls = format!("{}x{}", "sin(".repeat(40), ")".repeat(40));
        assert!(matches!(
            Formula::parse(&calls, Domain::Samples),
            Err(FormulaError::TooDeep { .. })
        ));
        let long = vec!["x"; 300].join("+");
        assert_eq!(
            Formula::parse(&long, Domain::Samples),
            Err(FormulaError::TooComplex)
        );
        assert!(matches!(
            Formula::parse("1e999 * x", Domain::Samples),
            Err(FormulaError::NumberOutOfRange { at: 0 })
        ));
        // What it cannot read, and where.
        for (text, error) in [
            ("", FormulaError::Empty),
            ("   ", FormulaError::Empty),
            ("x +", FormulaError::Unexpected { at: 3 }),
            ("x $ 2", FormulaError::Unexpected { at: 2 }),
            ("(x + 1", FormulaError::Unclosed { at: 0 }),
            ("x + 1)", FormulaError::Unexpected { at: 5 }),
            ("y * 2", FormulaError::UnknownName { at: 0 }),
            ("system(1)", FormulaError::UnknownName { at: 0 }),
            ("sin(1, 2)", FormulaError::Arguments { at: 0, wanted: 1 }),
            ("min(1)", FormulaError::Arguments { at: 0, wanted: 2 }),
            ("h * 2", FormulaError::NotInThisDomain { at: 0 }),
            ("x x", FormulaError::Unexpected { at: 2 }),
            ("1..2", FormulaError::Unexpected { at: 0 }),
        ] {
            assert_eq!(Formula::parse(text, Domain::Samples), Err(error), "{text}");
        }
        assert_eq!(
            Formula::parse("x", Domain::Harmonics),
            Err(FormulaError::NotInThisDomain { at: 0 })
        );
        // Bounded when it runs: division by zero, huge exponents, logs of nothing.
        for text in [
            "1 / (x - x)",
            "pow(10, 1e300) * x",
            "10 ^ 10 ^ 10",
            "log(x - x)",
            "exp(1000 * x)",
            "sqrt(-1) + x",
            "tan(pi / 2 + x - x) * 1e300",
        ] {
            let mut frames = Frames::silent(3);
            fill(&mut frames, &read(text), Target::Whole, &mut TestFourier).expect("fills");
            assert!(
                frames
                    .samples()
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= 1.0),
                "{text}"
            );
        }
        // A huge but finite output is brought down to full scale as a whole.
        let mut frames = Frames::silent(1);
        fill(
            &mut frames,
            &read("1e300 * sin(2 * pi * x)"),
            Target::Whole,
            &mut TestFourier,
        )
        .expect("fills");
        assert!((frames.peak() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn every_factory_formula_reads_and_fills_a_table() {
        for preset in FACTORY {
            let formula = Formula::parse(preset.text, preset.domain)
                .unwrap_or_else(|e| panic!("{}: {e:?}", preset.name));
            let mut frames = Frames::silent(8);
            fill(&mut frames, &formula, Target::Whole, &mut TestFourier).expect("fills");
            assert!(frames.peak() > 0.05, "{} is silent", preset.name);
            assert!(frames.peak() <= 1.0 + 1e-6, "{}", preset.name);
            // ⚠ Each is a table, not a single frame: its frames differ.
            assert_ne!(frames.frame(0), frames.frame(7), "{}", preset.name);
        }
    }

    #[test]
    fn a_frame_alone_can_be_filled() {
        let mut frames = Frames::silent(3);
        fill(
            &mut frames,
            &read("t + 0.25"),
            Target::Frame(1),
            &mut TestFourier,
        )
        .expect("fills");
        assert!(frames.frame(1).expect("a frame").iter().all(|v| *v == 0.75));
        assert!(frames.frame(0).expect("a frame").iter().all(|v| *v == 0.0));
        assert_eq!(frames.keys(), vec![1]);
        assert_eq!(
            fill(&mut frames, &read("x"), Target::Frame(3), &mut TestFourier),
            Err(EditError::NoSuchFrame)
        );
    }
}
