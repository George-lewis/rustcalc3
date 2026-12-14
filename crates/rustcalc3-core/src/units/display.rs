//! How quantities are written in output (spec §7.5.3).

use super::quantity::{Quantity, Shown, UnitCtx};
use super::table::UnitRef;
use crate::number::{Ctx, Error};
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

/// A quantity in the result format with its units (spec §3.2.1, §7.5.3), and whether rounding
/// it could not be decided.
/// A value as shown after `=>` (spec §3.2.1), and the plain value (spec §5.6): a single number,
/// without `≈` and without an exact form, with its units.
pub(crate) struct ShownValue {
    pub text: String,
    pub plain: String,
    /// Rounding for display could not be decided (spec §3.1.3).
    pub marked: bool,
}

pub(crate) fn show(q: &Quantity, uc: &UnitCtx) -> Result<ShownValue, Error> {
    let shown = q.shown(uc).map_err(|e| match e {
        super::quantity::Error::Number(e) => e,
        // Choosing a display unit only fails on number errors.
        super::quantity::Error::Unit(..) => Error::domain("cannot choose a display unit"),
    })?;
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
        for part in [&mut parts.exact, &mut parts.approx].into_iter().flatten() {
            if part.contains('/') {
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
