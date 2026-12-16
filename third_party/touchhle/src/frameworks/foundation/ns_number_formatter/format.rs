/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Numeric patterns shared by the Objective-C and Core Foundation formatters.
//! Operate on decimal strings for integer inputs so 64-bit IDs never round
//! through the 53-bit significand of a double.

pub(super) const DECIMAL: u32 = 1;
pub(super) const CURRENCY: u32 = 2;
pub(super) const PERCENT: u32 = 3;
pub(super) const SCIENTIFIC: u32 = 4;
pub(super) const DIGIT_LIMIT: usize = 340;

#[derive(Clone)]
pub(crate) struct Symbols {
    pub decimal: &'static str,
    pub grouping: &'static str,
    pub currency: &'static str,
    pub code: &'static str,
    pub digits: usize,
    suffix: bool,
}

pub(crate) fn symbols(identifier: &str) -> Symbols {
    let identifier = identifier.split('@').next().unwrap_or_default();
    let mut parts = identifier.split(['_', '-']);
    let language = parts.next().unwrap_or_default();
    let region = parts.find(|x| x.len() == 2 || x.len() == 3);
    let (decimal, grouping) = match (language, region) {
        ("de" | "it", Some("CH")) => (".", "'"),
        ("fr" | "ru" | "sv" | "pl" | "cs" | "fi" | "nb" | "hu" | "uk", _) => (",", "\u{a0}"),
        ("es", Some("MX" | "US")) => (".", ","),
        ("pt", Some("PT")) => (",", "\u{a0}"),
        ("de" | "it" | "es" | "nl" | "da" | "pt" | "tr" | "el" | "id", _) => (",", "."),
        _ => (".", ","),
    };
    let (code, currency) = match region {
        Some("GB") => ("GBP", "£"),
        Some("JP") => ("JPY", "¥"),
        Some("CN") => ("CNY", "¥"),
        Some("TW") => ("TWD", "NT$"),
        Some("KR") => ("KRW", "₩"),
        Some("CH") => ("CHF", "CHF"),
        Some("CA") => ("CAD", "$"),
        Some("AU") => ("AUD", "$"),
        Some("NZ") => ("NZD", "$"),
        Some("HK") => ("HKD", "HK$"),
        Some("IN") => ("INR", "Rs."),
        Some("SE") => ("SEK", "kr"),
        Some("NO") => ("NOK", "kr"),
        Some("DK") => ("DKK", "kr"),
        Some("MX") => ("MXN", "$"),
        Some("BR") => ("BRL", "R$"),
        Some("RU") => ("RUB", "руб."),
        Some(
            "DE" | "ES" | "FR" | "AT" | "IT" | "PT" | "IE" | "FI" | "BE" | "NL" | "GR" | "LU"
            | "SK" | "SI",
        ) => ("EUR", "€"),
        _ => ("USD", "$"),
    };
    let digits = currency_digits(code);
    let suffix = matches!(
        language,
        "fr" | "de" | "es" | "ru" | "sv" | "fi" | "pl" | "cs" | "hu"
    ) && region != Some("CH");
    Symbols {
        decimal,
        grouping,
        currency,
        code,
        digits,
        suffix,
    }
}

