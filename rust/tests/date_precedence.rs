use emalpha_newspaper::parse_with_url;

#[test]
fn numeric_filename_requires_independent_publication_day() {
    let url = "https://example.com/2024/02/29152259462035.shtml";
    let ld = r#"<script type="application/ld+json">{"@type":"NewsArticle","datePublished":"2024-02-29T15:22:44+08:00"}</script>"#;
    let published = |html: &str| parse_with_url(html, url, "en").publish_date;
    assert_eq!(published(ld).as_deref(), Some("2024-02-29T00:00:00"));
    assert_eq!(published(&ld.repeat(2)), published(ld));
    for other in [
        String::new(),
        ld.replace("-29T", "-28T"),
        ld.replace("datePublished", "dateModified"),
        ld.replace("NewsArticle", "Event"),
        format!("{ld}{}", ld.replace("-29T", "-28T")),
    ] {
        assert_eq!(published(&other), None);
    }
    let html =
        format!(r#"<meta property="article:published_time" content="2024-03-01T12:15:00Z">{ld}"#);
    assert_eq!(
        published(&html).as_deref(),
        Some("2024-03-01T12:15:00+00:00")
    );
}
