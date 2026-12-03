//! Journal date compatibility over maintained civil-time and timezone libraries.
//!
//! Stored dates predate this module: their year range, leap-second representation,
//! and 0/3/6/9-digit fractional formatting are part of authenticated payloads.
//! `time` supplies wide-range calendar arithmetic; Jiff supplies timezone rules.

use std::{cmp::Ordering, fmt, marker::PhantomData, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use time::{Month, OffsetDateTime, PrimitiveDateTime, UtcOffset};

const MIN_YEAR: i32 = -262_143;
const MAX_YEAR: i32 = 262_142;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseError;

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid or out-of-range date and time")
    }
}
impl std::error::Error for ParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Utc;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedOffset(i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalResult<T> {
    None,
    Single(T),
    Ambiguous(T, T),
}
impl<T> LocalResult<T> {
    pub fn single(self) -> Option<T> {
        match self {
            Self::Single(value) => Some(value),
            _ => None,
        }
    }
    pub fn earliest(self) -> Option<T> {
        match self {
            Self::Single(value) | Self::Ambiguous(value, _) => Some(value),
            Self::None => None,
        }
    }
    pub fn unwrap(self) -> T {
        self.single().expect("unambiguous valid date and time")
    }
}

pub trait Datelike {
    fn year(&self) -> i32;
    fn month(&self) -> u32;
    fn day(&self) -> u32;
}
pub trait Timelike: Sized {
    fn hour(&self) -> u32;
    fn minute(&self) -> u32;
    fn second(&self) -> u32;
    fn nanosecond(&self) -> u32;
    fn with_nanosecond(&self, nanos: u32) -> Option<Self>;
}

pub trait TimeZone: Copy + fmt::Debug + Eq {
    fn offset_at(&self, instant: OffsetDateTime) -> UtcOffset;
    #[allow(clippy::wrong_self_convention)]
    fn from_local_datetime(&self, civil: &NaiveDateTime) -> LocalResult<DateTime<Self>>;
    fn with_ymd_and_hms(
        &self,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> LocalResult<DateTime<Self>> {
        match NaiveDate::from_ymd_opt(year, month, day)
            .and_then(|date| date.and_hms_opt(hour, minute, second))
        {
            Some(civil) => self.from_local_datetime(&civil),
            None => LocalResult::None,
        }
    }
}

impl Utc {
    pub fn now() -> DateTime<Self> {
        DateTime::new(OffsetDateTime::now_utc(), false)
    }
}
impl Local {
    pub fn now() -> DateTime<Self> {
        Utc::now().with_timezone(&Self)
    }
}
impl TimeZone for Utc {
    fn offset_at(&self, _: OffsetDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
    fn from_local_datetime(&self, civil: &NaiveDateTime) -> LocalResult<DateTime<Self>> {
        LocalResult::Single(civil.and_utc())
    }
}
impl TimeZone for FixedOffset {
    fn offset_at(&self, _: OffsetDateTime) -> UtcOffset {
        UtcOffset::from_whole_seconds(self.0).expect("valid stored offset")
    }
    fn from_local_datetime(&self, civil: &NaiveDateTime) -> LocalResult<DateTime<Self>> {
        let value = civil
            .value
            .assume_offset(self.offset_at(OffsetDateTime::UNIX_EPOCH));
        if in_range(value) {
            LocalResult::Single(DateTime::new(value, civil.leap))
        } else {
            LocalResult::None
        }
    }
}
impl TimeZone for Local {
    fn offset_at(&self, instant: OffsetDateTime) -> UtcOffset {
        zone_offset(&jiff::tz::TimeZone::system(), instant)
    }
    fn from_local_datetime(&self, civil: &NaiveDateTime) -> LocalResult<DateTime<Self>> {
        resolve_local(&jiff::tz::TimeZone::system(), *civil)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DateTime<Zone: TimeZone = Utc> {
    value: OffsetDateTime,
    leap: bool,
    zone: PhantomData<Zone>,
}

impl<Zone: TimeZone> DateTime<Zone> {
    const fn new(value: OffsetDateTime, leap: bool) -> Self {
        Self {
            value,
            leap,
            zone: PhantomData,
        }
    }
    pub fn with_timezone<Other: TimeZone>(&self, zone: &Other) -> DateTime<Other> {
        DateTime::new(self.value.to_offset(zone.offset_at(self.value)), self.leap)
    }
    pub fn to_utc(&self) -> DateTime<Utc> {
        self.with_timezone(&Utc)
    }
    pub fn fixed_offset(&self) -> DateTime<FixedOffset> {
        DateTime::new(self.value, self.leap)
    }
    pub fn offset(&self) -> FixedOffset {
        FixedOffset(self.value.offset().whole_seconds())
    }
    pub fn date_naive(&self) -> NaiveDate {
        NaiveDate(self.value.date())
    }
    pub fn to_rfc3339(&self) -> String {
        self.to_rfc3339_opts(SecondsFormat::AutoSi, false)
    }
    pub fn to_rfc3339_opts(&self, seconds: SecondsFormat, use_z: bool) -> String {
        let mut text = format!(
            "{}-{:02}-{:02}T{:02}:{:02}:{:02}",
            year_text(self.value.year()),
            self.value.month() as u8,
            self.value.day(),
            self.value.hour(),
            self.value.minute(),
            self.value.second() + u8::from(self.leap)
        );
        text.push_str(&fraction(self.value.nanosecond(), seconds));
        let offset = self.value.offset().whole_seconds();
        if use_z && offset == 0 {
            text.push('Z');
        } else {
            // Legacy RFC3339 formatting rounds historical second offsets to minutes.
            let minutes = (offset.unsigned_abs() + 30) / 60;
            text.push_str(&format!(
                "{}{:02}:{:02}",
                if offset < 0 { '-' } else { '+' },
                minutes / 60,
                minutes % 60
            ));
        }
        text
    }
    pub fn format(&self, pattern: &str) -> String {
        format_civil(
            PrimitiveDateTime::new(self.value.date(), self.value.time()),
            self.leap,
            pattern,
        )
    }
}

impl DateTime<Utc> {
    pub const UNIX_EPOCH: Self = Self::new(OffsetDateTime::UNIX_EPOCH, false);
    pub const MIN_UTC: Self = Self::new(boundary(MIN_YEAR, Month::January, 1, false), false);
    pub const MAX_UTC: Self = Self::new(boundary(MAX_YEAR, Month::December, 31, true), false);
    pub fn from_timestamp(seconds: i64, nanos: u32) -> Option<Self> {
        let value = OffsetDateTime::from_unix_timestamp(seconds).ok()?;
        let leap = nanos >= 1_000_000_000;
        if nanos >= 2_000_000_000 || (leap && value.second() != 59) {
            return None;
        }
        let value = value.replace_nanosecond(nanos % 1_000_000_000).ok()?;
        in_range(value).then(|| Self::new(value, leap))
    }
}
impl DateTime<FixedOffset> {
    pub fn parse_from_rfc3339(text: &str) -> Result<Self, ParseError> {
        parse_rfc3339(text)
    }
}
impl Default for DateTime<Utc> {
    fn default() -> Self {
        Self::UNIX_EPOCH
    }
}
impl<Zone: TimeZone> PartialEq for DateTime<Zone> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl<Zone: TimeZone> Eq for DateTime<Zone> {}
impl<Zone: TimeZone> PartialOrd for DateTime<Zone> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<Zone: TimeZone> Ord for DateTime<Zone> {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.value.unix_timestamp(), self.nanosecond())
            .cmp(&(other.value.unix_timestamp(), other.nanosecond()))
    }
}
impl<Zone: TimeZone> Datelike for DateTime<Zone> {
    fn year(&self) -> i32 {
        self.value.year()
    }
    fn month(&self) -> u32 {
        self.value.month() as u32
    }
    fn day(&self) -> u32 {
        self.value.day().into()
    }
}
impl<Zone: TimeZone> Timelike for DateTime<Zone> {
    fn hour(&self) -> u32 {
        self.value.hour().into()
    }
    fn minute(&self) -> u32 {
        self.value.minute().into()
    }
    fn second(&self) -> u32 {
        self.value.second().into()
    }
    fn nanosecond(&self) -> u32 {
        self.value.nanosecond() + if self.leap { 1_000_000_000 } else { 0 }
    }
    fn with_nanosecond(&self, nanos: u32) -> Option<Self> {
        let leap = nanos >= 1_000_000_000;
        if nanos >= 2_000_000_000 || (leap && self.value.second() != 59) {
            return None;
        }
        Some(Self::new(
            self.value.replace_nanosecond(nanos % 1_000_000_000).ok()?,
            leap,
        ))
    }
}
impl<Zone: TimeZone> Serialize for DateTime<Zone> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_rfc3339_opts(SecondsFormat::AutoSi, true))
    }
}
impl<'de> Deserialize<'de> for DateTime<Utc> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}
impl<'de> Deserialize<'de> for DateTime<FixedOffset> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}
impl FromStr for DateTime<Utc> {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_stored_date(text).map(|date| date.to_utc())
    }
}
impl FromStr for DateTime<FixedOffset> {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_stored_date(text)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondsFormat {
    Secs,
    AutoSi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NaiveDate(time::Date);
impl NaiveDate {
    pub fn from_ymd_opt(year: i32, month: u32, day: u32) -> Option<Self> {
        if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
            return None;
        }
        Some(Self(
            time::Date::from_calendar_date(
                year,
                Month::try_from(u8::try_from(month).ok()?).ok()?,
                u8::try_from(day).ok()?,
            )
            .ok()?,
        ))
    }
    pub fn parse_from_str(text: &str, pattern: &str) -> Result<Self, ParseError> {
        let (year, month, day) = match pattern {
            "%Y-%m-%d" | "%F" => {
                let mut fields = text.rsplitn(3, '-');
                let day = number(fields.next().ok_or(ParseError)?)?;
                let month = number(fields.next().ok_or(ParseError)?)?;
                (number(fields.next().ok_or(ParseError)?)?, month, day)
            }
            "%d-%m-%Y" => {
                let mut fields = text.splitn(3, '-');
                let day = number(fields.next().ok_or(ParseError)?)?;
                let month = number(fields.next().ok_or(ParseError)?)?;
                (number(fields.next().ok_or(ParseError)?)?, month, day)
            }
            "%Y%m%d" if text.is_ascii() && text.len() >= 8 => {
                let len = text.len();
                (
                    number(&text[..len - 4])?,
                    number(&text[len - 4..len - 2])?,
                    number(&text[len - 2..])?,
                )
            }
            _ => return Err(ParseError),
        };
        Self::from_ymd_opt(year, month, day).ok_or(ParseError)
    }
    pub fn and_hms_opt(self, hour: u32, minute: u32, second: u32) -> Option<NaiveDateTime> {
        let time = time::Time::from_hms(
            u8::try_from(hour).ok()?,
            u8::try_from(minute).ok()?,
            u8::try_from(second).ok()?,
        )
        .ok()?;
        Some(self.and_time(NaiveTime {
            value: time,
            leap: false,
        }))
    }
    pub fn and_time(self, time: NaiveTime) -> NaiveDateTime {
        NaiveDateTime {
            value: PrimitiveDateTime::new(self.0, time.value),
            leap: time.leap,
        }
    }
    pub fn format(self, pattern: &str) -> String {
        format_civil(self.0.midnight(), false, pattern)
    }
}
impl Datelike for NaiveDate {
    fn year(&self) -> i32 {
        self.0.year()
    }
    fn month(&self) -> u32 {
        self.0.month() as u32
    }
    fn day(&self) -> u32 {
        self.0.day().into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaiveTime {
    value: time::Time,
    leap: bool,
}
impl Timelike for NaiveTime {
    fn hour(&self) -> u32 {
        self.value.hour().into()
    }
    fn minute(&self) -> u32 {
        self.value.minute().into()
    }
    fn second(&self) -> u32 {
        self.value.second().into()
    }
    fn nanosecond(&self) -> u32 {
        self.value.nanosecond() + if self.leap { 1_000_000_000 } else { 0 }
    }
    fn with_nanosecond(&self, nanos: u32) -> Option<Self> {
        let leap = nanos >= 1_000_000_000;
        if nanos >= 2_000_000_000 || (leap && self.value.second() != 59) {
            return None;
        }
        Some(Self {
            value: self.value.replace_nanosecond(nanos % 1_000_000_000).ok()?,
            leap,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaiveDateTime {
    value: PrimitiveDateTime,
    leap: bool,
}
impl NaiveDateTime {
    pub fn date(self) -> NaiveDate {
        NaiveDate(self.value.date())
    }
    pub fn time(self) -> NaiveTime {
        NaiveTime {
            value: self.value.time(),
            leap: self.leap,
        }
    }
    pub fn and_utc(self) -> DateTime<Utc> {
        DateTime::new(self.value.assume_utc(), self.leap)
    }
    pub fn parse_from_str(text: &str, pattern: &str) -> Result<Self, ParseError> {
        let (date, clock, twelve_hour) = match pattern {
            "%Y%m%dT%H%M%SZ" | "%Y%m%dT%H%M%S" | "%Y%m%d_%H%M%S" => {
                let separator = if pattern.contains('_') { '_' } else { 'T' };
                let (date, clock) = text.split_once(separator).ok_or(ParseError)?;
                let clock = if pattern.ends_with('Z') {
                    clock.strip_suffix('Z').ok_or(ParseError)?
                } else {
                    clock
                };
                if clock.len() != 6 || !clock.is_ascii() {
                    return Err(ParseError);
                }
                let clock = format!("{}:{}:{}", &clock[..2], &clock[2..4], &clock[4..]);
                return Ok(NaiveDate::parse_from_str(date, "%Y%m%d")?
                    .and_time(parse_clock(&clock, false)?));
            }
            "%d-%m-%Y %H:%M" | "%d-%m-%Y %I:%M %P" => {
                let (date, clock) = text.split_once(' ').ok_or(ParseError)?;
                if clock.matches(':').count() != 1 {
                    return Err(ParseError);
                }
                (
                    NaiveDate::parse_from_str(date, "%d-%m-%Y")?,
                    clock,
                    pattern.contains("%I"),
                )
            }
            _ => return Err(ParseError),
        };
        Ok(date.and_time(parse_clock(clock, twelve_hour)?))
    }
}

fn number<T: FromStr>(text: &str) -> Result<T, ParseError> {
    if text.is_empty() || text.trim() != text {
        return Err(ParseError);
    }
    text.parse().map_err(|_| ParseError)
}
fn parse_clock(text: &str, twelve_hour: bool) -> Result<NaiveTime, ParseError> {
    let (text, pm) = if twelve_hour {
        let (text, meridiem) = text.rsplit_once(' ').ok_or(ParseError)?;
        if !meridiem.eq_ignore_ascii_case("am") && !meridiem.eq_ignore_ascii_case("pm") {
            return Err(ParseError);
        }
        (text, meridiem.eq_ignore_ascii_case("pm"))
    } else {
        (text, false)
    };
    let mut fields = text.split(':');
    let mut hour: u8 = number(fields.next().ok_or(ParseError)?)?;
    let minute: u8 = number(fields.next().ok_or(ParseError)?)?;
    let (second, nanos) = match fields.next() {
        None => (0, 0),
        Some(value) => {
            let (seconds, digits) = value.split_once('.').unwrap_or((value, ""));
            if value.ends_with('.') || !digits.bytes().all(|c| c.is_ascii_digit()) {
                return Err(ParseError);
            }
            let mut fraction = digits.chars().take(9).collect::<String>();
            while fraction.len() < 9 {
                fraction.push('0');
            }
            (number(seconds)?, number(&fraction)?)
        }
    };
    if fields.next().is_some() {
        return Err(ParseError);
    }
    if twelve_hour {
        if !(1..=12).contains(&hour) {
            return Err(ParseError);
        }
        hour = hour % 12 + if pm { 12 } else { 0 };
    }
    let leap = second == 60;
    let value = time::Time::from_hms_nano(hour, minute, if leap { 59 } else { second }, nanos)
        .map_err(|_| ParseError)?;
    Ok(NaiveTime { value, leap })
}

fn parse_rfc3339(text: &str) -> Result<DateTime<FixedOffset>, ParseError> {
    let separator = text.find(['T', 't', ' ']).ok_or(ParseError)?;
    let date = NaiveDate::parse_from_str(&text[..separator], "%Y-%m-%d")?;
    let clock = &text[separator + 1..];
    let (clock, offset) = if let Some(clock) = clock.strip_suffix(['Z', 'z']) {
        (clock, 0)
    } else {
        let index = clock.rfind(['+', '-']).ok_or(ParseError)?;
        let zone = &clock[index + 1..];
        let (hour, minute) = zone.split_once(':').ok_or(ParseError)?;
        let hour: i32 = number(hour)?;
        let minute: i32 = number(minute)?;
        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
            return Err(ParseError);
        }
        (
            &clock[..index],
            (hour * 3600 + minute * 60)
                * if clock.as_bytes()[index] == b'-' {
                    -1
                } else {
                    1
                },
        )
    };
    if clock.matches(':').count() != 2 {
        return Err(ParseError);
    }
    FixedOffset(offset)
        .from_local_datetime(&date.and_time(parse_clock(clock, false)?))
        .single()
        .ok_or(ParseError)
}

// Persisted dates used Chrono's FromStr, which accepts more than strict RFC3339:
// unpadded fields, inter-component whitespace, UTC, and colonless offsets.
fn parse_stored_date(mut input: &str) -> Result<DateTime<FixedOffset>, ParseError> {
    fn digits<'a>(input: &mut &'a str, maximum: usize) -> Result<&'a str, ParseError> {
        *input = input.trim_start();
        let length = input.bytes().take_while(u8::is_ascii_digit).count();
        if length == 0 || length > maximum {
            return Err(ParseError);
        }
        let value = &input[..length];
        *input = &input[length..];
        Ok(value)
    }
    fn separator(input: &mut &str, character: char) -> Result<(), ParseError> {
        *input = input
            .trim_start()
            .strip_prefix(character)
            .ok_or(ParseError)?;
        Ok(())
    }
    input = input.trim_start();
    let sign = if let Some(rest) = input.strip_prefix('-') {
        input = rest;
        -1
    } else if let Some(rest) = input.strip_prefix('+') {
        input = rest;
        1
    } else {
        0
    };
    let year: i32 = number(digits(&mut input, if sign == 0 { 4 } else { usize::MAX })?)?;
    let year = year * if sign < 0 { -1 } else { 1 };
    separator(&mut input, '-')?;
    let month = number(digits(&mut input, 2)?)?;
    separator(&mut input, '-')?;
    let day = number(digits(&mut input, 2)?)?;
    input = input.strip_prefix(['T', 't', ' ']).ok_or(ParseError)?;
    let hour: u8 = number(digits(&mut input, 2)?)?;
    separator(&mut input, ':')?;
    let minute: u8 = number(digits(&mut input, 2)?)?;
    separator(&mut input, ':')?;
    let second: u8 = number(digits(&mut input, 2)?)?;
    let nanos = if let Some(rest) = input.strip_prefix('.') {
        input = rest;
        let length = input.bytes().take_while(u8::is_ascii_digit).count();
        if length == 0 {
            return Err(ParseError);
        }
        let precision = length.min(9);
        let value: u32 = number(&input[..precision])?;
        input = &input[length..];
        value * 10_u32.pow(9 - precision as u32)
    } else {
        0
    };
    input = input.trim_start();
    let offset = if input
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("UTC"))
    {
        input = &input[3..];
        0
    } else if let Some(rest) = input.strip_prefix(['Z', 'z']) {
        input = rest;
        0
    } else {
        let negative = input.starts_with(['-', '\u{2212}']);
        input = input
            .strip_prefix(['+', '-', '\u{2212}'])
            .ok_or(ParseError)?;
        if input.len() < 2 || !input.as_bytes()[..2].iter().all(u8::is_ascii_digit) {
            return Err(ParseError);
        }
        let hour: i32 = number(&input[..2])?;
        input = input[2..].trim_start();
        if let Some(rest) = input.strip_prefix(':') {
            input = rest.trim_start();
        }
        if input.len() < 2 || !input.as_bytes()[..2].iter().all(u8::is_ascii_digit) {
            return Err(ParseError);
        }
        let minute: i32 = number(&input[..2])?;
        input = &input[2..];
        if hour > 23 || minute > 59 {
            return Err(ParseError);
        }
        (hour * 3600 + minute * 60) * if negative { -1 } else { 1 }
    };
    if !input.trim_start().is_empty() {
        return Err(ParseError);
    }
    let leap = second == 60;
    let time = time::Time::from_hms_nano(hour, minute, if leap { 59 } else { second }, nanos)
        .map_err(|_| ParseError)?;
    let date = NaiveDate::from_ymd_opt(year, month, day).ok_or(ParseError)?;
    FixedOffset(offset)
        .from_local_datetime(&date.and_time(NaiveTime { value: time, leap }))
        .single()
        .ok_or(ParseError)
}

fn year_text(year: i32) -> String {
    if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else {
        format!("{year:+05}")
    }
}
fn fraction(nanos: u32, seconds: SecondsFormat) -> String {
    if seconds == SecondsFormat::Secs || nanos == 0 {
        String::new()
    } else if nanos.is_multiple_of(1_000_000) {
        format!(".{:03}", nanos / 1_000_000)
    } else if nanos.is_multiple_of(1000) {
        format!(".{:06}", nanos / 1000)
    } else {
        format!(".{nanos:09}")
    }
}
fn format_civil(value: PrimitiveDateTime, leap: bool, pattern: &str) -> String {
    let mut output = String::new();
    let mut chars = pattern.chars();
    while let Some(character) = chars.next() {
        if character != '%' {
            output.push(character);
            continue;
        }
        let field = match chars.next() {
            Some('Y') => year_text(value.year()),
            Some('m') => format!("{:02}", value.month() as u8),
            Some('d') => format!("{:02}", value.day()),
            Some('H') => format!("{:02}", value.hour()),
            Some('M') => format!("{:02}", value.minute()),
            Some('S') => format!("{:02}", value.second() + u8::from(leap)),
            Some('I') => format!(
                "{:02}",
                if value.hour().is_multiple_of(12) {
                    12
                } else {
                    value.hour() % 12
                }
            ),
            Some('P') => if value.hour() < 12 { "am" } else { "pm" }.into(),
            Some('p') => if value.hour() < 12 { "AM" } else { "PM" }.into(),
            Some('%') => "%".into(),
            _ => panic!("unsupported application date format"),
        };
        output.push_str(&field);
    }
    output
}

const fn boundary(year: i32, month: Month, day: u8, end: bool) -> OffsetDateTime {
    let date = match time::Date::from_calendar_date(year, month, day) {
        Ok(date) => date,
        Err(_) => panic!("valid boundary"),
    };
    let time = if end {
        match time::Time::from_hms_nano(23, 59, 59, 999_999_999) {
            Ok(time) => time,
            Err(_) => panic!("valid boundary"),
        }
    } else {
        time::Time::MIDNIGHT
    };
    PrimitiveDateTime::new(date, time).assume_utc()
}
fn in_range(value: OffsetDateTime) -> bool {
    let year = value.to_offset(UtcOffset::UTC).year();
    (MIN_YEAR..=MAX_YEAR).contains(&year)
}

// Jiff's civil range is narrower than existing journals. Outside that range,
// IANA zones retain their initial offset in the distant past and their final
// recurring rule in the future, projected over the 400-year Gregorian cycle.
fn projected(value: PrimitiveDateTime) -> PrimitiveDateTime {
    let base = if value.year() < 0 { -9600 } else { 2400 };
    let year = base + value.year().rem_euclid(400);
    value
        .replace_year(year)
        .expect("Gregorian cycle preserves valid dates")
}
fn zone_offset(zone: &jiff::tz::TimeZone, instant: OffsetDateTime) -> UtcOffset {
    let timestamp = match jiff::Timestamp::from_second(instant.unix_timestamp()) {
        Ok(timestamp) => timestamp,
        Err(_) => {
            let utc = instant.to_offset(UtcOffset::UTC);
            let civil = projected(PrimitiveDateTime::new(utc.date(), utc.time()));
            jiff::Timestamp::from_second(civil.assume_utc().unix_timestamp())
                .expect("projected timestamp is in range")
        }
    };
    UtcOffset::from_whole_seconds(zone.to_offset(timestamp).seconds())
        .expect("Jiff offsets fit time's range")
}
fn resolve_local(zone: &jiff::tz::TimeZone, civil: NaiveDateTime) -> LocalResult<DateTime<Local>> {
    let make = |offset: jiff::tz::Offset| {
        let offset = UtcOffset::from_whole_seconds(offset.seconds()).expect("valid Jiff offset");
        let value = civil.value.assume_offset(offset);
        in_range(value).then(|| DateTime::new(value, civil.leap))
    };
    let value = if (-9999..=9999).contains(&civil.value.year()) {
        civil.value
    } else {
        projected(civil.value)
    };
    let Ok(value) = jiff::civil::DateTime::new(
        value.year() as i16,
        value.month() as i8,
        value.day() as i8,
        value.hour() as i8,
        value.minute() as i8,
        value.second() as i8,
        value.nanosecond() as i32,
    ) else {
        return LocalResult::None;
    };
    match zone.to_ambiguous_timestamp(value).offset() {
        jiff::tz::AmbiguousOffset::Unambiguous { offset } => {
            make(offset).map_or(LocalResult::None, LocalResult::Single)
        }
        jiff::tz::AmbiguousOffset::Gap { .. } => LocalResult::None,
        jiff::tz::AmbiguousOffset::Fold { before, after } => match (make(before), make(after)) {
            (Some(a), Some(b)) => LocalResult::Ambiguous(a.min(b), a.max(b)),
            _ => LocalResult::None,
        },
    }
}

#[cfg(feature = "sqlite")]
mod sqlite;

#[cfg(test)]
mod tests;
