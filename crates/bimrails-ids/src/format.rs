//! How a text has to look, by the schema and the documentation of IDS.

use std::cmp::Ordering;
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
    /// The address of something, also a relative one.
    Uri,
    /// A number of characters.
    Count,
    /// A regular expression of XML Schema.
    Pattern,
    /// A number, also with an exponent such as `1.5E3`.
    Double,
    /// A number without an exponent.
    Decimal,
    Integer,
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
        let text = self.trim(text);
        match self {
            Self::Filled => !text.trim().is_empty(),
            Self::Class => {
                let is_allowed = |c: u8| c.is_ascii_uppercase() || c.is_ascii_digit();
                text.starts_with("IFC") && text.bytes().all(is_allowed)
            }
            Self::Upper => !text.is_empty() && text.bytes().all(|c| c.is_ascii_uppercase()),
            Self::Email => is_email(text),
            Self::Uri => is_uri(text),
            Self::Count => is_digits(text),
            Self::Pattern => is_pattern(text),
            Self::Double => is_double(text),
            Self::Decimal => is_decimal(text),
            Self::Integer => is_digits(text.strip_prefix(['+', '-']).unwrap_or(text)),
            Self::Date => is_date(without_zone(text)),
            Self::DateTime => {
                let parts = without_zone(text).split_once('T');
                parts.is_some_and(|(date, time)| is_date(date) && is_time(time))
            }
            Self::Time => is_time(without_zone(text)),
            Self::Duration => is_duration(text),
        }
    }

    /// The text without the white space that XML Schema ignores around it. Around a date, it
    /// is a mistake all the same, because libxml2 does not accept it.
    fn trim(self, text: &str) -> &str {
        match self {
            Self::Uri | Self::Count => text.trim_ascii(),
            _ => text,
        }
    }

    /// How the first value can compare to the second one, by the rules of XML Schema.
    ///
    /// There are several results if the order is open: 30 days can be less or more than a
    /// month. There is none if the form has no order, or if a text does not have it.
    pub(crate) fn orders(self, one: &str, other: &str) -> Vec<Ordering> {
        if !self.fits(one) || !self.fits(other) {
            return Vec::new();
        }
        let (one, other) = (self.trim(one), self.trim(other));
        let orders = match self {
            Self::Double => {
                let numbers = one.parse::<f64>().ok().zip(other.parse::<f64>().ok());
                numbers.and_then(|(one, other)| Some(vec![one.partial_cmp(&other)?]))
            }
            Self::Count | Self::Decimal | Self::Integer => Some(vec![compare_decimals(one, other)]),
            Self::Date | Self::DateTime | Self::Time => compare_moments(one, other),
            Self::Duration => compare_durations(one, other),
            Self::Filled | Self::Class | Self::Upper | Self::Email | Self::Uri | Self::Pattern => {
                None
            }
        };
        orders.unwrap_or_default()
    }

    /// What the text should have been.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Filled => "a text that is not empty",
            Self::Class => "an IFC class in upper case such as IFCWALL",
            Self::Upper => "upper case letters such as IFCLABEL",
            Self::Email => "an email address",
            Self::Uri => "an address such as https://example.com/wall",
            Self::Count => "a number of characters such as 12",
            Self::Pattern => {
                "a regular expression of XML Schema, which has no `(?:…)`, `(?=…)`, `*?` or `\\b`"
            }
            Self::Double => "a number such as 12.5 or 1.5E3",
            Self::Decimal => "a number such as 12.5",
            Self::Integer => "an integer such as 12",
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
        let is_line = !domain.is_empty() && !domain.contains(['\r', '\n']);
        Some(!name.is_empty() && !host.is_empty() && is_line)
    });
    parts.unwrap_or_default()
}

