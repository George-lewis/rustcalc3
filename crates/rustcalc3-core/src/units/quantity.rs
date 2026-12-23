//! Quantities: a number in SI base units, a dimension and a display unit (spec §7.1, §7.5).

use super::table::{PREFIXES, PrefixId, Scale, UNITS, UnitId, UnitRef};
use crate::UnitDisplay;
use crate::diag::Kind;
use crate::number::big::BigInt;
use crate::number::big::{BigRational, Fraction};
use crate::number::{self, Ctx, Number, Style};
use num_traits::{Signed, ToPrimitive};
use std::cmp::Ordering;

/// Powers of length, mass, time, current, temperature, amount, luminous intensity and
/// information (spec §7.1).
pub(crate) type Dim = [i32; 8];

pub(crate) const DIMENSIONLESS: Dim = [0; 8];

/// The names of the base dimensions in messages (spec §7.1).
const DIMENSION_NAMES: [&str; 8] = [
    "length",
    "mass",
    "time",
    "current",
    "temperature",
    "amount",
    "luminous intensity",
    "information",
];

const L: usize = 0;
const M: usize = 1;
const T: usize = 2;
const I: usize = 3;
const TH: usize = 4;
const N: usize = 5;
const J: usize = 6;
const B: usize = 7;

/// A unit list for display: units with their powers, in the order they are shown.
pub(crate) type UnitList = Vec<(UnitRef, i32)>;

/// An exact factor to SI base units: num/den, times π if `pi`.
struct Factor {
    num: i128,
    den: i128,
    pi: bool,
}

const fn ratio(num: i128, den: i128) -> Factor {
    Factor {
        num,
        den,
        pi: false,
    }
}

const fn dim(powers: &[(usize, i32)]) -> Dim {
    let mut d = DIMENSIONLESS;
    let mut i = 0;
    while i < powers.len() {
        d[powers[i].0] = powers[i].1;
        i += 1;
    }
    d
}

/// The factor and dimension of an unprefixed unit, by its primary symbol (spec §7.2.1).
#[allow(clippy::too_many_lines, reason = "one line per unit")]
fn definition(symbol: &str) -> (Factor, Dim) {
    let one = ratio(1, 1);
    let energy = dim(&[(M, 1), (L, 2), (T, -2)]);
    let gallon: i128 = 3_785_411_784; // ÷ 10^12 m³
    match symbol {
        "m" => (one, dim(&[(L, 1)])),
        "g" => (ratio(1, 1000), dim(&[(M, 1)])),
        "s" => (one, dim(&[(T, 1)])),
        "A" => (one, dim(&[(I, 1)])),
        "K" | "°C" | "°F" => (one, dim(&[(TH, 1)])),
        "mol" => (one, dim(&[(N, 1)])),
        "cd" | "lm" => (one, dim(&[(J, 1)])),
        "Hz" | "Bq" => (one, dim(&[(T, -1)])),
        "N" => (one, dim(&[(M, 1), (L, 1), (T, -2)])),
        "Pa" => (one, dim(&[(M, 1), (L, -1), (T, -2)])),
        "J" => (one, energy),
        "W" => (one, dim(&[(M, 1), (L, 2), (T, -3)])),
        "C" => (one, dim(&[(T, 1), (I, 1)])),
        "V" => (one, dim(&[(M, 1), (L, 2), (T, -3), (I, -1)])),
        "F" => (one, dim(&[(M, -1), (L, -2), (T, 4), (I, 2)])),
        "Ω" => (one, dim(&[(M, 1), (L, 2), (T, -3), (I, -2)])),
        "S" => (one, dim(&[(M, -1), (L, -2), (T, 3), (I, 2)])),
        "Wb" => (one, dim(&[(M, 1), (L, 2), (T, -2), (I, -1)])),
        "T" => (one, dim(&[(M, 1), (T, -2), (I, -1)])),
        "H" => (one, dim(&[(M, 1), (L, 2), (T, -2), (I, -2)])),
        "lx" => (one, dim(&[(J, 1), (L, -2)])),
        "Gy" | "Sv" => (one, dim(&[(L, 2), (T, -2)])),
        "kat" => (one, dim(&[(N, 1), (T, -1)])),
        "min" => (ratio(60, 1), dim(&[(T, 1)])),
        "h" => (ratio(3600, 1), dim(&[(T, 1)])),
        "d" => (ratio(86_400, 1), dim(&[(T, 1)])),
        "wk" => (ratio(604_800, 1), dim(&[(T, 1)])),
        "yr" => (ratio(31_557_600, 1), dim(&[(T, 1)])),
        "L" => (ratio(1, 1000), dim(&[(L, 3)])),
        "t" => (ratio(1000, 1), dim(&[(M, 1)])),
        "°" => (
            Factor {
                num: 1,
                den: 180,
                pi: true,
            },
            DIMENSIONLESS,
        ),
        "grad" => (
            Factor {
                num: 1,
                den: 200,
                pi: true,
            },
            DIMENSIONLESS,
        ),
        "turn" => (
            Factor {
                num: 2,
                den: 1,
                pi: true,
            },
            DIMENSIONLESS,
        ),
        "ha" => (ratio(10_000, 1), dim(&[(L, 2)])),
        "bar" => (ratio(100_000, 1), dim(&[(M, 1), (L, -1), (T, -2)])),
        "eV" => (ratio(1_602_176_634, 10i128.pow(28)), energy),
        "Wh" => (ratio(3600, 1), energy),
        "in" => (ratio(254, 10_000), dim(&[(L, 1)])),
        "ft" => (ratio(3048, 10_000), dim(&[(L, 1)])),
        "yd" => (ratio(9144, 10_000), dim(&[(L, 1)])),
        "mi" => (ratio(1_609_344, 1000), dim(&[(L, 1)])),
        "oz" => (ratio(28_349_523_125, 10i128.pow(12)), dim(&[(M, 1)])),
        "lb" => (ratio(45_359_237, 10i128.pow(8)), dim(&[(M, 1)])),
        "gal" => (ratio(gallon, 10i128.pow(12)), dim(&[(L, 3)])),
        "qt" => (ratio(gallon, 4 * 10i128.pow(12)), dim(&[(L, 3)])),
        "pt" => (ratio(gallon, 8 * 10i128.pow(12)), dim(&[(L, 3)])),
        "floz" => (ratio(gallon, 128 * 10i128.pow(12)), dim(&[(L, 3)])),
        "mph" => (ratio(1_609_344, 3_600_000), dim(&[(L, 1), (T, -1)])),
        // 0.45359237 kg × 9.80665 m/s² ÷ (0.0254 m)²
        "psi" => (
            ratio(45_359_237 * 980_665, 100_000 * 64_516),
            dim(&[(M, 1), (L, -1), (T, -2)]),
        ),
        "bit" => (one, dim(&[(B, 1)])),
        "B" => (ratio(8, 1), dim(&[(B, 1)])),
        // `rad`, `sr`
        _ => (one, DIMENSIONLESS),
    }
}

