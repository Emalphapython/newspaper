use emalpha_newspaper::parse_with_url;

#[test]
fn month_directory_needs_a_matching_article_not_an_id_or_todays_day() {
    let url = "https://example.org/news-2024-02/712345-report";
    let micro = format!(
        r#"<div itemscope itemtype="http://schema.org/Article"><meta itemprop="url" content="{url}"><meta itemprop="datePublished" content="2024-02-29T10:32:00+0100"></div>"#
    );
    let graph = format!(
        r#"<script type="application/ld+json">{{"@graph":[{{"@type":"Event","datePublished":"2024-02-09"}},{{"@type":"NewsArticle","mainEntityOfPage":"{url}","datePublished":"2024-02-29T10:32:00+0100"}}]}}</script>"#
    );
    let published = |html: &str| parse_with_url(html, url, "en").publish_date;
    for markup in [&micro, &graph] {
        assert_eq!(
            published(markup).as_deref(),
            Some("2024-02-29T10:32:00+01:00")
        );
        assert_eq!(published(&markup.replace("712345", "712346")), None);
        assert_eq!(published(&markup.replace("02-29", "02-30")), None);
        assert_eq!(published(&markup.replace("02-29", "03-01")), None);
        assert_eq!(
            published(&markup.replace("datePublished", "dateModified")),
            None
        );
        assert_eq!(published(&markup.replace("Article", "Product")), None);
    }
    assert_eq!(
        published(&format!("{micro}{}", graph.replace("02-29", "02-28"))),
        None
    );
    assert_eq!(
        published(&format!(
            r#"{graph}<meta property="article:published_time" content="2024-01-31">"#
        ))
        .as_deref(),
        Some("2024-01-31T00:00:00")
    );
}