/// Whether the text is a reference by RFC 3986 (<https://www.rfc-editor.org/rfc/rfc3986>).
/// XML Schema also allows characters that a program has to escape before it uses the address,
/// such as spaces and umlauts.
fn is_uri(text: &str) -> bool {
    let is_escape = |rest: &str| {
        let digits = rest.as_bytes().get(..2);
        digits.is_some_and(|it| it.iter().all(u8::is_ascii_hexdigit))
    };
    let (text, fragment) = text.split_once('#').unwrap_or((text, ""));
    let (path, query) = text.split_once('?').unwrap_or((text, ""));
    // A `:` in the first part of the path ends the scheme.
    let (scheme, path) = match path.split_once(':') {
        Some((scheme, rest)) if !scheme.contains('/') => (scheme, rest),
        _ => ("a", path),
    };
    let is_scheme = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    let (host, path) = match path.strip_prefix("//") {
        Some(rest) => rest.split_at(rest.find('/').unwrap_or(rest.len())),
        None => ("", path),
    };
    let (user, host) = host.rsplit_once('@').unwrap_or(("", host));
    // An address of IPv6 is in brackets, because it contains colons.
    let (host, port) = match host.strip_prefix('[').map(|rest| rest.split_once(']')) {
        Some(None) => return false,
        Some(Some((_, port))) => ("", port),
        None => host.split_at(host.find(':').unwrap_or(host.len())),
    };
    let port = port
        .strip_prefix(':')
        .unwrap_or(if port.is_empty() { "0" } else { "a" });
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(is_scheme)
        && is_digits(port)
        && !user.contains('@')
        && [user, host, path, query]
            .iter()
            .all(|it| !it.contains(['[', ']']))
        && !fragment.contains('#')
        && text.split('%').skip(1).all(is_escape)
        && fragment.split('%').skip(1).all(is_escape)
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

/// Compares numbers without an exponent, however many digits they have.
fn compare_decimals(one: &str, other: &str) -> Ordering {
    let parts = |text: &str| {
        let is_negative = text.starts_with('-');
        let text = text.trim_start_matches(['+', '-']);
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let whole = whole.trim_start_matches('0').to_owned();
        let size = (
            whole.len(),
            whole,
            fraction.trim_end_matches('0').to_owned(),
        );
        (is_negative && size != Default::default(), size)
    };
    match (parts(one), parts(other)) {
        ((false, one), (false, other)) => one.cmp(&other),
        ((true, one), (true, other)) => other.cmp(&one),
        ((is_negative, _), _) => {
            if is_negative {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        }
    }
}

/// The number of days from 1 March of the year 0 to the first of a month, which is counted
/// from January of that year.
fn days_before(month: i128) -> i128 {
    // Years that start in March have the leap day at their end.
    let (year, month) = ((month - 2).div_euclid(12), (month - 2).rem_euclid(12));
    let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    year * 365 + leap_days + (month * 153 + 2) / 5
}

const DAY: i128 = 24 * 60 * 60;

/// A date or time.
struct Moment<'a> {
    /// Counted in Greenwich if there is a time zone.
    seconds: i128,
    /// The digits after the point.
    fraction: &'a str,
    has_zone: bool,
}

impl<'a> Moment<'a> {
    /// `text` has the form of a date, a time or both.
    fn new(text: &'a str) -> Option<Self> {
        let numbers = |text: &str, separator| {
            let mut parts = text.split(separator).map(str::parse);
            let mut next = || parts.next()?.ok();
            Some::<[i128; 3]>([next()?, next()?, next().unwrap_or(0)])
        };
        let local = without_zone(text);
        let zone = &text[local.len()..];
        let (date, time) = match local.split_once('T') {
            Some(parts) => parts,
            None if local.contains(':') => ("", local),
            None => (local, ""),
        };
        let mut seconds = 0;
        if !date.is_empty() {
            let [year, month, day] = numbers(date, '-')?;
            seconds += (days_before(year * 12 + month - 1) + day) * DAY;
        }
        let (time, fraction) = time.split_once('.').unwrap_or((time, ""));
        if !time.is_empty() {
            let [hours, minutes, rest] = numbers(time, ':')?;
            let own = (hours * 60 + minutes) * 60 + rest;
            // Without a date, 24:00:00 is the same as 00:00:00.
            seconds += if date.is_empty() { own % DAY } else { own };
        }
        if let Some(ahead) = zone.strip_prefix(['+', '-']) {
            let [hours, minutes, _] = numbers(ahead, ':')?;
            let ahead = (hours * 60 + minutes) * 60;
            seconds -= if zone.starts_with('-') { -ahead } else { ahead };
        }
        Some(Self {
            seconds,
            fraction: fraction.trim_end_matches('0'),
            has_zone: !zone.is_empty(),
        })
    }
}

/// Without a time zone, a moment can be up to 14 hours earlier or later than one with it.
fn compare_moments(one: &str, other: &str) -> Option<Vec<Ordering>> {
    let (one, other) = (Moment::new(one)?, Moment::new(other)?);
    let shifts: &[i128] = if one.has_zone == other.has_zone {
        &[0]
    } else {
        &[-14 * 60 * 60, 14 * 60 * 60]
    };
    let compare = |shift: &i128| {
        let one = (one.seconds + shift, one.fraction);
        one.cmp(&(other.seconds, other.fraction))
    };
    Some(shifts.iter().map(compare).collect())
}

/// Compares durations by what they add to four dates (<https://www.w3.org/TR/xmlschema-2/#duration-order>),
/// because months have different lengths.
fn compare_durations(one: &str, other: &str) -> Option<Vec<Ordering>> {
    let parts = |text: &str| {
        let (mut months, mut seconds, mut number) = (0_i128, 0_i128, 0_i128);
        let mut is_time = false;
        for c in text.chars() {
            let unit = match (c, is_time) {
                ('0'..='9', _) => {
                    let digit = i128::from(c.to_digit(10)?);
                    number = number.checked_mul(10)?.checked_add(digit)?;
                    continue;
                }
                ('Y', _) => (12, 0),
                ('M', false) => (1, 0),
                ('D', _) => (0, DAY),
                ('H', _) => (0, 60 * 60),
                ('M', true) => (0, 60),
                ('S', _) => (0, 1),
                _ => {
                    is_time |= c == 'T';
                    continue;
                }
            };
            months = months.checked_add(number.checked_mul(unit.0)?)?;
            seconds = seconds.checked_add(number.checked_mul(unit.1)?)?;
            number = 0;
        }
        let sign = if text.starts_with('-') { -1 } else { 1 };
        // Longer ones could overflow below.
        let limit = i128::from(u64::MAX);
        (months < limit && seconds < limit).then_some((months * sign, seconds * sign))
    };
    let (one, other) = (parts(one)?, parts(other)?);
    let starts = [(1696, 9), (1697, 2), (1903, 3), (1903, 7)].into_iter();
    let orders = starts.map(|(year, month)| {
        let start = year * 12 + month - 1;
        let end = |(months, seconds): (i128, i128)| days_before(start + months) * DAY + seconds;
        end(one).cmp(&end(other))
    });
    Some(orders.collect())
}

/// Whether the text is a regular expression of XML Schema (<https://www.w3.org/TR/xmlschema-2/#regexs>).
/// Unlike others, they have no lookaround and no lazy quantifiers.
fn is_pattern(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    skip_branches(&mut chars, 0).is_some() && chars.next().is_none()
}

/// How deep groups and classes in a regular expression may be nested, so that a wrong one cannot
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
            '[' => skip_class(chars, depth)?,
            '\\' => _ = escape(chars)?,
            '(' | '?' | '*' | '+' | '{' | ']' => return None,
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
fn skip_class(chars: &mut Peekable<Chars<'_>>, depth: usize) -> Option<()> {
    chars.next_if_eq(&'^');
    let mut count = 0;
    loop {
        let start = match chars.next()? {
            ']' => return (count > 0).then_some(()),
            '[' => return None,
            '-' if count > 0 && depth < MAX_GROUPS && chars.next_if_eq(&'[').is_some() => {
                skip_class(chars, depth + 1)?;
                return chars.next_if_eq(&']').map(|_| ());
            }
            '\\' => escape(chars)?,
            c => Escape::One(c),
        };
        count += 1;
        // A `-` after several characters such as `\d`, before the end or before a class to
        // subtract is no range.
        let mut ahead = chars.clone();
        if matches!(start, Escape::Many)
            || ahead.next() != Some('-')
            || matches!(ahead.next(), Some(']' | '['))
        {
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