/// The dimension of a unit.
pub(crate) fn unit_dim(u: UnitRef) -> Dim {
    definition(u.unit.def().symbols[0]).1
}

/// The exact factor of a unit, with its prefix, to SI base units.
pub(crate) fn unit_factor(u: UnitRef) -> Number {
    let (f, _) = definition(u.unit.def().symbols[0]);
    let mut q = BigRational::new(BigInt::from(f.num), BigInt::from(f.den));
    if let Some(p) = u.prefix {
        let (base, exp) = match p.def().scale {
            Scale::Decimal(e) => (10, e),
            Scale::Binary(e) => (2, e),
        };
        let power = BigInt::from(base).pow(exp.unsigned_abs() as usize);
        q = if exp < 0 { q / power } else { q * power };
    }
    if f.pi {
        Number::form(q, number::Constant::Pi)
    } else {
        Number::rational(q)
    }
}

/// The unit with this primary symbol.
pub(crate) fn unit(symbol: &str) -> UnitRef {
    let index = UNITS
        .iter()
        .position(|u| u.symbols[0] == symbol)
        .unwrap_or_default();
    UnitRef {
        unit: UnitId(u16::try_from(index).unwrap_or_default()),
        prefix: None,
    }
}

/// The SI prefix 10^exp, if there is one.
pub(crate) fn decimal_prefix(exp: i32) -> Option<PrefixId> {
    PREFIXES
        .iter()
        .position(|p| p.scale == Scale::Decimal(exp))
        .and_then(|i| u16::try_from(i).ok())
        .map(PrefixId)
}

/// The dimension of a unit list.
pub(crate) fn list_dim(list: &[(UnitRef, i32)]) -> Option<Dim> {
    let mut d = DIMENSIONLESS;
    for &(u, p) in list {
        let ud = unit_dim(u);
        for i in 0..8 {
            d[i] = d[i].checked_add(ud[i].checked_mul(p)?)?;
        }
    }
    Some(d)
}

