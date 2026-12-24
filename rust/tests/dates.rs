use emalpha_newspaper::{date::resolve, parse};

#[test]
fn metadata_supports_local_digits_abbreviated_months_and_basic_iso_time() {
    for (input, expected) in [
        ("২০২৪-০২-২৯T১০:০৪:১৭+০৬:০০", "2024-02-29T10:04:17+06:00"),
        ("Feb. 29, 2024 10:04", "2024-02-29T10:04:00"),
        ("20240229T100401", "2024-02-29T10:04:01"),
        ("20240229T100401+0530", "2024-02-29T10:04:01+05:30"),
    ] {
        assert_eq!(
            resolve("", &[input.into()]).as_deref(),
            Some(expected),
            "{input}"
        );
    }
    for invalid in [
        "২০২৩-০২-২৯",
        "20240229T240000",
        "20240229T126000",
        "20240229T12:3456",
        "20240229T1234:56",
    ] {
        assert_eq!(resolve("", &[invalid.into()]), None, "{invalid}");
    }
}

#[test]
fn first_matching_tag_per_attribute_controls_date_priority() {
    let article = parse(
        r#"<span itemprop="datePublished"></span>
        <time itemprop="datePublished" datetime="2024-01-01"></time>
        <meta property="og:published_time" content="2024-02-29">"#,
        "en",
    );
    assert_eq!(article.dates, ["2024-02-29"]);
    assert_eq!(article.publish_date.as_deref(), Some("2024-02-29T00:00:00"));
}
