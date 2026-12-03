use super::*;

#[test]
fn legacy_rfc3339_bytes_and_full_range_are_preserved() {
    for text in [
        "2026-10-23T09:42:18Z",
        "2026-10-23T09:42:18.120Z",
        "2026-10-23T09:42:18.123400Z",
        "2026-10-23T09:42:18.123456789Z",
        "2016-12-31T23:59:60.123Z",
        "+10000-02-29T03:04:05.120Z",
        "-262143-01-01T00:00:00Z",
        "+262142-12-31T23:59:59.999999999Z",
    ] {
        let value: DateTime<Utc> = text.parse().unwrap();
        assert_eq!(
            serde_json::to_string(&value).unwrap(),
            format!("\"{text}\"")
        );
        assert_eq!(
            serde_json::from_str::<DateTime<Utc>>(&format!("\"{text}\"")).unwrap(),
            value
        );
    }
    assert_eq!(
        DateTime::MIN_UTC.to_rfc3339_opts(SecondsFormat::AutoSi, true),
        "-262143-01-01T00:00:00Z"
    );
    assert_eq!(
        DateTime::MAX_UTC.to_rfc3339_opts(SecondsFormat::AutoSi, true),
        "+262142-12-31T23:59:59.999999999Z"
    );
}

#[test]
fn offsets_and_fraction_precision_keep_legacy_normalization() {
    for (input, expected) in [
        ("2026-10-23T19:42:18.12+10:00", "2026-10-23T09:42:18.120Z"),
        (
            "2026-10-23T01:42:18.1234-08:00",
            "2026-10-23T09:42:18.123400Z",
        ),
        ("2017-01-01T09:59:60.123+10:00", "2016-12-31T23:59:60.123Z"),
    ] {
        let date: DateTime<Utc> = input.parse().unwrap();
        assert_eq!(date.to_rfc3339_opts(SecondsFormat::AutoSi, true), expected);
        let fixed = DateTime::parse_from_rfc3339(input).unwrap();
        assert_eq!(fixed.to_utc(), date);
    }
}

#[test]
fn previously_supported_relaxed_saved_dates_remain_readable() {
    for (text, expected) in [
        ("2012-12-12 12:12:12+0000", "2012-12-12T12:12:12Z"),
        ("2012-12-12 12:12:12 UTC", "2012-12-12T12:12:12Z"),
        ("2012-  12-12T12:  12:12Z", "2012-12-12T12:12:12Z"),
        ("2012-1-2t3:4:5.12+1030", "2012-01-01T16:34:05.120Z"),
        (
            " +10000 -2-29 3:4:5.123456789012 Utc  ",
            "+10000-02-29T03:04:05.123456789Z",
        ),
        ("+00002024-01-02T03:04:05Z", "2024-01-02T03:04:05Z"),
        ("-00002024-01-02T03:04:05Z", "-2024-01-02T03:04:05Z"),
        (
            "+00000000000000000002024-01-02T03:04:05Z",
            "2024-01-02T03:04:05Z",
        ),
    ] {
        let date: DateTime<Utc> = serde_json::from_str(&format!("\"{text}\"")).unwrap();
        assert_eq!(date.to_rfc3339_opts(SecondsFormat::AutoSi, true), expected);
    }
    for invalid in [
        "20 12-12-12T12:12:12Z",
        "2012-12-12T12:12:12+1:00",
        "2012-12-12T12:12:12UTC suffix",
        "00002024-01-02T03:04:05Z",
        "+99999999999999999999999999-01-02T03:04:05Z",
    ] {
        assert!(invalid.parse::<DateTime<Utc>>().is_err());
    }
}

