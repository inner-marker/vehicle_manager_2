//! Reading a spreadsheet's cells as people type them (phaseplan-6.md 8b, #095): numbers with
//! thousands separators and currency signs, yes and no in their usual forms, dates in any of
//! the usual orders, times, and Excel's date numbers.
//!
//! Everything is read from text (a CSV's cells, or an `.xlsx`'s cells as the server reads
//! them) with whole-number arithmetic: no floating point.
//!
//! # Examples
//!
//! ```
//! use domain::sheet_utils::{DateOrder, number, read_date, yes_no};
//!
//! assert_eq!(number("$1,041.20").map(|n| n.text()), Some("1041.20".to_owned()));
//! assert_eq!(number("41,20 €").map(|n| n.text()), Some("41.20".to_owned()));
//! assert_eq!(yes_no("Y"), Ok(Some(true)));
//! let (date, time) = read_date("3/14/2025", DateOrder::MonthDayYear).unwrap();
//! assert_eq!((date.to_string(), time), ("2025-03-14".to_owned(), None));
//! ```

use serde::{Deserialize, Serialize};

/// A number as written: `digits` ÷ 10^`scale` (`1041.20` is 104120 and 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    /// The digits, with the sign.
    pub digits: i128,
    /// How many of them are after the point.
    pub scale: u32,
}

impl Decimal {
    /// The number as plain text with a point (`1041.20`), as the app's parsers take it.
    #[must_use]
    pub fn text(self) -> String {
        if self.scale == 0 {
            return self.digits.to_string();
        }
        let places = usize::try_from(self.scale).unwrap_or(0);
        let digits = format!(
            "{:0>width$}",
            self.digits.unsigned_abs(),
            width = places + 1
        );
        let (whole, fraction) = digits.split_at(digits.len() - places);
        let sign = if self.digits < 0 { "-" } else { "" };
        format!("{sign}{whole}.{fraction}")
    }

    /// The number rounded to `places` decimals (half away from zero), as a whole number of
    /// 10^-`places` (`41.205` to 2 places is 4121).
    #[must_use]
    pub fn rounded(self, places: u32) -> Option<i128> {
        if self.scale <= places {
            return self
                .digits
                .checked_mul(10_i128.checked_pow(places - self.scale)?);
        }
        let divisor = 10_i128.checked_pow(self.scale - places)?;
        let whole = self.digits / divisor;
        let rest = (self.digits % divisor).abs();
        Some(if rest * 2 >= divisor {
            whole + self.digits.signum()
        } else {
            whole
        })
    }

    /// This number times `other`.
    #[must_use]
    pub fn times(self, other: Self) -> Option<Self> {
        Some(Self {
            digits: self.digits.checked_mul(other.digits)?,
            scale: self.scale + other.scale,
        })
    }

    /// Whether it's more than zero.
    #[must_use]
    pub const fn is_positive(self) -> bool {
        self.digits > 0
    }
}

/// Whether `c` can be part of a number (digits, separators, a sign).
const fn numeric(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+')
}

/// A number from a cell: spaces, currency signs and codes, and a `%` around it are ignored;
/// thousands separators and a decimal comma are understood. With both `.` and `,`, the last is
/// the decimal point; a lone comma followed by exactly three digits is a thousands separator
/// (`1,041`), otherwise a decimal comma (`41,20`). `None` if it isn't a number.
#[must_use]
pub fn number(text: &str) -> Option<Decimal> {
    let squeezed: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\'' && *c != '\u{202f}')
        .collect();
    let start = squeezed.find(numeric)?;
    let end = squeezed.rfind(|c: char| c.is_ascii_digit())? + 1;
    let (before, core, after) = (&squeezed[..start], &squeezed[start..end], &squeezed[end..]);
    // Around the number: only a currency sign or code, or a percent sign.
    let decoration = |part: &str| part.chars().all(|c| !c.is_ascii_digit() && !numeric(c));
    if !decoration(before) || !decoration(after) || core.chars().any(|c| !numeric(c)) {
        return None;
    }
    let (negative, unsigned) = match core.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, core.strip_prefix('+').unwrap_or(core)),
    };
    if unsigned.contains(['-', '+']) {
        return None;
    }
    let decimal_mark = decimal_mark(unsigned);
    let mut digits = String::new();
    let mut scale = 0_u32;
    let mut after_mark = false;
    for c in unsigned.chars() {
        if Some(c) == decimal_mark {
            if after_mark {
                return None;
            }
            after_mark = true;
        } else if c.is_ascii_digit() {
            digits.push(c);
            if after_mark {
                scale += 1;
            }
        }
    }
    let value: i128 = digits.parse().ok()?;
    Some(Decimal {
        digits: if negative { -value } else { value },
        scale,
    })
}

