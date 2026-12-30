//! kiban_io: the one interface between an emitted blue program and a board.
//!
//! An emitted program is compiled as its own crate under
//! `#![forbid(unsafe_code)]`, so it cannot touch a
//! register. It reaches the board only through this trait, which the board's
//! seam implements; every emitted function takes the board as `io`. This
//! crate is safe too, so the seam crate is the only place in an image where
//! `unsafe` compiles.
//!
//! A fault (an overflow, a value too wide for its register) panics; the
//! seam's panic handler is the board's `on_fault`, and it formats nothing.
#![no_std]
#![forbid(unsafe_code)]

/// A board's registers, as the program sees them.
pub trait Io {
    /// Store the low 8 bits of `value` at `addr`. A value wider than 8 bits
    /// is a fault, not a truncation.
    fn write8(&mut self, addr: u32, value: u32);
    /// Store `value` at `addr`, 32 bits.
    fn write32(&mut self, addr: u32, value: u32);
}

/// The value of a checked operation, or a fault. Integer overflow is an
/// error by default (the operator's decision),
/// so every `+`, `-`, `*` and `%` an emitted program performs arrives here as
/// `checked_*`, in the board's word; wrapping is a separate word a program
/// asks for by name. A `const fn`, so a top-level binding computed from
/// constants is a Rust constant and its overflow a build error.
#[inline(always)]
pub const fn checked<T: Copy>(value: Option<T>) -> T {
    match value {
        Some(v) => v,
        None => fault(),
    }
}

/// A word as a register value: a value that does not fit 32 bits (a
/// negative one on the 64-bit host word) is a fault, never a truncation.
#[inline(always)]
pub fn reg<T: TryInto<u32>>(value: T) -> u32 {
    match value.try_into() {
        Ok(v) => v,
        Err(_) => fault(),
    }
}

/// `floor(a / b)` in the signed host word: the quotient rounded toward
/// negative infinity, as the interpreter's `floor` of its `/`. A zero
/// divisor and `i64::MIN / -1` are faults.
#[inline(always)]
pub const fn floor_div(a: i64, b: i64) -> i64 {
    let q = checked(a.checked_div(b));
    if a % b != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

/// The f64 whose IEEE-754 bits the host word `bits` holds: how an emitted
/// program writes a Float literal and takes a Float across the seam, with no
/// decimal text to round.
#[inline(always)]
pub const fn float(bits: i64) -> f64 {
    f64::from_bits(bits as u64)
}

/// The bits of `x` in the host word: a Float answered across the seam.
#[inline(always)]
pub const fn float_word(x: f64) -> i64 {
    x.to_bits() as i64
}

/// An Int widened to a Float, as the interpreter widens one that meets a
/// Float in arithmetic.
#[inline(always)]
pub const fn to_float(n: i64) -> f64 {
    n as f64
}

/// Where `n` stands beside `f`, never through a rounding: 1.0 above, 0.0
/// equal, -1.0 below, and a NaN when `f` is one.
#[inline(always)]
pub fn beside(n: i64, f: f64) -> f64 {
    const PAST_I64: f64 = 9_223_372_036_854_775_808.0;
    if f.is_nan() {
        return f;
    }
    if f >= PAST_I64 {
        return -1.0;
    }
    if f < -PAST_I64 {
        return 1.0;
    }
    let whole = f as i64;
    if n > whole {
        1.0
    } else if n < whole {
        -1.0
    } else {
        let rest = whole as f64 - f;
        if rest > 0.0 {
            1.0
        } else if rest < 0.0 {
            -1.0
        } else {
            0.0
        }
    }
}

/// `a / b` on Floats. A zero divisor is a fault, as the interpreter raises
/// `division by zero` where IEEE-754 would answer an infinity.
#[inline(always)]
pub fn fdiv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        fault()
    }
    a / b
}

/// One more frame of a recursive definition: the depth it runs at, or a
/// fault past the board's declared bound, as the interpreter refuses a call
/// past its depth.
#[inline(always)]
pub fn deeper(depth: u32, bound: u32) -> u32 {
    if depth >= bound {
        fault()
    }
    depth + 1
}

/// `n` in decimal to the UART at `uart`, a minus sign first when it is
/// negative, byte by byte through the board's own store; answers `n`. The
/// digits are built in a fixed buffer, so nothing is formatted or allocated.
pub fn put_int<I: Io, W: Copy + Into<i64>>(io: &mut I, uart: u32, n: W) -> W {
    let v: i64 = n.into();
    let mut digits = [0u8; 20];
    let mut len = 0;
    let mut m = v.unsigned_abs();
    loop {
        digits[len] = b'0' + (m % 10) as u8;
        len += 1;
        m /= 10;
        if m == 0 {
            break;
        }
    }
    if v < 0 {
        io.write8(uart, u32::from(b'-'));
    }
    while len > 0 {
        len -= 1;
        io.write8(uart, u32::from(digits[len]));
    }
    n
}

/// The Int arguments a seam hands one compiled definition (tier T3: the
/// definition is the entry, not the program's top level).
pub struct Args<'a>(pub &'a [i64]);

impl Args<'_> {
    /// Exactly `n` arguments, or a fault: a call of the wrong arity is
    /// refused, as the interpreter refuses it.
    #[inline(always)]
    pub fn need(&self, n: u32) {
        if self.0.len() != n as usize {
            fault()
        }
    }

    /// The `i`th argument.
    #[inline(always)]
    pub fn get(&self, i: u32) -> i64 {
        match self.0.get(i as usize) {
            Some(v) => *v,
            None => fault(),
        }
    }
}

/// Stop at the board's fault handler.
#[inline(never)]
#[cold]
pub const fn fault() -> ! {
    panic!()
}