#[test]
fn saved_dates_preserve_unicode_minus_offsets_without_changing_strict_rfc3339() {
    for text in [
        "2024-01-02T03:04:05−01:23",
        "2024-01-02T03:04:05−0123",
        "2024-01-02 03:04:05 −01 : 23 ",
    ] {
        let json = serde_json::to_string(text).unwrap();
        let utc: DateTime<Utc> = serde_json::from_str(&json).unwrap();
        assert_eq!(
            utc.to_rfc3339_opts(SecondsFormat::AutoSi, true),
            "2024-01-02T04:27:05Z"
        );
        let fixed: DateTime<FixedOffset> = serde_json::from_str(&json).unwrap();
        assert_eq!(fixed.to_utc(), utc);
        assert_eq!(fixed.to_rfc3339(), "2024-01-02T03:04:05-01:23");
        assert!(DateTime::parse_from_rfc3339(text).is_err());
    }
}

#[test]
fn invalid_dates_and_out_of_range_inputs_are_rejected() {
    for value in [
        "2023-02-29T00:00:00Z",
        "2024-01-01T24:00:00Z",
        "2024-01-01T00:00:61Z",
        "2024-01-01T00:00:00+24:00",
        "2024-01-01T00:00:00+00:60",
        "2024-01-01T00:00:00.Z",
        "2024-01-01T00:00Z",
        "+262143-01-01T00:00:00Z",
        "-262144-01-01T00:00:00Z",
    ] {
        assert!(value.parse::<DateTime<Utc>>().is_err(), "{value}");
    }
}

#[test]
fn minute_precision_input_rejects_unadvertised_seconds() {
    assert!(NaiveDateTime::parse_from_str("03-12-2026 13:14:15", "%d-%m-%Y %H:%M").is_err());
    assert!(NaiveDateTime::parse_from_str("03-12-2026 01:14:15 pm", "%d-%m-%Y %I:%M %P").is_err());
}

#[test]
fn distant_timezone_offsets_use_initial_and_final_rules_without_narrowing_storage() {
    let zone = jiff::tz::TimeZone::get("America/New_York").unwrap();
    let old: DateTime<Utc> = "-262143-06-01T12:00:00Z".parse().unwrap();
    assert_eq!(zone_offset(&zone, old.value).whole_seconds(), -17_762);
    let future: DateTime<Utc> = "+260000-07-01T12:00:00Z".parse().unwrap();
    assert_eq!(zone_offset(&zone, future.value).whole_seconds(), -14_400);
    let winter: DateTime<Utc> = "+260000-01-01T12:00:00Z".parse().unwrap();
    assert_eq!(zone_offset(&zone, winter.value).whole_seconds(), -18_000);
    for date in [old, future, winter] {
        let local = date.value.to_offset(zone_offset(&zone, date.value));
        let civil = NaiveDateTime {
            value: PrimitiveDateTime::new(local.date(), local.time()),
            leap: false,
        };
        assert_eq!(
            resolve_local(&zone, civil).earliest().unwrap().to_utc(),
            date
        );
    }
    let posix = jiff::tz::TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    assert_eq!(zone_offset(&posix, old.value).whole_seconds(), -14_400);
    let local = old.value.to_offset(zone_offset(&posix, old.value));
    let civil = NaiveDateTime {
        value: PrimitiveDateTime::new(local.date(), local.time()),
        leap: false,
    };
    assert_eq!(
        resolve_local(&posix, civil).earliest().unwrap().to_utc(),
        old
    );
}

#[test]
fn local_resolution_rejects_gaps_and_orders_fold_candidates() {
    let zone = jiff::tz::TimeZone::get("America/New_York").unwrap();
    let gap = NaiveDate::from_ymd_opt(2024, 3, 10)
        .unwrap()
        .and_hms_opt(2, 30, 0)
        .unwrap();
    assert_eq!(resolve_local(&zone, gap), LocalResult::None);
    let fold = NaiveDate::from_ymd_opt(2024, 11, 3)
        .unwrap()
        .and_hms_opt(1, 30, 0)
        .unwrap();
    let LocalResult::Ambiguous(first, last) = resolve_local(&zone, fold) else {
        panic!("expected repeated hour");
    };
    assert_eq!(
        first.to_utc().to_rfc3339_opts(SecondsFormat::AutoSi, true),
        "2024-11-03T05:30:00Z"
    );
    assert_eq!(
        last.to_utc().to_rfc3339_opts(SecondsFormat::AutoSi, true),
        "2024-11-03T06:30:00Z"
    );
}