/// Which of `.` and `,` is the decimal point in `text` (digits and separators only), if any.
fn decimal_mark(text: &str) -> Option<char> {
    let dots = text.matches('.').count();
    let commas = text.matches(',').count();
    match (dots, commas) {
        (0, 0) => None,
        (_, 0) if dots > 1 => None,
        (0, _) if commas > 1 => None,
        (_, 0) => Some('.'),
        (0, _) => {
            let after = text.rsplit(',').next().unwrap_or("");
            if after.len() == 3 && !text.starts_with("0,") && !text.starts_with(',') {
                None
            } else {
                Some(',')
            }
        }
        _ => text
            .rfind(['.', ','])
            .and_then(|at| text[at..].chars().next()),
    }
}

/// The words read as yes.
const YES_WORDS: [&str; 12] = [
    "yes", "y", "true", "t", "1", "x", "✓", "✔", "full", "ja", "oui", "sí",
];

/// The words read as no.
const NO_WORDS: [&str; 9] = [
    "no", "n", "false", "f", "0", "partial", "nein", "non", "not full",
];

/// A cell that's neither yes nor no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotYesOrNo;

/// Yes or no from a cell: `Ok(None)` when it's empty.
///
/// # Errors
///
/// [`NotYesOrNo`] when it's neither.
pub fn yes_no(text: &str) -> Result<Option<bool>, NotYesOrNo> {
    let word = text.trim().to_lowercase();
    if word.is_empty() {
        Ok(None)
    } else if YES_WORDS.contains(&word.as_str()) {
        Ok(Some(true))
    } else if NO_WORDS.contains(&word.as_str()) {
        Ok(Some(false))
    } else {
        Err(NotYesOrNo)
    }
}

/// The order a date's day, month, and year are written in (a four-digit year first is always
/// year-month-day).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DateOrder {
    /// `2025-03-14`.
    YearMonthDay,
    /// `3/14/2025`.
    MonthDayYear,
    /// `14/3/2025`, `14.03.2025`.
    DayMonthYear,
}

impl DateOrder {
    /// Every order, the usual first.
    pub const ALL: [Self; 3] = [Self::MonthDayYear, Self::DayMonthYear, Self::YearMonthDay];
}

/// The English month names and their short forms.
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// The month a word names (`Mar`, `March`, `Sept`), 1–12.
fn month_word(word: &str) -> Option<u32> {
    let word = word.trim_end_matches('.').to_lowercase();
    if word.len() < 3 {
        return None;
    }
    let position = MONTHS.iter().position(|month| word.starts_with(month))?;
    u32::try_from(position + 1).ok()
}

/// A year as written: two digits are 2000–2069 or 1970–1999.
fn year(part: &str) -> Option<i16> {
    let value: i16 = part.parse().ok()?;
    match part.len() {
        4 => Some(value),
        1 | 2 if value < 70 => Some(2000 + value),
        1 | 2 => Some(1900 + value),
        _ => None,
    }
}

/// A date and an optional time from a cell, the date's parts in `order`. `None` if it isn't
/// one (a day that doesn't exist, too, such as 31 February).
#[must_use]
pub fn read_date(
    text: &str,
    order: DateOrder,
) -> Option<(jiff::civil::Date, Option<jiff::civil::Time>)> {
    let text = text.trim();
    let (date_text, time_text) = split_date_time(text);
    let time = match time_text {
        Some(time_text) => Some(read_time(time_text)?),
        None => None,
    };
    let parts: Vec<&str> = date_text
        .split(['-', '/', '.', ' ', ','])
        .filter(|part| !part.is_empty())
        .collect();
    let [a, b, c] = parts.as_slice() else {
        return None;
    };
    let (year_number, month_number, day_number): (i16, u32, u32) =
        if let Some(month) = [a, b, c].iter().find_map(|part| month_word(part)) {
            // "Mar 14, 2025" or "14 Mar 2025": the other two are the day and the year.
            let numbers: Vec<&&str> = [a, b, c]
                .into_iter()
                .filter(|part| month_word(part).is_none())
                .collect();
            let [first, second] = numbers.as_slice() else {
                return None;
            };
            if first.len() == 4 {
                (year(first)?, month, second.parse().ok()?)
            } else {
                (year(second)?, month, first.parse().ok()?)
            }
        } else if a.len() == 4 {
            (year(a)?, b.parse().ok()?, c.parse().ok()?)
        } else {
            match order {
                DateOrder::YearMonthDay => (year(a)?, b.parse().ok()?, c.parse().ok()?),
                DateOrder::MonthDayYear => (year(c)?, a.parse().ok()?, b.parse().ok()?),
                DateOrder::DayMonthYear => (year(c)?, b.parse().ok()?, a.parse().ok()?),
            }
        };
    let month = i8::try_from(month_number).ok()?;
    let day = i8::try_from(day_number).ok()?;
    let date = jiff::civil::Date::new(year_number, month, day).ok()?;
    Some((date, time))
}

