use emalpha_newspaper::parse_with_url;
use serde_json::json;

const URL: &str = "https://energy.example.org/releases/fuel";
const TITLE: &str = "燃油價格調整";
const LEAD: &str =
    "能源局今日公布下個月的新燃油價格，指出市場供應已經恢復，零售價格將在下星期一凌晨調整。";
const SECOND: &str = "政府決定延長稅務優惠，新措施將減輕居民出行的成本。";
const END: &str = "表中的數字已經包括稅務優惠，下一次調整將於下個月底公布。";
fn page() -> String {
    let data = json!({"@context":"https://schema.org","@type":"NewsArticle","url":URL,
        "headline":TITLE,"datePublished":"2026-12-18T08:00:00+08:00",
        "description":format!("{LEAD} {SECOND} 油品 價格 汽油 26.4 柴油 21.7 {END}")
    });
    format!(
        r#"<title>{TITLE}</title><meta property="og:url" content="{URL}">
        <meta property="og:title" content="{TITLE}"><meta property="og:description" content="{LEAD}...">
        <script type="application/ld+json">{data}</script>
        <body><template id="article"><div><h3>{TITLE}</h3><span>
        <p>{LEAD}</p> <p>{SECOND}</p>
        <table><tr><th>油品</th> <th>價格</th></tr>
        <tr><td>汽油</td> <td>26.4</td></tr>
        <tr><td>柴油</td> <td>21.7</td></tr></table>
        <p>{END}</p></span></div></template>
        <template id="footer">Other news</template>"#
    )
}

fn parse(html: &str) -> String {
    parse_with_url(html, URL, "zh").text
}

#[test]
fn public_description_matches_the_entire_story_including_table_rows() {
    let html = page();
    let text = parse(&html);
    assert_eq!(
        text,
        format!("{LEAD}\n\n{SECOND}\n\n油品 | 價格\n汽油 | 26.4\n柴油 | 21.7\n\n{END}")
    );
    let visible = "已經公布的新聞報導。記者證實市政府將於明日召開記者會，公布下一階段的計畫。";
    let full = format!("{html}<article><p>{visible}</p></article>");
    assert_eq!(parse(&full), visible);
}

#[test]
fn incomplete_private_ambiguous_or_mismatched_publication_does_not_supply_copy() {
    let html = page();
    for bad in [
        html.replace("NewsArticle", "WebPage"),
        html.replace("2026-12-18", "2026-02-30"),
        html.replacen("26.4", "36.4", 1),
        html.replace("<h3>", "<h3>其他"),
        html.replacen(LEAD, END, 1),
        html.replace("og:description", "description"),
        html.replacen(URL, "https://energy.example.org/releases/other", 1),
        html.replace(
            "<title>",
            "<link rel='canonical' href='https://other.example.org/'><title>",
        ),
        html.replace("<span>", "<span hidden>"),
        html.replace("<div>", "<div class='related'>"),
        html.replace("<td>汽油", "<td data-access='paid'>汽油"),
        html.replace(
            "<template id=\"article\">",
            "<template id=\"article\" class='draft'>",
        ),
        html.replace("<body>", "<body><h1>Other report</h1>"),
        html.replace("<h3>", "<h2>Not published</h2><h3>"),
        html.replace("\"headline\":", "\"isDraft\":true,\"headline\":"),
        html.replace(
            "\"headline\":",
            "\"isAccessibleForFree\":false,\"headline\":",
        ),
        html.replace("<body>", "<body><template><h1>Other report</h1></template>"),
        format!("{html}{html}"),
    ] {
        assert!(parse(&bad).is_empty(), "{}", parse(&bad));
    }
}

#[test]
fn contradictory_embedded_metadata_disqualifies_the_description() {
    let html = page();
    for bad in [
        format!(
            r#"<script type='Application/LD+JSON; charset=utf-8'>{{"@type":"NewsArticle","requiresLogin":true}}</script>{html}"#
        ),
        html.replace(
            "<title>",
            "<link rel='alternate Canonical' href='https://other.example.org'><title>",
        ),
        html.replace("<span>", "<template><span>")
            .replace("</span>", "</span></template>"),
        html.replace("<h3>", "<h3><a href='/other'>")
            .replace("</h3>", "</a></h3>"),
        html.replace("<td>", "<td data-private='true'>"),
        html.replace("<span>", "<span data-page-url='/other'>"),
        html.replace(
            "\"headline\":",
            "\"mainEntityOfPage\":{\"@id\":\"https://example.org/other\"},\"headline\":",
        ),
        html.replace("\"headline\":", "\"isPublic\":false,\"headline\":"),
        html.replace(
            "\"headline\":",
            "\"deletedAt\":\"2026-12-21\",\"headline\":",
        ),
    ] {
        assert_ne!(bad, html);
        assert!(!parse(&bad).contains(END));
    }
}

#[test]
fn an_old_public_release_does_not_become_undated_and_pass_the_freshness_filter() {
    let html = page();
    let article = parse_with_url(&html, URL, "zh");
    assert_eq!(
        article.publish_date.as_deref(),
        Some("2026-12-18T08:00:00+08:00")
    );
    let earlier = format!(
        r#"<meta property="article:published_time" content="2026-12-17T15:00:00+08:00">{html}"#
    );
    assert_eq!(
        parse_with_url(&earlier, URL, "zh").publish_date.as_deref(),
        Some("2026-12-17T15:00:00+08:00")
    );
    let conflict = format!(
        r#"{html}<article><div role="heading" aria-level="1">Other report</div></article>"#
    );
    let rejected = parse_with_url(&conflict, URL, "zh");
    assert!(rejected.text.is_empty());
    assert_eq!(rejected.publish_date, None);
}
