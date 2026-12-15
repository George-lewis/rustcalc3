//! How quantities are written in output (spec §7.5.3).

use super::quantity::{Quantity, Shown, UnitCtx};
use super::table::UnitRef;
use crate::number::{Ctx, Error, Number};
use crate::syntax::render::superscript;

fn power_text(p: i32) -> String {
    if p == 1 {
        String::new()
    } else {
        superscript(p < 0, &p.unsigned_abs().to_string())
    }
}

/// A unit's name in output: its symbol, or its long name for an uncommon prefixed unit.
fn name(u: UnitRef, plural: bool) -> String {
    if u.shown_as_symbol() {
        u.symbol()
    } else {
        u.long_name(plural).unwrap_or_else(|| u.symbol())
    }
}

/// A unit list as text: `kg·m²/(s³·A)`, `m⁻¹` (spec §7.5.3). Spelled-out names in the numerator
/// are plural if `plural`.
pub(crate) fn units_text(list: &[(UnitRef, i32)], plural: bool) -> String {
    list_text(list, &|u, plural| name(u, plural), plural)
}

/// A unit list written with symbols only, for messages: `mi/gal`, `km/h`.
pub(crate) fn symbols_text(list: &[(UnitRef, i32)]) -> String {
    list_text(list, &|u, _| u.symbol(), false)
}

/// A unit list in words, for messages: `mile per gallon`, `meter per second squared`. A unit
/// without a long name keeps its symbol.
pub(crate) fn words_text(list: &[(UnitRef, i32)]) -> String {
    let word = |u: UnitRef, p: i32| {
        let name = u.long_name(false).unwrap_or_else(|| u.symbol());
        match p.unsigned_abs() {
            1 => name,
            2 => format!("{name} squared"),
            3 => format!("{name} cubed"),
            n => format!("{name} to the power {n}"),
        }
    };
    let above: Vec<String> = list
        .iter()
        .filter(|(_, p)| *p > 0)
        .map(|&(u, p)| word(u, p))
        .collect();
    let below: Vec<String> = list
        .iter()
        .filter(|(_, p)| *p < 0)
        .map(|&(u, p)| word(u, p))
        .collect();
    let mut text = above.join(" ");
    if !below.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str("per ");
        text.push_str(&below.join(" "));
    }
    text
}

fn list_text(
    list: &[(UnitRef, i32)],
    name: &dyn Fn(UnitRef, bool) -> String,
    plural: bool,
) -> String {
    let positive: Vec<String> = list
        .iter()
        .filter(|(_, p)| *p > 0)
        .map(|&(u, p)| format!("{}{}", name(u, plural), power_text(p)))
        .collect();
    let negative: Vec<(UnitRef, i32)> = list.iter().copied().filter(|(_, p)| *p < 0).collect();
    if positive.is_empty() {
        return negative
            .iter()
            .map(|&(u, p)| format!("{}{}", name(u, plural), power_text(p)))
            .collect::<Vec<_>>()
            .join("·");
    }
    let mut text = positive.join("·");
    if !negative.is_empty() {
        let below: Vec<String> = negative
            .iter()
            .map(|&(u, p)| format!("{}{}", name(u, false), power_text(-p)))
            .collect();
        text.push('/');
        if below.len() == 1 {
            text.push_str(&below[0]);
        } else {
            text.push('(');
            text.push_str(&below.join("·"));
            text.push(')');
        }
    }
    text
}

/// The text after a number: ` km/h`, `°`, or nothing.
fn suffix(list: &[(UnitRef, i32)], plural: bool) -> String {
    let text = units_text(list, plural);
    if text.is_empty() || text.starts_with('°') {
        text
    } else {
        format!(" {text}")
    }
}

/// The unit text for a shown value: units, a multiple, or a temperature scale.
fn shown_suffix(shown: &Shown, plural: bool) -> String {
    match shown {
        Shown::List(list) => suffix(list, plural),
        Shown::Multiple { number, text, list } => {
            format!(" × {text}{}", suffix(list, !number.is_exactly_one()))
        }
        Shown::Temperature(u) => format!(" {}", u.symbol()),
    }
}