/// `text` split into its date and its time (after a space or a `T` following the date).
fn split_date_time(text: &str) -> (&str, Option<&str>) {
    if let Some(at) = text.find(':') {
        // The time starts at the last space or `T` before the first colon.
        let before = &text[..at];
        if let Some(split) = before.rfind([' ', 'T']) {
            let time = text[split + 1..].trim();
            return (text[..split].trim(), Some(time));
        }
    }
    (text, None)
}

/// A time of day from a cell: `15:30`, `15:30:45`, `3:30 PM`, `3:30pm`.
#[must_use]
pub fn read_time(text: &str) -> Option<jiff::civil::Time> {
    let lower = text.trim().to_lowercase();
    let (clock, afternoon) = if let Some(rest) = lower.strip_suffix("pm") {
        (rest.trim(), Some(true))
    } else if let Some(rest) = lower.strip_suffix("am") {
        (rest.trim(), Some(false))
    } else {
        (lower.as_str(), None)
    };
    let mut parts = clock.split(':');
    let hour: i8 = parts.next()?.trim().parse().ok()?;
    let minute: i8 = parts
        .next()
        .map_or(Some(0), |part| part.trim().parse().ok())?;
    let second: i8 = match parts.next() {
        Some(part) => part.trim().split('.').next()?.parse().ok()?,
        None => 0,
    };
    let hour = match afternoon {
        Some(true) if (1..12).contains(&hour) => hour + 12,
        Some(false) if hour == 12 => 0,
        Some(_) if !(1..=12).contains(&hour) => return None,
        _ => hour,
    };
    jiff::civil::Time::new(hour, minute, second, 0).ok()
}

/// The orders every one of `values` reads as a date in (empty cells ignored), the usual first.
/// One order: that's the file's. Several: the dates can't tell (every day 12 or under), so the
/// person is asked. None: some value isn't a date in any order.
#[must_use]
pub fn possible_orders(values: &[&str]) -> Vec<DateOrder> {
    DateOrder::ALL
        .into_iter()
        .filter(|order| {
            values
                .iter()
                .filter(|value| !value.trim().is_empty())
                .all(|value| read_date(value, *order).is_some())
        })
        .collect()
}

