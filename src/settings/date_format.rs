use backend::datetime::{Datelike, NaiveDate, ParseError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFormat {
    #[default]
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "dd.mm.yyyy", alias = "%d.%m.%Y")]
    DayMonthYearDots,
    #[serde(rename = "dd-mm-yyyy", alias = "%d-%m-%Y")]
    DayMonthYearDashes,
    #[serde(rename = "yyyy-mm-dd", alias = "%Y-%m-%d", alias = "%F")]
    YearMonthDay,
    #[serde(rename = "dd/mm/yyyy", alias = "%d/%m/%Y")]
    DayMonthYearSlashes,
    #[serde(rename = "mm/dd/yyyy", alias = "%m/%d/%Y")]
    MonthDayYearSlashes,
}

impl DateFormat {
    pub const CHOICES: [&'static str; 6] = [
        "default",
        "dd.mm.yyyy",
        "dd-mm-yyyy",
        "yyyy-mm-dd",
        "dd/mm/yyyy",
        "mm/dd/yyyy",
    ];

    pub fn format_list(self, date: NaiveDate) -> String {
        if self == Self::Default {
            date.format("%d.%m.%Y")
        } else {
            self.format_input(date)
        }
    }

    pub fn format_input(self, date: NaiveDate) -> String {
        match self {
            // Existing dialogs and computed titles use an unpadded year.
            Self::Default => format!("{:02}-{:02}-{}", date.day(), date.month(), date.year()),
            Self::DayMonthYearDots => date.format("%d.%m.%Y"),
            Self::DayMonthYearDashes => date.format("%d-%m-%Y"),
            Self::YearMonthDay => date.format("%Y-%m-%d"),
            Self::DayMonthYearSlashes => date.format("%d/%m/%Y"),
            Self::MonthDayYearSlashes => date.format("%m/%d/%Y"),
        }
    }

    pub fn parse_input(self, text: &str) -> Result<NaiveDate, ParseError> {
        match self {
            Self::Default | Self::DayMonthYearDashes => NaiveDate::parse_from_str(text, "%d-%m-%Y"),
            Self::YearMonthDay => NaiveDate::parse_from_str(text, "%Y-%m-%d"),
            Self::DayMonthYearDots | Self::DayMonthYearSlashes | Self::MonthDayYearSlashes => {
                let separator = if self == Self::DayMonthYearDots {
                    '.'
                } else {
                    '/'
                };
                let mut fields = text.splitn(3, separator);
                let first: u32 = fields
                    .next()
                    .ok_or(ParseError)?
                    .parse()
                    .map_err(|_| ParseError)?;
                let second: u32 = fields
                    .next()
                    .ok_or(ParseError)?
                    .parse()
                    .map_err(|_| ParseError)?;
                let year = fields
                    .next()
                    .ok_or(ParseError)?
                    .parse()
                    .map_err(|_| ParseError)?;
                let (month, day) = if self == Self::MonthDayYearSlashes {
                    (first, second)
                } else {
                    (second, first)
                };
                NaiveDate::from_ymd_opt(year, month, day).ok_or(ParseError)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presets() -> impl Iterator<Item = DateFormat> {
        DateFormat::CHOICES
            .into_iter()
            .map(|name| serde_json::from_value(serde_json::Value::String(name.into())).unwrap())
    }

    #[test]
    fn default_preserves_distinct_list_and_input_formats() {
        for (year, list, input) in [
            (2026, "03.04.2026", "03-04-2026"),
            (1, "03.04.0001", "03-04-1"),
            (0, "03.04.0000", "03-04-0"),
            (-1, "03.04.-0001", "03-04--1"),
            (10000, "03.04.+10000", "03-04-10000"),
        ] {
            let date = NaiveDate::from_ymd_opt(year, 4, 3).unwrap();
            assert_eq!(DateFormat::Default.format_list(date), list);
            assert_eq!(DateFormat::Default.format_input(date), input);
            assert_eq!(DateFormat::Default.parse_input(input), Ok(date));
        }
    }

    #[test]
    fn presets_render_unambiguous_examples_and_parse_them_back() {
        let date = NaiveDate::from_ymd_opt(2026, 4, 23).unwrap();
        for (format, expected) in [
            (DateFormat::DayMonthYearDots, "23.04.2026"),
            (DateFormat::DayMonthYearDashes, "23-04-2026"),
            (DateFormat::YearMonthDay, "2026-04-23"),
            (DateFormat::DayMonthYearSlashes, "23/04/2026"),
            (DateFormat::MonthDayYearSlashes, "04/23/2026"),
        ] {
            assert_eq!(format.format_list(date), expected);
            assert_eq!(format.format_input(date), expected);
            assert_eq!(format.parse_input(expected), Ok(date));
        }
    }

    #[test]
    fn presets_round_trip_the_legacy_date_range_and_leap_days() {
        for format in presets() {
            for year in [
                -262143, -10000, -400, -1, 0, 1, 400, 1969, 2000, 2026, 9999, 10000, 262142,
            ] {
                for (month, day) in [(1, 1), (2, 28), (2, 29), (12, 31)] {
                    if let Some(date) = NaiveDate::from_ymd_opt(year, month, day) {
                        let text = format.format_input(date);
                        assert_eq!(format.parse_input(&text), Ok(date), "{format:?}: {text}");
                    }
                }
            }
        }
    }

    #[test]
    fn presets_reject_invalid_calendar_dates_and_extra_content() {
        for format in presets() {
            let leap = format.format_input(NaiveDate::from_ymd_opt(2000, 2, 29).unwrap());
            for invalid in [
                String::new(),
                leap.replace("2000", "1900"),
                leap.replace("2000", "262143"),
                leap.replace("2000", "-262144"),
                format!("{leap} 12:34"),
                format!("{leap}\n"),
                format!(" {leap}"),
                format!("{leap}/01"),
            ] {
                assert!(
                    format.parse_input(&invalid).is_err(),
                    "{format:?}: {invalid}"
                );
            }
        }
    }

    #[test]
    fn supported_upstream_patterns_deserialize_to_presets() {
        for (pattern, expected) in [
            ("%d.%m.%Y", DateFormat::DayMonthYearDots),
            ("%d-%m-%Y", DateFormat::DayMonthYearDashes),
            ("%Y-%m-%d", DateFormat::YearMonthDay),
            ("%F", DateFormat::YearMonthDay),
            ("%d/%m/%Y", DateFormat::DayMonthYearSlashes),
            ("%m/%d/%Y", DateFormat::MonthDayYearSlashes),
        ] {
            let parsed: DateFormat = serde_json::from_value(pattern.into()).unwrap();
            assert_eq!(parsed, expected);
            assert!(!serde_json::to_string(&parsed).unwrap().contains('%'));
        }
        for unsupported in [
            "",
            "%Y%m%d",
            "%C%y-%m-%d",
            "%d-%m-%y",
            "%-d %b %Y",
            "%Q",
            "%d-%m-%Y %H:%M",
        ] {
            assert!(serde_json::from_value::<DateFormat>(unsupported.into()).is_err());
        }
    }
}
