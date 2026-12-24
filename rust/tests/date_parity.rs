use emalpha_newspaper::parse;

#[test]
fn complete_publication_timestamps_are_preserved() {
    for (value, expected) in [
        ("20261218141711", "2026-12-18T14:17:11"),
        ("202402290905", "2024-02-29T09:05:00"),
        ("26-11-2026, 19:30", "2026-11-26T19:30:00"),
        ("2026-12-09, 10:14", "2026-12-09T10:14:00"),
        ("23/11/2026 - 17:15", "2026-11-23T17:15:00"),
        ("25. November 2026", "2026-11-25T00:00:00"),
        ("۲۰۲۴-۰۲-۲۹T۱۰:۴۹:۰۲", "2024-02-29T10:49:02"),
        ("٢٠٢٤-٠٢-٢٩T١٠:٤٩:٠٢", "2024-02-29T10:49:02"),
    ] {
        let html = format!("<meta property='article:published_time' content='{value}'>");
        assert_eq!(
            parse(&html, "en").publish_date.as_deref(),
            Some(expected),
            "{value}"
        );
    }
}

#[test]
fn malformed_compact_dates_do_not_mask_the_next_candidate() {
    for bad in [
        "20230229141711",
        "20240229240000",
        "20240229093060",
        "2024022909305",
        "202402290930001",
        "2024-02-29, yesterday",
    ] {
        let html=format!("<meta property='article:published_time' content='{bad}'><meta property='og:published_time' content='2024-03-01'>");
        assert_eq!(
            parse(&html, "en").publish_date.as_deref(),
            Some("2024-03-01T00:00:00"),
            "{bad}"
        );
    }
}