/// The date and time an Excel date number stands for (days since 30 December 1899, the time
/// as a fraction of a day), written as `2025-03-14 15:30` (or just the date at midnight), from
/// its decimal `text`.
#[must_use]
pub fn excel_date(text: &str) -> Option<String> {
    let serial = number(text)?;
    let minutes_per_day = Decimal {
        digits: 1440,
        scale: 0,
    };
    let minutes = serial.times(minutes_per_day)?.rounded(0)?;
    if minutes < 0 {
        return None;
    }
    let days = i32::try_from(minutes / 1440).ok()?;
    let minute_of_day = minutes % 1440;
    let start = jiff::civil::date(1899, 12, 30);
    let date = start
        .checked_add(jiff::Span::new().try_days(days).ok()?)
        .ok()?;
    if minute_of_day == 0 {
        return Some(date.to_string());
    }
    Some(format!(
        "{date} {:02}:{:02}",
        minute_of_day / 60,
        minute_of_day % 60
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> Option<String> {
        number(text).map(Decimal::text)
    }

    #[test]
    fn numbers_as_people_write_them() {
        assert_eq!(plain("48210"), Some("48210".into()));
        assert_eq!(plain("48,210"), Some("48210".into()));
        assert_eq!(plain("1,041.20"), Some("1041.20".into()));
        assert_eq!(plain("1.041,20"), Some("1041.20".into()));
        assert_eq!(plain("$41.20"), Some("41.20".into()));
        assert_eq!(plain("41,20 €"), Some("41.20".into()));
        assert_eq!(plain("USD 41.2"), Some("41.2".into()));
        assert_eq!(plain("60%"), Some("60".into()));
        assert_eq!(plain("-5.5"), Some("-5.5".into()));
        assert_eq!(plain("1 041,5"), Some("1041.5".into()));
        assert_eq!(plain("1.234.567"), Some("1234567".into()));
        assert_eq!(plain("0,5"), Some("0.5".into()));
        assert_eq!(plain("3.459"), Some("3.459".into()));
        assert_eq!(plain(""), None);
        assert_eq!(plain("n/a"), None);
        assert_eq!(plain("12abc34"), None);
        assert_eq!(plain("1-2"), None);
    }

    #[test]
    fn rounding_and_multiplying() {
        let price = number("3.459").unwrap();
        let gallons = number("11.2").unwrap();
        assert_eq!(price.times(gallons).unwrap().rounded(2), Some(3874));
        assert_eq!(number("41.205").unwrap().rounded(2), Some(4121));
        assert_eq!(number("-41.205").unwrap().rounded(2), Some(-4121));
        assert_eq!(number("41").unwrap().rounded(2), Some(4100));
        assert!(number("0.0").is_some_and(|zero| !zero.is_positive()));
    }

    #[test]
    fn yes_and_no() {
        for yes in ["Yes", "y", "TRUE", "1", "x", "✓", "Full"] {
            assert_eq!(yes_no(yes), Ok(Some(true)), "{yes}");
        }
        for no in ["No", "n", "false", "0", "Partial"] {
            assert_eq!(yes_no(no), Ok(Some(false)), "{no}");
        }
        assert_eq!(yes_no("  "), Ok(None));
        assert_eq!(yes_no("maybe"), Err(NotYesOrNo));
    }

    fn date(text: &str, order: DateOrder) -> Option<String> {
        read_date(text, order).map(|(date, time)| match time {
            Some(time) => format!("{date} {}", time.strftime("%H:%M")),
            None => date.to_string(),
        })
    }

    #[test]
    fn dates_in_each_order() {
        use DateOrder::{DayMonthYear, MonthDayYear, YearMonthDay};
        assert_eq!(date("2025-03-14", DayMonthYear), Some("2025-03-14".into()));
        assert_eq!(date("3/14/2025", MonthDayYear), Some("2025-03-14".into()));
        assert_eq!(date("14/3/2025", DayMonthYear), Some("2025-03-14".into()));
        assert_eq!(date("14.03.25", DayMonthYear), Some("2025-03-14".into()));
        assert_eq!(date("25/03/14", YearMonthDay), Some("2025-03-14".into()));
        assert_eq!(date("3/14/99", MonthDayYear), Some("1999-03-14".into()));
        assert_eq!(
            date("Mar 14, 2025", DayMonthYear),
            Some("2025-03-14".into())
        );
        assert_eq!(
            date("14 March 2025", MonthDayYear),
            Some("2025-03-14".into())
        );
        assert_eq!(
            date("2025-03-14T15:30", MonthDayYear),
            Some("2025-03-14 15:30".into())
        );
        assert_eq!(
            date("3/14/2025 3:30 PM", MonthDayYear),
            Some("2025-03-14 15:30".into())
        );
        assert_eq!(date("3/14/2025", DayMonthYear), None);
        assert_eq!(date("31/2/2025", DayMonthYear), None);
        assert_eq!(date("yesterday", MonthDayYear), None);
    }

    #[test]
    fn the_order_is_found_from_the_values() {
        use DateOrder::{DayMonthYear, MonthDayYear};
        assert_eq!(possible_orders(&["3/14/2025", "3/29/2025"]), [MonthDayYear]);
        assert_eq!(
            possible_orders(&["14/3/2025", "", "29/3/2025"]),
            [DayMonthYear]
        );
        // Every day 12 or under: either order, so ask.
        assert_eq!(
            possible_orders(&["3/4/2025", "5/6/2025"]),
            [MonthDayYear, DayMonthYear]
        );
        // ISO dates read in any order.
        assert_eq!(possible_orders(&["2025-03-14"]).len(), 3);
        assert!(possible_orders(&["3/14/2025", "14/3/2025"]).is_empty());
    }

    #[test]
    fn times() {
        let at = |text| read_time(text).map(|time| time.strftime("%H:%M").to_string());
        assert_eq!(at("15:30"), Some("15:30".into()));
        assert_eq!(at("15:30:45"), Some("15:30".into()));
        assert_eq!(at("3:30 pm"), Some("15:30".into()));
        assert_eq!(at("12:05 AM"), Some("00:05".into()));
        assert_eq!(at("12 PM"), Some("12:00".into()));
        assert_eq!(at("25:00"), None);
        assert_eq!(at("13:00 PM"), None);
    }

    #[test]
    fn excel_date_numbers() {
        assert_eq!(excel_date("45730"), Some("2025-03-14".into()));
        assert_eq!(
            excel_date("45730.645833333"),
            Some("2025-03-14 15:30".into())
        );
        assert_eq!(excel_date("-1"), None);
        assert_eq!(excel_date("soon"), None);
    }
}
