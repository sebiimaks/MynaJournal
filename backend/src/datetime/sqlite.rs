use sqlx::{
    Decode, Encode, Sqlite, Type, TypeInfo, ValueRef,
    encode::IsNull,
    error::BoxDynError,
    sqlite::{SqliteArgumentValue, SqliteTypeInfo, SqliteValueRef},
};

use super::{DateTime, ParseError, SecondsFormat, Utc};

impl Type<Sqlite> for DateTime<Utc> {
    fn type_info() -> SqliteTypeInfo {
        <String as Type<Sqlite>>::type_info()
    }
    fn compatible(ty: &SqliteTypeInfo) -> bool {
        matches!(ty.name(), "DATETIME" | "TEXT" | "INTEGER" | "REAL")
    }
}
impl Encode<'_, Sqlite> for DateTime<Utc> {
    fn encode_by_ref(&self, buf: &mut Vec<SqliteArgumentValue<'_>>) -> Result<IsNull, BoxDynError> {
        <String as Encode<Sqlite>>::encode(self.to_rfc3339_opts(SecondsFormat::AutoSi, false), buf)
    }
}
impl<'r> Decode<'r, Sqlite> for DateTime<Utc> {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        match value.type_info().name() {
            "INTEGER" => Self::from_timestamp(<i64 as Decode<Sqlite>>::decode(value)?, 0)
                .ok_or_else(|| ParseError.into()),
            "REAL" => {
                let julian = <f64 as Decode<Sqlite>>::decode(value)?;
                let seconds = (julian - 2_440_587.5) * 86_400.0;
                if !seconds.is_finite() {
                    return Err(ParseError.into());
                }
                // Preserve the former SQLx decoder's representation of fractional
                // Julian values, including dates before the Unix epoch.
                Self::from_timestamp(seconds.trunc() as i64, (seconds.fract() * 1e9).abs() as u32)
                    .ok_or_else(|| ParseError.into())
            }
            _ => parse_text(<&str as Decode<Sqlite>>::decode(value)?).map_err(Into::into),
        }
    }
}

fn parse_text(text: &str) -> Result<DateTime<Utc>, ParseError> {
    if let Ok(value) = text.parse() {
        return Ok(value);
    }

    fn digits<'a>(input: &mut &'a str, width: usize) -> Result<&'a str, ParseError> {
        *input = input.trim_start();
        let length = input
            .bytes()
            .take(width)
            .take_while(u8::is_ascii_digit)
            .count();
        if length == 0 {
            return Err(ParseError);
        }
        let field = &input[..length];
        *input = &input[length..];
        Ok(field)
    }

    // The former SQLx %F %T/%R patterns allow any amount of whitespace,
    // including none, between date and clock. Field widths identify that
    // boundary without requiring a literal space or changing the instant.
    let text = text.trim_start();
    let mut input = text;
    if let Some(rest) = input.strip_prefix(['+', '-']) {
        input = rest;
        digits(&mut input, usize::MAX)?;
    } else {
        digits(&mut input, 4)?;
    }
    input = input.strip_prefix('-').ok_or(ParseError)?;
    digits(&mut input, 2)?;
    input = input.strip_prefix('-').ok_or(ParseError)?;
    digits(&mut input, 2)?;
    let date = &text[..text.len() - input.len()];
    input = input.trim_start();
    if let Some(rest) = input.strip_prefix('T') {
        input = rest;
    }
    let hour = digits(&mut input, 2)?;
    input = input.strip_prefix(':').ok_or(ParseError)?;
    let minute = digits(&mut input, 2)?;
    let (second, has_seconds) = if let Some(rest) = input.strip_prefix(':') {
        input = rest;
        (digits(&mut input, 2)?, true)
    } else {
        ("00", false)
    };
    let fraction = if let Some(rest) = input.strip_prefix('.') {
        // Fractional seconds belong to %T, not the minute-only %R form.
        if !has_seconds {
            return Err(ParseError);
        }
        input = rest;
        let count = input.bytes().take_while(u8::is_ascii_digit).count();
        if count == 0 {
            return Err(ParseError);
        }
        let field = &input[..count];
        input = &input[count..];
        format!(".{field}")
    } else {
        String::new()
    };
    let offset = if input.is_empty() {
        "Z"
    } else if input == "Z" || input.trim_start().starts_with(['+', '-', '\u{2212}']) {
        input
    } else {
        return Err(ParseError);
    };
    format!("{date}T{hour}:{minute}:{second}{fraction}{offset}").parse()
}