/// A value as shown after `=>` (spec §3.2.1), and the plain value (spec §5.6): a single number,
/// without `≈` and without an exact form, with its units.
pub(crate) struct ShownValue {
    pub text: String,
    pub plain: String,
    /// Rounding for display could not be decided (spec §3.1.3).
    pub marked: bool,
}

/// The display unit of a quantity (spec §7.5.2).
fn shown_unit(q: &Quantity, uc: &UnitCtx) -> Result<Shown, Error> {
    q.shown(uc).map_err(|e| match e {
        super::quantity::Error::Number(e) => e,
        // Choosing a display unit only fails on number errors.
        super::quantity::Error::Unit(..) => Error::domain("cannot choose a display unit"),
    })
}

/// The plain value (spec §5.6) for `{ans}` in a prompt (spec §5.10), the number in at most
/// `width` display columns where it can be. The units and the base prefix are always shown in
/// full, and do not count. A number that does not fit is rounded to fewer significant digits, first in the usual
/// notation, then in scientific notation. If not even one digit fits, it is one digit in
/// scientific notation, wider than `width`: the exponent sets the size of the number, and is
/// never dropped. A number in another base is handled by [`within_radix`]. A width of 0 means no
/// limit.
pub(crate) fn show_within(q: &Quantity, uc: &UnitCtx, width: usize) -> Result<String, Error> {
    use unicode_width::UnicodeWidthStr as _;
    let plain = show(q, uc)?.plain;
    if width == 0 {
        return Ok(plain);
    }
    let shown = shown_unit(q, uc)?;
    let radix = q.base.unwrap_or(uc.base);
    if radix != 10 && q.is_dimensionless() && matches!(&shown, Shown::List(list) if list.is_empty())
    {
        return within_radix(&q.value, &plain, radix, uc, width);
    }
    let n = q.in_shown(&shown, &uc.ctx)?;
    let suffix = shown_suffix(&shown, !n.is_exactly_one());
    // `(3 + 4i) Ω`, as in the full display; the parentheses do not count.
    let wrap = |number: String| {
        if n.is_complex() && !suffix.is_empty() && number.contains(' ') {
            format!("({number}){suffix}")
        } else {
            format!("{number}{suffix}")
        }
    };
    if plain
        .strip_suffix(suffix.as_str())
        .map(|number| {
            number
                .strip_prefix('(')
                .and_then(|n| n.strip_suffix(')'))
                .filter(|_| n.is_complex())
                .unwrap_or(number)
        })
        .is_some_and(|number| number.width() <= width)
    {
        return Ok(plain);
    }
    // A complex number: the two parts share the width; ` + ` and `i` do not count.
    if n.is_complex() {
        let (re, im) = n.re_im();
        if re.is_exactly_zero() {
            return Ok(wrap(Number::rectangular(
                None,
                &fit_decimal(&im, uc, width)?,
            )));
        }
        let im = fit_decimal(&im, uc, width.div_ceil(2))?;
        let re = Some(fit_decimal(&re, uc, width / 2)?);
        return Ok(wrap(Number::rectangular(re.as_deref(), &im)));
    }
    Ok(wrap(fit_decimal(&n, uc, width)?))
}

/// A real number in at most `width` columns where it can be: fewer significant digits, then
/// scientific notation; one digit in scientific notation if nothing fits.
fn fit_decimal(n: &Number, uc: &UnitCtx, width: usize) -> Result<String, Error> {
    use unicode_width::UnicodeWidthStr as _;
    let width = width.max(1);
    // A number of p significant digits takes at least p columns.
    let most = uc
        .style
        .precision
        .min(u32::try_from(width).unwrap_or(u32::MAX));
    for precision in (1..=most).rev() {
        for scientific in [false, true] {
            let number = n.compact(precision, scientific, uc.style.power, &uc.ctx)?;
            if number.width() <= width {
                return Ok(number);
            }
        }
    }
    n.compact(1, true, uc.style.power, &uc.ctx)
}

