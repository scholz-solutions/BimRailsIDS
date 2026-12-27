//! How a text has to look, by the schema and the documentation of IDS.

use std::iter::Peekable;
use std::str::Chars;

/// The form of a text, from the annotation `format` or the base of a restriction.
#[derive(Clone, Copy)]
pub(crate) enum Format {
    /// Any text but an empty one.
    Filled,
    /// The name of an IFC class.
    Class,
    /// Upper case letters.
    Upper,
    /// An email address.
    Email,
    /// A number of characters.
    Count,
    /// A regular expression of XML Schema.
    Pattern,
    /// A number, also with an exponent such as `1.5E3`.
    Double,
    /// A number without an exponent.
    Decimal,
    Integer,
    Boolean,
    /// A date such as `2026-12-31`.
    Date,
    /// A date and time such as `2026-12-31T09:30:00`.
    DateTime,
    /// A time such as `09:30:00`.
    Time,
    /// A duration such as `P1Y6M`.
    Duration,
}

impl Format {
    /// Whether the text has the form.
    pub(crate) fn fits(self, text: &str) -> bool {
        match self {
            Self::Filled => !text.trim().is_empty(),
            Self::Class => {
                let is_allowed = |c: u8| c.is_ascii_uppercase() || c.is_ascii_digit();
                text.starts_with("IFC") && text.bytes().all(is_allowed)
            }
            Self::Upper => !text.is_empty() && text.bytes().all(|c| c.is_ascii_uppercase()),
            Self::Email => is_email(text),
            Self::Count => is_digits(text),
            Self::Pattern => is_pattern(text),
            Self::Double => is_double(text),
            Self::Decimal => is_decimal(text),
            Self::Integer => is_digits(text.strip_prefix(['+', '-']).unwrap_or(text)),
            Self::Boolean => matches!(text, "true" | "false" | "1" | "0"),
            Self::Date => is_date(without_zone(text)),
            Self::DateTime => {
                let parts = without_zone(text).split_once('T');
                parts.is_some_and(|(date, time)| is_date(date) && is_time(time))
            }
            Self::Time => is_time(without_zone(text)),
            Self::Duration => is_duration(text),
        }
    }

    /// What the text should have been.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Filled => "a text that is not empty",
            Self::Class => "an IFC class in upper case such as IFCWALL",
            Self::Upper => "upper case letters such as IFCLABEL",
            Self::Email => "an email address",
            Self::Count => "a number of characters such as 12",
            Self::Pattern => "a regular expression of XML Schema",
            Self::Double => "a number such as 12.5 or 1.5E3",
            Self::Decimal => "a number such as 12.5",
            Self::Integer => "an integer such as 12",
            Self::Boolean => "true or false",
            Self::Date => "a date such as 2026-12-31",
            Self::DateTime => "a date and time such as 2026-12-31T09:30:00",
            Self::Time => "a time such as 09:30:00",
            Self::Duration => "a duration such as P1Y6M",
        }
    }
}

/// Whether XML allows the character at all, even escaped.
pub(crate) fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

/// The pattern `[^@]+@[^\.]+\..+` of the schema.
fn is_email(text: &str) -> bool {
    let parts = text.split_once('@').and_then(|(name, rest)| {
        let (host, domain) = rest.split_once('.')?;
        Some(!name.is_empty() && !host.is_empty() && !domain.is_empty())
    });
    parts.unwrap_or_default() && !text.contains(['\r', '\n'])
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit())
}

fn is_decimal(text: &str) -> bool {
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    is_digits(&text.replacen('.', "", 1))
}

fn is_double(text: &str) -> bool {
    let (number, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    is_decimal(number) && Format::Integer.fits(exponent) || matches!(text, "NaN" | "+INF" | "-INF")
}

/// The text without the time zone at its end, `Z` or for example `+01:00`.
fn without_zone(text: &str) -> &str {
    let is_zone = |zone: &str| {
        let (hours, minutes) = zone.split_once(':')?;
        let (hours, minutes) = (two_digits(hours)?, two_digits(minutes)?);
        Some(minutes < 60 && hours * 60 + minutes <= 14 * 60)
    };
    if let Some(rest) = text.strip_suffix('Z') {
        return rest;
    }
    match text.rsplit_once(['+', '-']) {
        Some((rest, zone)) if is_zone(zone) == Some(true) => rest,
        _ => text,
    }
}

fn two_digits(text: &str) -> Option<u32> {
    let is_right = text.len() == 2 && is_digits(text);
    is_right.then(|| text.parse().ok())?
}

fn is_date(text: &str) -> bool {
    let mut parts = text.split('-');
    let year = parts
        .next()
        .filter(|year| year.len() == 4 && is_digits(year));
    let year = year
        .and_then(|year| year.parse::<u32>().ok())
        .unwrap_or_default();
    let month = parts.next().and_then(two_digits);
    let day = parts.next().and_then(two_digits);
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        Some(2) if is_leap => 29,
        Some(2) => 28,
        Some(4 | 6 | 9 | 11) => 30,
        Some(1..=12) => 31,
        _ => 0,
    };
    year > 0 && day.is_some_and(|day| (1..=days).contains(&day)) && parts.next().is_none()
}

