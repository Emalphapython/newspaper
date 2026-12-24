use emalpha_newspaper::parse;

// The scraper accepts a missing date even when a story is outside the requested
// interval. Check final local timestamps against the pinned fork's Article API.
fn published(input: &str) -> Option<String> {
    parse(
        &format!(
            r#"<meta property="article:published_time" content="{input}">
                   <meta property="og:published_time" content="2025-01-01">"#
        ),
        "en",
    )
    .publish_date
}

#[test]
fn local_dates_preserve_wall_time_without_guessing_offsets() {
    for (input, expected) in [
        ("May 4, 2020 at 10:00 AM", "2020-05-04T10:00:00"),
        ("2021-07-01T12:30:00 IST", "2021-07-01T12:30:00"),
        ("Thu, 01 Jul 2021 12:30:00 BST", "2021-07-01T12:30:00"),
        (
            "2021-07-01T12:30:00+00:00 (UTC)",
            "2021-07-01T12:30:00+00:00",
        ),
    ] {
        assert_eq!(published(input).as_deref(), Some(expected), "{input}");
    }
}

#[test]
fn reduced_precision_iso_times_use_zero_for_omitted_fields() {
    for (input, expected) in [
        ("2021-07-01T1230Z", "2021-07-01T12:30:00+00:00"),
        ("2021-07-01T12Z", "2021-07-01T12:00:00+00:00"),
        ("20210701T1230-0430", "2021-07-01T12:30:00-04:30"),
    ] {
        assert_eq!(published(input).as_deref(), Some(expected), "{input}");
    }
}

#[test]
fn malformed_times_fall_back_to_lower_priority_metadata() {
    for input in [
        "2021-07-01T24Z",
        "2021-07-01T1260Z",
        "2021-07-01T1234:56",
        "2021-07-01T123Z",
        "2021-07-01T12:30:00+04:00 (UTC)",
        "May 4, 2020 at noon",
    ] {
        assert_eq!(
            published(input).as_deref(),
            Some("2025-01-01T00:00:00"),
            "{input}"
        );
    }
}

#[test]
fn publisher_utc_offset_keeps_the_printed_direction() {
    // The pinned Python parser treats these as POSIX zones and reverses
    // the signs. News timestamps use the offset printed next to the time.
    for (zone, expected) in [
        ("UTC+05:30", "2024-01-02T12:30:03+05:30"),
        ("GMT-04:00", "2024-01-02T12:30:03-04:00"),
        ("UTC+25:00", "2025-01-01T00:00:00"),
        ("UTC+05:60", "2025-01-01T00:00:00"),
        ("UTC+05:30 (UTC)", "2025-01-01T00:00:00"),
    ] {
        let input = format!("2024-01-02T12:30:03 {zone}");
        assert_eq!(published(&input).as_deref(), Some(expected), "{input}");
    }
}