/// Merges a unit list (spec §7.5.2): each unit with the same dimension as an earlier one is
/// converted into it and the powers are added; units whose power becomes 0 are removed.
pub(crate) fn merge(list: UnitList) -> Option<UnitList> {
    let mut out: UnitList = Vec::new();
    for (u, p) in list {
        let d = unit_dim(u);
        if let Some(entry) = out.iter_mut().find(|(e, _)| unit_dim(*e) == d) {
            entry.1 = entry.1.checked_add(p)?;
        } else {
            out.push((u, p));
        }
    }
    out.retain(|&(_, p)| p != 0);
    Some(out)
}

/// The SI base units for a dimension, in the order `kg m s A K mol cd bit` (spec §7.5.2).
pub(crate) fn base_list(d: &Dim) -> UnitList {
    let kg = UnitRef {
        prefix: decimal_prefix(3),
        ..unit("g")
    };
    let order = [
        (M, kg),
        (L, unit("m")),
        (T, unit("s")),
        (I, unit("A")),
        (TH, unit("K")),
        (N, unit("mol")),
        (J, unit("cd")),
        (B, unit("bit")),
    ];
    order
        .into_iter()
        .filter(|&(i, _)| d[i] != 0)
        .map(|(i, u)| (u, d[i]))
        .collect()
}

/// What a quantity is shown in, beyond its written units: set by `to` (spec §7.7).
#[derive(Clone, Debug)]
pub(crate) enum Pin {
    /// `to written`, `to best`, `to base`.
    Mode(UnitDisplay),
    /// `to U`: the list is U.
    Units,
    /// `to 30 min`: shown as a multiple of the number (written as the text) × the list. Boxed:
    /// it is rare, and every quantity would otherwise carry its size (spec §7.6).
    Multiple(Box<(Number, String)>),
    /// `to °C`, `to °F`.
    Temperature(UnitRef),
}

/// The display unit (spec §7.1): the written units, and a `to` that chose otherwise.
#[derive(Clone, Debug, Default)]
pub(crate) struct Display {
    pub list: UnitList,
    pub pin: Option<Pin>,
}