fn is_time(text: &str) -> bool {
    let (time, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let mut parts = time.split(':').map(two_digits);
    let parts = (
        parts.next().flatten(),
        parts.next().flatten(),
        parts.next().flatten(),
        parts.next(),
    );
    let is_right = match parts {
        (Some(24), Some(0), Some(0), None) => fraction.bytes().all(|c| c == b'0'),
        (Some(0..24), Some(0..60), Some(0..60), None) => true,
        _ => false,
    };
    is_right && is_digits(fraction)
}

/// At least one number with its unit, in the order of the units.
fn is_duration(text: &str) -> bool {
    let is_part = |mut text: &str, units: &str| {
        for unit in units.chars() {
            if let Some((number, rest)) = text.split_once(unit)
                && is_digits(number)
            {
                text = rest;
            }
        }
        text.is_empty()
    };
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (days, time) = match text.split_once('T') {
        Some((days, time)) => (days, Some(time)),
        None => (text, None),
    };
    let time = time.map(|time| !time.is_empty() && is_part(time, "HMS"));
    match days.strip_prefix('P') {
        Some("") => time == Some(true),
        Some(days) => is_part(days, "YMD") && time != Some(false),
        None => false,
    }
}

/// Whether the text is a regular expression of XML Schema (<https://www.w3.org/TR/xmlschema-2/#regexs>).
/// Unlike others, they have no lookaround and no lazy quantifiers.
fn is_pattern(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    skip_branches(&mut chars, 0).is_some() && chars.next().is_none()
}

/// How deep groups in a regular expression may be nested, so that a wrong one cannot
/// overflow the stack.
const MAX_GROUPS: usize = 100;

/// Skips branches up to a `)` that ends them, or up to the end.
fn skip_branches(chars: &mut Peekable<Chars<'_>>, depth: usize) -> Option<()> {
    while let Some(c) = chars.next_if(|c| *c != ')') {
        match c {
            '|' => continue,
            '(' if depth < MAX_GROUPS => {
                skip_branches(chars, depth + 1)?;
                chars.next_if_eq(&')')?;
            }
            '[' => skip_class(chars)?,
            '\\' => _ = escape(chars)?,
            '(' | '?' | '*' | '+' | ']' => return None,
            _ => {}
        }
        if chars.next_if(|c| matches!(c, '?' | '*' | '+')).is_none()
            && chars.next_if_eq(&'{').is_some()
        {
            skip_quantity(chars)?;
        }
    }
    Some(())
}

/// Skips the rest of a quantifier such as `{2,5}`.
fn skip_quantity(chars: &mut Peekable<Chars<'_>>) -> Option<()> {
    let quantity = until_brace(chars)?;
    let (least, most) = quantity.split_once(',').unwrap_or((&quantity, ""));
    let is_right = is_digits(least) && (most.is_empty() || is_digits(most));
    let is_ordered = || {
        let (least, most) = (least.parse::<u64>().ok()?, most.parse::<u64>().ok()?);
        Some(least <= most)
    };
    (is_right && is_ordered() != Some(false)).then_some(())
}

/// Reads up to a `}`, which has to exist, and skips it.
fn until_brace(chars: &mut Peekable<Chars<'_>>) -> Option<String> {
    let mut text = String::new();
    while let Some(c) = chars.next_if(|c| *c != '}') {
        text.push(c);
    }
    chars.next().map(|_| text)
}

/// Skips the rest of a character class such as `[A-Z-[IO]]`.
fn skip_class(chars: &mut Peekable<Chars<'_>>) -> Option<()> {
    chars.next_if_eq(&'^');
    let mut count = 0;
    loop {
        let start = match chars.next()? {
            ']' => return (count > 0).then_some(()),
            '[' => return None,
            '-' if count > 0 && chars.next_if_eq(&'[').is_some() => {
                skip_class(chars)?;
                return chars.next_if_eq(&']').map(|_| ());
            }
            '\\' => escape(chars)?,
            c => Escape::One(c),
        };
        count += 1;
        // A `-` before the end or before a class to subtract is no range.
        let mut ahead = chars.clone();
        if ahead.next() != Some('-') || matches!(ahead.next(), Some(']' | '[')) {
            continue;
        }
        chars.next();
        let end = match chars.next()? {
            '\\' => escape(chars)?,
            c => Escape::One(c),
        };
        match (start, end) {
            (Escape::One(start), Escape::One(end)) if start <= end => {}
            _ => return None,
        }
    }
}

/// What an escape such as `\n` stands for.
enum Escape {
    One(char),
    /// Any of several characters, e.g. all digits.
    Many,
}

/// Reads what follows a `\`. Returns none if there is no such escape.
fn escape(chars: &mut Peekable<Chars<'_>>) -> Option<Escape> {
    match chars.next()? {
        'n' => Some(Escape::One('\n')),
        'r' => Some(Escape::One('\r')),
        't' => Some(Escape::One('\t')),
        's' | 'S' | 'i' | 'I' | 'c' | 'C' | 'd' | 'D' | 'w' | 'W' => Some(Escape::Many),
        'p' | 'P' => {
            chars.next_if_eq(&'{')?;
            let name = until_brace(chars)?;
            let is_block = |name: &str| {
                let mut chars = name.bytes();
                chars.all(|c| c.is_ascii_alphanumeric() || c == b'-')
            };
            let is_name = CATEGORIES.contains(&name.as_str())
                || name
                    .strip_prefix("Is")
                    .is_some_and(|it| !it.is_empty() && is_block(it));
            is_name.then_some(Escape::Many)
        }
        // XML Schema does not allow this for all of them, but a test case of buildingSMART
        // has `\/`.
        c if c.is_ascii_punctuation() => Some(Escape::One(c)),
        _ => None,
    }
}

/// The categories of Unicode that `\p{…}` can name.
const CATEGORIES: [&str; 36] = [
    "L", "Lu", "Ll", "Lt", "Lm", "Lo", "M", "Mn", "Mc", "Me", "N", "Nd", "Nl", "No", "P", "Pc",
    "Pd", "Ps", "Pe", "Pi", "Pf", "Po", "Z", "Zs", "Zl", "Zp", "S", "Sm", "Sc", "Sk", "So", "C",
    "Cc", "Cf", "Co", "Cn",
];
