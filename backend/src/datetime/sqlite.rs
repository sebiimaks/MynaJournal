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
    let index = text.find([' ', 'T']).ok_or(ParseError)?;
    let date = &text[..index];
    let clock = &text[index + 1..];
    let zone_start = clock.find(['+', '-', 'Z']).unwrap_or(clock.len());
    let zone = &clock[zone_start..];
    let clock = &clock[..zone_start];
    let clock = if clock.matches(':').count() == 1 {
        format!("{clock}:00")
    } else {
        clock.to_owned()
    };
    format!("{date}T{clock}{}", if zone.is_empty() { "Z" } else { zone }).parse()
}