impl Display {
    /// A quantity's display: `None` when it has no units and no pin, as most values do, so
    /// that they carry 8 bytes for it instead of 40.
    fn boxed(list: UnitList, pin: Option<Pin>) -> Option<Box<Display>> {
        (!list.is_empty() || pin.is_some()).then(|| Box::new(Display { list, pin }))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Quantity {
    /// The value in SI base units.
    pub value: Number,
    pub dim: Dim,
    /// No units and no pin when `None` (see `Display::boxed`).
    pub display: Option<Box<Display>>,
    /// The output base of a dimensionless value (spec §3.2.3), if it has one.
    pub base: Option<u32>,
}

/// What the evaluator and display need besides the numbers' context.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnitCtx {
    pub ctx: Ctx,
    pub style: Style,
    pub mode: UnitDisplay,
    /// The `base` setting: the output base of values without one of their own.
    pub base: u32,
}

/// An error from quantity arithmetic: a number error or a unit error (spec §7.10).
#[derive(Debug)]
pub(crate) enum Error {
    Number(number::Error),
    /// A unit error, with its hints.
    Unit(Kind, String, Vec<String>),
}

impl From<number::Error> for Error {
    fn from(e: number::Error) -> Self {
        Error::Number(e)
    }
}

fn unit_error<T>(kind: Kind, message: String) -> Result<T, Error> {
    Err(Error::Unit(kind, message, Vec::new()))
}

/// The error for `to` between different dimensions (spec §7.10). The hints say what the units
/// on each side mean, and point to `°F` or `°C` when a temperature is converted to the farad
/// `F` or the coulomb `C`.
fn conversion_error<T>(from: &Quantity, to: &[(UnitRef, i32)], to_dim: &Dim) -> Result<T, Error> {
    let message = format!(
        "cannot convert {} to {}",
        dimension_text(&from.dim),
        dimension_text(to_dim)
    );
    let from_units = match from.pin() {
        Some(Pin::Temperature(scale)) => vec![(*scale, 1)],
        _ => from.units().to_vec(),
    };
    let meanings: Vec<String> = [from_units.as_slice(), to]
        .iter()
        .filter(|list| !list.is_empty())
        .filter_map(|list| {
            let symbols = super::display::symbols_text(list);
            let words = super::display::words_text(list);
            (symbols != words).then(|| format!("{symbols} means {words}"))
        })
        .fold(Vec::new(), |mut seen: Vec<String>, m| {
            if !seen.contains(&m) {
                seen.push(m);
            }
            seen
        });
    let mut hints = Vec::new();
    if !meanings.is_empty() {
        hints.push(meanings.join("; "));
    }
    if from.dim == dim(&[(TH, 1)])
        && let [(u, 1)] = to
        && u.prefix.is_none()
    {
        match u.symbol().as_str() {
            "F" => hints.push("for Fahrenheit write °F".to_owned()),
            "C" => hints.push("for Celsius write °C".to_owned()),
            _ => {}
        }
    }
    Err(Error::Unit(Kind::InvalidConversion, message, hints))
}

type QResult = Result<Quantity, Error>;

/// The unit shown to the user, in the effective display (spec §7.5.2).
#[derive(Clone, Debug)]
pub(crate) enum Shown {
    List(UnitList),
    Multiple {
        number: Number,
        text: String,
        list: UnitList,
    },
    Temperature(UnitRef),
}

/// The offset of the Celsius scale: 0 °C is 273.15 K.
fn celsius_offset() -> Number {
    Number::rational(BigRational::new(27_315.into(), 100.into()))
}

fn is_fahrenheit(u: UnitRef) -> bool {
    u.unit.def().symbols[0] == "°F"
}

fn nine_fifths() -> Number {
    Number::rational(BigRational::new(9.into(), 5.into()))
}

/// A temperature on the scale `u` in kelvin (spec §7.9).
pub(crate) fn temperature_to_kelvin(t: &Number, u: UnitRef, ctx: &Ctx) -> number::Outcome {
    let celsius = if is_fahrenheit(u) {
        t.sub(&Number::integer(32), ctx)?.div(&nine_fifths(), ctx)?
    } else {
        t.clone()
    };
    celsius.add(&celsius_offset(), ctx)
}

fn kelvin_to_temperature(k: &Number, u: UnitRef, ctx: &Ctx) -> number::Outcome {
    let celsius = k.sub(&celsius_offset(), ctx)?;
    if is_fahrenheit(u) {
        celsius
            .mul(&nine_fifths(), ctx)?
            .add(&Number::integer(32), ctx)
    } else {
        Ok(celsius)
    }
}

/// The factor of a unit list.
pub(crate) fn list_factor(list: &[(UnitRef, i32)], ctx: &Ctx) -> number::Outcome {
    let mut f = Number::one();
    for &(u, p) in list {
        f = f.mul(&unit_factor(u).pow(&Number::integer(p), ctx)?, ctx)?;
    }
    Ok(f)
}

fn single_base_dimension(d: &Dim) -> Option<usize> {
    let mut found = None;
    for (i, &p) in d.iter().enumerate() {
        match p {
            0 => {}
            1 if found.is_none() => found = Some(i),
            _ => return None,
        }
    }
    found
}

/// The unit list of `best` (spec §7.5.2).
pub(crate) fn best_list(value: &Number, d: &Dim, uc: &UnitCtx) -> Result<UnitList, Error> {
    if *d == DIMENSIONLESS {
        return Ok(Vec::new());
    }
    let named = [
        "N", "Pa", "J", "W", "C", "V", "F", "Ω", "S", "Wb", "T", "H", "Hz",
    ]
    .into_iter()
    .map(unit)
    .find(|&u| unit_dim(u) == *d);
    let base_units = ["m", "g", "s", "A", "K", "mol", "cd", "B"];
    let chosen = named.or_else(|| single_base_dimension(d).map(|i| unit(base_units[i])));
    let Some(chosen) = chosen else {
        return Ok(base_list(d));
    };
    // A complex value is placed by its size, |z| (spec §3.10.4).
    let in_unit = value
        .magnitude(&uc.ctx)?
        .div(&unit_factor(chosen), &uc.ctx)?;
    if chosen.unit.def().symbols[0] == "B" {
        return Ok(vec![(best_binary(&in_unit, chosen, uc)?, 1)]);
    }
    // The SI prefix 10^(3k) that puts the number shown in [1, 1000), or the nearest one.
    let Some(e10) = in_unit.shown_exponent(uc.style, &uc.ctx)? else {
        return Ok(vec![(chosen, 1)]);
    };
    let exp = e10.div_euclid(3).clamp(-10, 10) * 3;
    let prefix = i32::try_from(exp)
        .ok()
        .filter(|&e| e != 0)
        .and_then(decimal_prefix);
    Ok(vec![(UnitRef { prefix, ..chosen }, 1)])
}

/// Bytes with the binary prefix 2^(10k) that puts the number shown in [1, 1024): none below
/// 1 B, `Ei` at most (spec §7.5.2). The prefix is chosen after rounding, like the SI prefixes.
fn best_binary(bytes: &Number, byte: UnitRef, uc: &UnitCtx) -> Result<UnitRef, Error> {
    let limit = BigRational::from_integer(1024.into());
    let mut k = 0;
    let mut n = bytes.magnitude(&uc.ctx)?;
    while k < 6 && n.shown_value(uc.style, &uc.ctx)?.abs() >= limit {
        k += 1;
        n = n.div(&Number::integer(1024), &uc.ctx)?;
    }
    let prefix = PREFIXES
        .iter()
        .position(|p| p.scale == Scale::Binary(10 * k))
        .and_then(|i| u16::try_from(i).ok())
        .map(PrefixId);
    Ok(UnitRef { prefix, ..byte })
}

impl Quantity {
    pub(crate) fn plain(value: Number) -> Self {
        Self {
            value,
            dim: DIMENSIONLESS,
            display: None,
            base: None,
        }
    }