pub(crate) fn currency_digits(code: &str) -> usize {
    match code {
        "JPY" | "KRW" | "VND" | "CLP" | "ISK" | "XAF" | "XOF" => 0,
        "KWD" | "BHD" | "OMR" | "JOD" | "TND" => 3,
        _ => 2,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Value {
    Integer(i128),
    Real(f64),
}

impl Value {
    pub(crate) fn real(self) -> f64 {
        match self {
            Self::Integer(i) => i as f64,
            Self::Real(v) => v,
        }
    }
}

#[derive(Clone)]
pub(super) struct Format {
    pub style: u32,
    pub decimal: String,
    pub grouping: String,
    pub currency: String,
    pub code: String,
    pub min_integer: usize,
    pub max_integer: usize,
    pub min_fraction: usize,
    pub max_fraction: usize,
    pub use_groups: bool,
    pub group_size: usize,
    pub secondary: usize,
    pub always_decimal: bool,
    pub allows_floats: bool,
    pub scale: f64,
    pub positive: (String, String),
    pub negative: (String, String),
    pub scientific: bool,
    pub exponent_digits: usize,
    pub pattern: String,
}

impl Format {
    pub fn new(style: u32, identifier: &str) -> Self {
        let s = symbols(identifier);
        let mut result = Self {
            style,
            decimal: s.decimal.into(),
            grouping: s.grouping.into(),
            currency: s.currency.into(),
            code: s.code.into(),
            min_integer: 1,
            max_integer: DIGIT_LIMIT,
            min_fraction: 0,
            max_fraction: 0,
            use_groups: false,
            group_size: 3,
            secondary: 0,
            always_decimal: false,
            allows_floats: true,
            scale: 1.0,
            positive: Default::default(),
            negative: Default::default(),
            scientific: false,
            exponent_digits: 1,
            pattern: String::new(),
        };
        let pattern = match style {
            DECIMAL => if identifier.ends_with("_IN") {
                "#,##,##0.###"
            } else {
                "#,##0.###"
            }
            .to_string(),
            CURRENCY => {
                let fraction = if s.digits == 0 {
                    String::new()
                } else {
                    format!(".{}", "0".repeat(s.digits))
                };
                if s.suffix {
                    format!("#,##0{fraction}\u{a0}¤")
                } else {
                    format!("¤#,##0{fraction}")
                }
            }
            PERCENT if s.suffix => "#,##0\u{a0}%".into(),
            PERCENT => "#,##0%".into(),
            SCIENTIFIC => "0.######E0".into(),
            _ => "0".into(),
        };
        result.set_pattern(&pattern);
        result
    }

    // Changing locales replaces defaults but preserves custom patterns, digit
    // limits and user-selected punctuation.
    pub fn change_locale(&mut self, old: &str, new: &str) {
        let before = Self::new(self.style, old);
        let after = Self::new(self.style, new);
        if self.pattern == before.pattern {
            if self.min_fraction == before.min_fraction {
                self.min_fraction = after.min_fraction;
            }
            if self.max_fraction == before.max_fraction {
                self.max_fraction = after.max_fraction;
            }
            if self.positive == before.positive {
                self.positive = after.positive;
            }
            if self.negative == before.negative {
                self.negative = after.negative;
            }
            if self.secondary == before.secondary {
                self.secondary = after.secondary;
            }
            self.pattern = after.pattern;
        }
        if self.decimal == before.decimal {
            self.decimal = after.decimal;
        }
        if self.grouping == before.grouping {
            self.grouping = after.grouping;
        }
        if self.currency == before.currency {
            self.currency = after.currency;
        }
        if self.code == before.code {
            self.code = after.code;
        }
    }

    pub fn set_pattern(&mut self, pattern: &str) {
        if pattern.len() > 4096 {
            return;
        }
        let mut quoted = false;
        let mut parts = pattern.split(|c| {
            if c == '\'' {
                quoted = !quoted;
            }
            c == ';' && !quoted
        });
        let Some((prefix, digits, suffix)) = parts.next().and_then(split_pattern) else {
            return;
        };
        let (mantissa, exponent) = digits.split_once('E').unwrap_or((digits, ""));
        let (whole, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        self.min_integer = whole.matches('0').count().min(DIGIT_LIMIT);
        self.max_integer = DIGIT_LIMIT;
        self.min_fraction = frac.matches('0').count().min(DIGIT_LIMIT);
        self.max_fraction = frac.len().min(DIGIT_LIMIT);
        self.use_groups = whole.contains(',');
        self.always_decimal = mantissa.ends_with('.');
        let mut groups = whole.rsplit(',');
        let primary = groups.next().unwrap_or_default().len();
        self.group_size = if self.use_groups { primary } else { 3 };
        self.secondary = match (groups.next(), groups.next()) {
            (Some(group), Some(_)) => group.len(),
            _ => 0,
        };
        self.scientific = !exponent.is_empty();
        self.exponent_digits = exponent.matches('0').count().clamp(1, DIGIT_LIMIT);
        self.scale = if prefix.contains('%') || suffix.contains('%') {
            100.0
        } else if prefix.contains('‰') || suffix.contains('‰') {
            1000.0
        } else {
            1.0
        };
        self.positive = (prefix.clone(), suffix.clone());
        self.negative = parts
            .next()
            .and_then(split_pattern)
            .map(|(pre, _, post)| (pre, post))
            .unwrap_or_else(|| (format!("-{prefix}"), suffix));
        self.pattern = pattern.to_owned();
    }

    fn expanded(&self, field: &str) -> String {
        field.replace("¤¤", &self.code).replace('¤', &self.currency)
    }

    fn group(&self, digits: &str) -> String {
        if !self.use_groups || self.group_size == 0 || digits.len() <= self.group_size {
            return digits.to_owned();
        }
        let secondary = if self.secondary == 0 {
            self.group_size
        } else {
            self.secondary
        };
        let mut parts = Vec::new();
        let mut remaining = digits;
        let mut size = self.group_size;
        while remaining.len() > size {
            let (before, after) = remaining.split_at(remaining.len() - size);
            parts.push(after);
            remaining = before;
            size = secondary;
        }
        parts.push(remaining);
        parts.reverse();
        parts.join(&self.grouping)
    }

    pub fn render(&self, value: Value) -> String {
        let n = value.real() * self.scale;
        if n.is_nan() {
            return "NaN".into();
        }
        let (prefix, suffix) = if n.is_sign_negative() {
            &self.negative
        } else {
            &self.positive
        };
        let prefix = self.expanded(prefix);
        let suffix = self.expanded(suffix);
        if n.is_infinite() {
            return format!("{prefix}∞{suffix}");
        }
        let precision = self.max_fraction.min(DIGIT_LIMIT);
        let exact = match value {
            Value::Integer(i)
                if self.scale.fract() == 0.0 && self.scale.abs() <= i64::MAX as f64 =>
            {
                i.checked_mul(self.scale as i128).map(|v| v.unsigned_abs())
            }
            _ => None,
        };
        let mut exponent = String::new();
        let numeric = if self.scientific {
            let number = format!("{:.*E}", precision, n.abs());
            let (base, power) = number.split_once('E').unwrap();
            let power: i32 = power.parse().unwrap_or_default();
            let sign = if power < 0 { "-" } else { "" };
            exponent = format!(
                "E{sign}{:0width$}",
                power.unsigned_abs(),
                width = self.exponent_digits
            );
            base.to_string()
        } else if let Some(num) = exact {
            num.to_string()
        } else {
            let shortest = n.abs().to_string();
            if shortest
                .split_once('.')
                .is_some_and(|(_, fractional)| fractional.len() > precision)
            {
                format!("{:.*}", precision, n.abs())
            } else {
                shortest
            }
        };
        let (whole, fraction) = numeric.split_once('.').unwrap_or((&numeric, ""));
        let mut digits = &whole[whole.len().saturating_sub(self.max_integer)..];
        let mut fraction = fraction.trim_end_matches('0').to_owned();
        if fraction.len() < self.min_fraction {
            fraction.push_str(&"0".repeat(self.min_fraction - fraction.len()));
        }
        if digits == "0" && self.min_integer == 0 && !fraction.is_empty() {
            digits = "";
        }
        let zeros = "0".repeat(self.min_integer.saturating_sub(digits.len()));
        let group = self.group(&format!("{zeros}{digits}"));
        let separator = if self.always_decimal || !fraction.is_empty() {
            self.decimal.as_str()
        } else {
            ""
        };
        format!("{prefix}{group}{separator}{fraction}{exponent}{suffix}")
    }

    // Return the byte offset of the last consumed character. Core Foundation
    // converts that offset to a UTF-16 count in the caller's selected range.
    pub fn parse(&self, input: &str, integers_only: bool) -> Option<(Value, usize)> {
        let candidate = input.trim_start();
        let trimmed = input.len() - candidate.len();
        let mut negative = false;
        let mut body = candidate;
        let mut suffix = String::new();
        for (neg, pair) in [(true, &self.negative), (false, &self.positive)] {
            let prefix = self.expanded(&pair.0);
            if prefix.is_empty() {
                continue;
            }
            if let Some(rest) = candidate.strip_prefix(&prefix) {
                negative = neg;
                body = rest;
                suffix = self.expanded(&pair.1);
                break;
            }
        }
        if body.len() == candidate.len() {
            if let Some(rest) = body.strip_prefix(['-', '\u{2212}']) {
                negative = true;
                body = rest;
            } else if let Some(rest) = body.strip_prefix('+') {
                body = rest;
            }
            if let Some(rest) = body.strip_prefix(&self.expanded(&self.positive.0)) {
                body = rest;
            }
            suffix = self.expanded(&self.positive.1);
        }

        let mut decimal_seen = false;
        let mut digits = String::new();
        let allow_fraction = self.allows_floats && !integers_only;
        let mut have_digit = false;
        let mut last_digit = false;
        while !body.is_empty() {
            let b = body.as_bytes()[0];
            if b.is_ascii_digit() {
                digits.push(b as char);
                body = &body[1..];
                have_digit = true;
                last_digit = true;
            } else if allow_fraction
                && !decimal_seen
                && !self.decimal.is_empty()
                && body.starts_with(&self.decimal)
            {
                digits.push('.');
                body = &body[self.decimal.len()..];
                decimal_seen = true;
                last_digit = false;
            } else if self.use_groups
                && !decimal_seen
                && last_digit
                && !self.grouping.is_empty()
                && body
                    .strip_prefix(&self.grouping)
                    .and_then(|s| s.as_bytes().first())
                    .is_some_and(u8::is_ascii_digit)
            {
                body = &body[self.grouping.len()..];
                last_digit = false;
            } else {
                break;
            }
        }
        if !have_digit {
            return None;
        }
        if allow_fraction && body.starts_with(['E', 'e']) {
            let mut end = 1;
            if matches!(body.as_bytes().get(end), Some(b'+' | b'-')) {
                end += 1;
            }
            let start = end;
            while body.as_bytes().get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if end > start {
                digits.push_str(&body[..end]);
                body = &body[end..];
            }
        }
        if !suffix.is_empty() {
            body = body.strip_prefix(&suffix)?;
        }
        let used = trimmed + candidate.len() - body.len();
        if negative {
            digits.insert(0, '-');
        }
        if self.scale == 1.0 {
            if let Ok(n) = digits.parse::<i128>() {
                return Some((Value::Integer(n), used));
            }
        }
        let value = digits.parse::<f64>().ok()? / self.scale;
        if !value.is_finite() {
            return None;
        }
        Some((Value::Real(value), used))
    }
}

// The number skeleton is ASCII. Quoted affixes, including literal digits
// or semicolons, are kept separate from the digit and grouping rules.
fn split_pattern(pattern: &str) -> Option<(String, &str, String)> {
    let mut quoted = false;
    let low = pattern.char_indices().find_map(|(i, c)| {
        if c == '\'' {
            quoted = !quoted;
        }
        (!quoted && matches!(c, '0' | '#')).then_some(i)
    })?;
    let high = low
        + pattern[low..]
            .bytes()
            .take_while(|b| matches!(b, b'0' | b'#' | b',' | b'.' | b'E' | b'+'))
            .count();
    let unquote = |part: &str| {
        let mut result = String::new();
        let mut iter = part.chars().peekable();
        while let Some(c) = iter.next() {
            if c != '\'' {
                result.push(c);
            } else if iter.peek() == Some(&'\'') {
                iter.next();
                result.push('\'');
            }
        }
        result
    };
    Some((
        unquote(&pattern[..low]),
        &pattern[low..high],
        unquote(&pattern[high..]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::{Integer, Real};

    #[test]
    fn grouping_does_not_round_large_integers() {
        let mut f = Format::new(DECIMAL, "en_US");
        let large = Integer(u64::MAX as i128);
        let text = "18,446,744,073,709,551,615";
        assert_eq!(f.render(large), text);
        assert_eq!(f.parse(text, false), Some((large, text.len())));
        f.grouping = " ".into();
        f.secondary = 2;
        assert_eq!(f.render(Integer(-123456789)), "-12 34 56 789");
    }

    #[test]
    fn patterns_and_separators() {
        let mut f = Format::new(DECIMAL, "de_DE");
        assert_eq!(f.render(Real(-12345.6787)), "-12.345,679");
        f.set_pattern("'x; '000.00;[000.00]");
        assert_eq!(f.render(Real(0.5)), "x; 000,50");
        assert_eq!(f.render(Real(-4.25)), "[004,25]");
        assert_eq!(f.parse("[004,25]", false), Some((Real(-4.25), 8)));
        f.set_pattern("0.0##E00");
        assert_eq!(f.render(Real(0.00035)), "3,5E-04");
        assert_eq!(f.parse("3,5E-04s", false), Some((Real(0.00035), 7)));
        assert_eq!(f.parse("  54,12", true), Some((Integer(54), 4)));
        assert_eq!(f.parse("E9", false), None);
        assert_eq!(f.parse("1e", false), Some((Integer(1), 1)));
        assert_eq!(f.parse("-", false), None);
    }

    #[test]
    fn scaling_and_currency() {
        let p = Format::new(PERCENT, "en_US");
        assert_eq!(p.render(Real(0.24)), "24%");
        assert_eq!(p.parse("24%", false), Some((Real(0.24), 3)));
        let f = Format::new(CURRENCY, "fr_FR");
        let text = "1\u{a0}000,50\u{a0}€";
        assert_eq!(f.render(Real(1000.5)), text);
        assert_eq!(f.parse(text, false), Some((Real(1000.5), text.len())));
        assert_eq!(
            Format::new(CURRENCY, "ja_JP").render(Integer(1000)),
            "¥1,000"
        );
    }
}