/// A number in another base, whose plain text is `plain` (`-0xff`, `16'0.55`), in at most
/// `width` columns where it can be. The base prefix is always shown, and does not count. A
/// number that does not fit is rounded to fewer significant digits in that base, first in the
/// usual form, then in scientific notation (`0x1×16¹⁶`). If not even one digit fits, it is one
/// digit in scientific notation, wider than `width`.
fn within_radix(
    x: &Number,
    plain: &str,
    radix: u32,
    uc: &UnitCtx,
    width: usize,
) -> Result<String, Error> {
    if digits_width(plain) <= width {
        return Ok(plain.to_owned());
    }
    let most = uc
        .style
        .precision
        .min(u32::try_from(width).unwrap_or(u32::MAX));
    for precision in (1..=most).rev() {
        for scientific in [false, true] {
            let text = x.compact_in_radix(radix, precision, scientific, &uc.ctx)?;
            if digits_width(&text) <= width {
                return Ok(text);
            }
        }
    }
    x.compact_in_radix(radix, 1, true, &uc.ctx)
}

/// The columns of a number in another base that count against a width: all but its base
/// prefix (`0x`, `16'`).
fn digits_width(text: &str) -> usize {
    use unicode_width::UnicodeWidthStr as _;
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let prefix = if ["0x", "0o", "0b"].iter().any(|p| unsigned.starts_with(p)) {
        2
    } else {
        unsigned.find('\'').map_or(0, |i| i + 1)
    };
    text.width() - prefix
}

pub(crate) fn show(q: &Quantity, uc: &UnitCtx) -> Result<ShownValue, Error> {
    let shown = shown_unit(q, uc)?;
    // A dimensionless value without units is shown in its own base, or the `base` setting
    // (spec §3.2.3). Values with units are always decimal.
    let radix = q.base.unwrap_or(uc.base);
    if radix != 10 && q.is_dimensionless() && matches!(&shown, Shown::List(list) if list.is_empty())
    {
        let r = q.value.in_radix(radix, uc.style.precision, &uc.ctx)?;
        let text = if r.rounded || q.value.is_marked() {
            format!("≈ {}", r.text)
        } else {
            r.text.clone()
        };
        return Ok(ShownValue {
            text,
            plain: r.text,
            marked: r.marked,
        });
    }
    let n = q.in_shown(&shown, &uc.ctx)?.marked_if(q.value.is_marked());
    let mut parts = n.parts(uc.style, &uc.ctx)?;
    let plural = !n.is_exactly_one();
    let suffix = shown_suffix(&shown, plural);
    // A unit directly after a fraction would read back as dividing by a quantity literal:
    // `3/4 m` is 3 ÷ (4 m). So a fraction before a unit is parenthesized (spec §7.5.3).
    if !suffix.is_empty() && !matches!(shown, Shown::Multiple { .. }) {
        // So is a complex number of more than one piece: `(3 + 4i) Ω`, `(5∠53.13°) Ω`, but
        // `2i m` (spec §3.10.4).
        let complex = n.is_complex();
        for part in [&mut parts.exact, &mut parts.approx].into_iter().flatten() {
            if part.contains('/') || complex && (part.contains(' ') || part.contains('∠')) {
                *part = format!("({part})");
            }
        }
    }
    // The plain value is the exact decimal or fraction if there is one and nothing was
    // rounded; otherwise the rounded decimal.
    let plain = match (&parts.exact, &parts.approx) {
        (_, Some(a)) => format!("{a}{suffix}"),
        (Some(e), None) => format!("{e}{suffix}"),
        (None, None) => String::new(),
    };
    Ok(ShownValue {
        text: parts.join(&suffix),
        plain,
        marked: parts.marked,
    })
}

/// A short rendering for messages, in the written units: `5 km`, `≈ 0.84`.
pub(crate) fn brief(q: &Quantity, ctx: &Ctx) -> String {
    let list = &q.display.list;
    if list.is_empty() {
        return q.value.brief(ctx);
    }
    let Ok(n) = q.in_shown(&Shown::List(list.clone()), ctx) else {
        return q.value.brief(ctx);
    };
    format!("{}{}", n.brief(ctx), suffix(list, !n.is_exactly_one()))
}