    /// A unit word as a value: 1 of that unit (spec §7.2).
    pub(crate) fn of_unit(u: UnitRef) -> Self {
        Self {
            value: unit_factor(u),
            dim: unit_dim(u),
            display: Display::boxed(vec![(u, 1)], None),
            base: None,
        }
    }

    /// `number` times the units of a quantity literal (spec §7.3.2).
    pub(crate) fn literal(number: &Number, units: UnitList, ctx: &Ctx) -> QResult {
        let Some(dim) = list_dim(&units) else {
            return power_too_large();
        };
        let value = number.mul(&list_factor(&units, ctx)?, ctx)?;
        let Some(list) = merge(units) else {
            return power_too_large();
        };
        Ok(Self {
            value,
            dim,
            display: Display::boxed(list, None),
            base: None,
        })
    }

    /// The display units: the written ones, or those a `to` chose.
    pub(crate) fn units(&self) -> &[(UnitRef, i32)] {
        self.display.as_ref().map_or(&[], |d| &d.list)
    }

    /// The `to` that chose the display, if any.
    pub(crate) fn pin(&self) -> Option<&Pin> {
        self.display.as_ref().and_then(|d| d.pin.as_ref())
    }

    pub(crate) fn is_dimensionless(&self) -> bool {
        self.dim == DIMENSIONLESS
    }

    /// The same units and display with another number.
    pub(crate) fn with_number(&self, value: Number) -> Self {
        self.with_value(value)
    }

    fn with_value(&self, value: Number) -> Self {
        Self {
            value,
            dim: self.dim,
            display: self.display.clone(),
            base: self.base,
        }
    }

    /// The unit list this value is shown in, and the number shown, in the effective display.
    pub(crate) fn shown(&self, uc: &UnitCtx) -> Result<Shown, Error> {
        let mode = match self.pin() {
            None => uc.mode,
            Some(Pin::Mode(m)) => *m,
            Some(Pin::Units) => UnitDisplay::Written,
            Some(Pin::Multiple(multiple)) => {
                let (number, text) = &**multiple;
                return Ok(Shown::Multiple {
                    number: number.clone(),
                    text: text.clone(),
                    list: self.units().to_vec(),
                });
            }
            Some(Pin::Temperature(u)) => return Ok(Shown::Temperature(*u)),
        };
        Ok(Shown::List(match mode {
            UnitDisplay::Written => self.written_list(),
            UnitDisplay::Best => best_list(&self.value, &self.dim, uc)?,
            UnitDisplay::Base => base_list(&self.dim),
        }))
    }

    /// The written list, if it matches the dimension (it always should); otherwise base units.
    fn written_list(&self) -> UnitList {
        if list_dim(self.units()) == Some(self.dim) {
            self.units().to_vec()
        } else {
            base_list(&self.dim)
        }
    }

    /// The units to combine in `×`, `÷`, `^` and roots: `best` and `base` become their lists.
    fn concrete(&self, uc: &UnitCtx) -> Result<UnitList, Error> {
        Ok(match self.pin() {
            Some(Pin::Mode(UnitDisplay::Best)) => best_list(&self.value, &self.dim, uc)?,
            Some(Pin::Mode(UnitDisplay::Base)) => base_list(&self.dim),
            Some(Pin::Temperature(_)) => vec![(unit("K"), 1)],
            _ => self.written_list(),
        })
    }

