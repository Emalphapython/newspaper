use emalpha_newspaper::parse_with_url;

fn published(path: &str, html: &str) -> Option<String> {
    parse_with_url(html, &format!("https://example.org/{path}"), "en").publish_date
}

#[test]
fn repeated_calendar_date_in_numeric_id_is_only_a_day_fallback() {
    // The ID starts with the century, which is not a publication hour.
    for path in [
        "news/20240229/202402291995600.html",
        "20240229/202402291995600.html?ref=/20240301/report",
        "20240229/202402291995600.html#/2024/03/01/other",
        "20240229/202402290139091120?source=home",
    ] {
        assert_eq!(published(path, "").as_deref(), Some("2024-02-29T00:00:00"));
        let meta = "<meta property='article:published_time' content='2024-03-01T04:30:00+08:00'>";
        assert_eq!(
            published(path, meta).as_deref(),
            Some("2024-03-01T04:30:00+08:00")
        );
    }
}

#[test]
fn reject_unconfirmed_or_invalid_calendar_segments() {
    for path in [
        "20230229/202302291995600.html",
        "20240229/202403011995600.html",
        "20240229/32450489.html",
        "20240229/2024022912345x.html",
        "news?ref=/20240229/202402291995600.html",
        "news#/20240229/202402291995600.html",
    ] {
        assert_eq!(published(path, ""), None, "{path}");
    }
}

#[test]
fn numeric_suffix_is_not_an_hour_when_article_confirms_only_the_day() {
    let path = "20261215-161020";
    let page = "<article><div><time>2026年12月15日</time></div></article><a><time>2026年12月16日</time></a>";
    assert_eq!(
        published(path, page).as_deref(),
        Some("2026-12-15T00:00:00")
    );
    for other in [
        page.replace("12月15日", "12月14日"),
        page.replace("<article>", "<article hidden>"),
        page.replace("<time>", "<time hidden>"),
        page.replace("2026年12月15日", "<span hidden>2026年12月15日</span>"),
        page.replace("</article>", "<time>2026年12月14日</time></article>"),
        page.replace("article", "aside"),
    ] {
        assert_eq!(published(path, &other), None, "{other}");
    }
}