    /// The value as a number in a display unit.
    pub(crate) fn in_shown(&self, shown: &Shown, ctx: &Ctx) -> number::Outcome {
        match shown {
            Shown::List(list) => self.value.div(&list_factor(list, ctx)?, ctx),
            Shown::Multiple { number, list, .. } => {
                let f = number.mul(&list_factor(list, ctx)?, ctx)?;
                self.value.div(&f, ctx)
            }
            Shown::Temperature(u) => kelvin_to_temperature(&self.value, *u, ctx),
        }
    }

    /// A value from a number in a display unit.
    fn with_shown(&self, n: &Number, shown: &Shown, ctx: &Ctx) -> QResult {
        let value = match shown {
            Shown::List(list) => n.mul(&list_factor(list, ctx)?, ctx)?,
            Shown::Multiple { number, list, .. } => {
                n.mul(&number.mul(&list_factor(list, ctx)?, ctx)?, ctx)?
            }
            Shown::Temperature(u) => temperature_to_kelvin(n, *u, ctx)?,
        };
        Ok(self.with_value(value))
    }

    /// Applies `f` to the number shown in the display unit (spec §7.6: rounding functions).
    pub(crate) fn round_with(
        &self,
        f: fn(&Number, &Ctx) -> number::Outcome,
        uc: &UnitCtx,
    ) -> QResult {
        if self.units().is_empty() && self.pin().is_none() && self.is_dimensionless() {
            return Ok(Self::plain(f(&self.value, &uc.ctx)?));
        }
        let shown = self.shown(uc)?;
        let n = self.in_shown(&shown, &uc.ctx)?;
        self.with_shown(&f(&n, &uc.ctx)?, &shown, &uc.ctx)
    }

    /// A random integer in [⌈a⌉, ⌊b⌋] in the display unit of `a` (spec §7.6).
    pub(crate) fn randi_with(
        a: &Self,
        b: &Self,
        pick: &mut dyn FnMut(&Number, &Number) -> Result<Number, Error>,
        uc: &UnitCtx,
    ) -> QResult {
        same_dimension(a, b, "randi", uc)?;
        let shown = a.shown(uc)?;
        let lo = a.in_shown(&shown, &uc.ctx)?;
        let hi = b.in_shown(&shown, &uc.ctx)?;
        let n = pick(&lo, &hi)?;
        a.with_shown(&n, &shown, &uc.ctx)
    }

    pub(crate) fn neg(&self, ctx: &Ctx) -> QResult {
        Ok(self.with_value(Number::zero().sub(&self.value, ctx)?))
    }

    pub(crate) fn abs(&self, ctx: &Ctx) -> QResult {
        Ok(self.with_value(self.value.abs(ctx)?))
    }

    /// `+`, `-` and `%`: equal dimensions; the left operand's display (spec §7.5.1).
    pub(crate) fn add(&self, other: &Self, uc: &UnitCtx) -> QResult {
        same_dimension(self, other, "+", uc)?;
        Ok(self.with_value(self.value.add(&other.value, &uc.ctx)?))
    }

    pub(crate) fn sub(&self, other: &Self, uc: &UnitCtx) -> QResult {
        same_dimension(self, other, "-", uc)?;
        Ok(self.with_value(self.value.sub(&other.value, &uc.ctx)?))
    }

    pub(crate) fn rem(&self, other: &Self, uc: &UnitCtx) -> QResult {
        same_dimension(self, other, "%", uc)?;
        Ok(self.with_value(self.value.rem(&other.value, &uc.ctx)?))
    }

    pub(crate) fn hypot(&self, other: &Self, uc: &UnitCtx) -> QResult {
        same_dimension(self, other, "hypot", uc)?;
        Ok(self.with_value(self.value.hypot(&other.value, &uc.ctx)?))
    }

    /// `×` and `÷`: the powers add; the display units are joined and merged (spec §7.5.2).
    pub(crate) fn mul(&self, other: &Self, uc: &UnitCtx) -> QResult {
        self.product(other, false, uc)
    }

    pub(crate) fn div(&self, other: &Self, uc: &UnitCtx) -> QResult {
        self.product(other, true, uc)
    }

    fn product(&self, other: &Self, divide: bool, uc: &UnitCtx) -> QResult {
        let ctx = &uc.ctx;
        let value = if divide {
            self.value.div(&other.value, ctx)?
        } else {
            self.value.mul(&other.value, ctx)?
        };
        let sign = if divide { -1 } else { 1 };
        let mut dim = self.dim;
        for (d, o) in dim.iter_mut().zip(other.dim) {
            *d = match d.checked_add(o * sign) {
                Some(p) => p,
                None => return power_too_large(),
            };
        }
        let mut list = self.concrete(uc)?;
        list.extend(other.concrete(uc)?.into_iter().map(|(u, p)| (u, p * sign)));
        let Some(list) = merge(list) else {
            return power_too_large();
        };
        Ok(Self {
            value,
            dim,
            display: Display::boxed(list, None),
            base: None,
        })
    }

    /// `^` (spec §7.5.1): a dimensionless exponent; with a dimensioned base, a rational one
    /// that gives whole powers.
    pub(crate) fn pow(&self, exponent: &Self, uc: &UnitCtx) -> QResult {
        let ctx = &uc.ctx;
        if !exponent.is_dimensionless() {
            return unit_error(
                Kind::NeedsDimensionless,
                format!(
                    "^ needs a dimensionless exponent, got {}",
                    dimension_text(&exponent.dim)
                ),
            );
        }
        let e = &exponent.value;
        let value = self.value.pow(e, ctx)?;
        if self.is_dimensionless() && self.units().is_empty() {
            return Ok(Self::plain(value));
        }
        let ratio = e.as_rational().filter(|_| !e.is_marked());
        let Some(r) = ratio else {
            if self.is_dimensionless() {
                return Ok(Self::plain(value));
            }
            return unit_error(
                Kind::InvalidPower,
                format!(
                    "^ needs a rational exponent for a value in {}",
                    powers_text(self.units())
                ),
            );
        };
        let scale = |p: i32| -> Option<i32> {
            let scaled = BigRational::from_integer(p.into()) * r;
            scaled
                .is_integer()
                .then(|| scaled.to_integer().to_i32())
                .flatten()
        };
        let mut dim = DIMENSIONLESS;
        for (d, &p) in dim.iter_mut().zip(&self.dim) {
            match scale(p) {
                Some(s) => *d = s,
                None if !r.is_integer() => {
                    return unit_error(
                        Kind::InvalidPower,
                        format!(
                            "^ needs powers divisible by {}, got {}",
                            r.denom(),
                            powers_text(&self.concrete(uc)?)
                        ),
                    );
                }
                None => return power_too_large(),
            }
        }
        let list: Option<UnitList> = self
            .concrete(uc)?
            .into_iter()
            .map(|(u, p)| scale(p).map(|s| (u, s)))
            .collect();
        Ok(Self::powered(value, dim, list))
    }

    fn powered(value: Number, dim: Dim, list: Option<UnitList>) -> Self {
        // If the display powers do not divide, show the base units.
        let list = list.and_then(merge).unwrap_or_else(|| base_list(&dim));
        Self {
            value,
            dim,
            display: Display::boxed(list, None),
            base: None,
        }
    }

    /// `sqrt` (k = 2) and `cbrt` (k = 3): every power divisible by k (spec §7.6).
    pub(crate) fn root(&self, k: i32, uc: &UnitCtx) -> QResult {
        let (name, needs) = if k == 2 {
            ("sqrt", "even powers".to_owned())
        } else {
            ("cbrt", format!("powers divisible by {k}"))
        };
        let value = if k == 2 {
            self.value.sqrt(&uc.ctx)?
        } else {
            self.value.cbrt(&uc.ctx)?
        };
        if self.is_dimensionless() && self.units().is_empty() {
            return Ok(Self::plain(value));
        }
        if self.dim.iter().any(|p| p % k != 0) {
            return unit_error(
                Kind::InvalidPower,
                format!(
                    "{name} needs {needs}, got {}",
                    powers_text(&self.concrete(uc)?)
                ),
            );
        }
        let dim = self.dim.map(|p| p / k);
        let list = self
            .concrete(uc)?
            .into_iter()
            .map(|(u, p)| (p % k == 0).then_some((u, p / k)))
            .collect();
        Ok(Self::powered(value, dim, list))
    }

    /// The number, for a function that needs a dimensionless argument (spec §7.6).
    pub(crate) fn needs_dimensionless(&self, name: &str) -> Result<&Number, Error> {
        if self.is_dimensionless() {
            Ok(&self.value)
        } else {
            unit_error(
                Kind::NeedsDimensionless,
                format!(
                    "{name} needs a dimensionless argument, got {}",
                    dimension_text(&self.dim)
                ),
            )
        }
    }

    /// A comparison: equal dimensions, a dimensionless 0 or 1.
    pub(crate) fn compare(a: &Self, b: &Self, accept: &[Ordering], uc: &UnitCtx) -> QResult {
        same_dimension(a, b, "compare", uc)?;
        Ok(Self::plain(Number::compare(
            &a.value, &b.value, accept, &uc.ctx,
        )?))
    }

    /// `max` and `min`: equal dimensions; the first argument's display.
    pub(crate) fn extreme(args: &[Self], order: Ordering, name: &str, uc: &UnitCtx) -> QResult {
        let Some(first) = args.first() else {
            return Ok(Self::plain(Number::extreme(&[], order, &uc.ctx)?));
        };
        for arg in &args[1..] {
            same_dimension(first, arg, name, uc)?;
        }
        let values: Vec<Number> = args.iter().map(|a| a.value.clone()).collect();
        Ok(first.with_value(Number::extreme(&values, order, &uc.ctx)?))
    }

    /// `to U`, `to 30 min` (spec §7.7).
    pub(crate) fn convert(&self, target: Self, multiple: Option<(Number, String)>) -> QResult {
        if self.dim != target.dim {
            return conversion_error(self, target.units(), &target.dim);
        }
        let pin = match multiple {
            Some(multiple) => Pin::Multiple(Box::new(multiple)),
            None => Pin::Units,
        };
        Ok(Self {
            value: self.value.clone(),
            dim: self.dim,
            display: Display::boxed(target.display.map_or_else(Vec::new, |d| d.list), Some(pin)),
            base: None,
        })
    }

    /// `to °C`, `to °F` (spec §7.9).
    pub(crate) fn convert_temperature(&self, scale: UnitRef) -> QResult {
        if self.value.is_complex() {
            return unit_error(Kind::Domain, "a temperature cannot be complex".to_owned());
        }
        let kelvin = dim(&[(TH, 1)]);
        if self.dim != kelvin {
            return conversion_error(self, &[(scale, 1)], &kelvin);
        }
        Ok(Self {
            value: self.value.clone(),
            dim: self.dim,
            display: Display::boxed(vec![(unit("K"), 1)], Some(Pin::Temperature(scale))),
            base: None,
        })
    }

    /// `to written`, `to best`, `to base`.
    pub(crate) fn convert_mode(&self, mode: UnitDisplay) -> Self {
        let mut q = self.clone();
        q.display = Display::boxed(self.written_list(), Some(Pin::Mode(mode)));
        q
    }
}

fn power_too_large<T>() -> Result<T, Error> {
    unit_error(
        Kind::InvalidPower,
        "a unit power would be too large".to_owned(),
    )
}

/// Checks that two operands have the same dimension (spec §7.5.1).
fn same_dimension(a: &Quantity, b: &Quantity, op: &str, uc: &UnitCtx) -> Result<(), Error> {
    if a.dim == b.dim {
        return Ok(());
    }
    let (x, y) = (dimension_text(&a.dim), dimension_text(&b.dim));
    let message = match op {
        "+" => format!("cannot add {x} and {y}"),
        "-" => format!("cannot subtract {y} from {x}"),
        "compare" => format!("cannot compare {x} and {y}"),
        _ => format!("{op} needs equal dimensions, got {x} and {y}"),
    };
    // `5 m + 1`: suggest the unit for the plain number.
    let (plain, other) = match (a.dim == DIMENSIONLESS, b.dim == DIMENSIONLESS) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return unit_error(Kind::DimensionMismatch, message),
    };
    let units = super::display::symbols_text(other.units());
    let hints = if units.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "give the number a unit, such as {} {units}",
            plain.value.brief(&uc.ctx)
        )]
    };
    Err(Error::Unit(Kind::DimensionMismatch, message, hints))
}

/// A dimension in messages: `length`, `m/s`, or `a number without units` (spec §7.10).
pub(crate) fn dimension_text(d: &Dim) -> String {
    if *d == DIMENSIONLESS {
        return "a number without units".to_owned();
    }
    if let Some(i) = single_base_dimension(d) {
        return DIMENSION_NAMES[i].to_owned();
    }
    super::display::units_text(&base_list(d), false)
}

/// Units with every power written out, for messages: `m¹`, `m²·s⁻¹`.
pub(crate) fn powers_text(list: &[(UnitRef, i32)]) -> String {
    list.iter()
        .map(|&(u, p)| {
            format!(
                "{}{}",
                u.symbol(),
                crate::syntax::render::superscript(p < 0, &p.unsigned_abs().to_string())
            )
        })
        .collect::<Vec<_>>()
        .join("·")
}
