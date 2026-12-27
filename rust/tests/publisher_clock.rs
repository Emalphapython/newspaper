use emalpha_newspaper::{date::resolve, parse_with_url};

const URL: &str = "https://example.com/economy/rail";
const TITLE: &str = "Overnight rail link opens after approval";
const FIRST: &str = "The transport agency said on Tuesday that the first overnight train would leave the capital at midnight.";
const SECOND: &str =
    "The link will serve four towns and carry up to two hundred passengers on each trip.";
const LOCAL: &str = "2024-03-01T06:20:00+09:00";
const UTC: &str = "2024-02-29T21:20:00+00:00";

fn page(meta: &str, visible: &str, record: &str) -> String {
    format!(
        r#"<title>{TITLE}</title>{meta}{record}<article><h1>{TITLE}</h1>
      <time datetime="{visible}">Published</time><p>{FIRST}</p><p>{SECOND}</p></article>"#
    )
}
fn ld(stamp: &str) -> String {
    format!(
        r#"<script type="application/ld+json">{{"@type":"NewsArticle","headline":"{TITLE}","url":"{URL}","datePublished":"{stamp}"}}</script>"#
    )
}
fn published(html: &str) -> Option<String> {
    let parsed = parse_with_url(html, URL, "en");
    assert!(parsed.text.contains(FIRST) && parsed.text.contains(SECOND));
    parsed.publish_date
}

#[test]
fn day_first_comma_and_unpadded_seconds_keep_calendar_validation() {
    for (s, want) in [
        ("1st Jan, 2024", "2024-01-01T00:00:00"),
        ("23rd Dec, 2026 11:15 +0530", "2026-12-23T11:15:00+05:30"),
        ("22 Dec, 2026 03:39 AM", "2026-12-22T03:39:00"),
        ("2026-12-24T5:55:4+08:00", "2026-12-24T05:55:04+08:00"),
    ] {
        assert_eq!(resolve("", &[s.to_owned()]).as_deref(), Some(want), "{s}");
    }
    for s in [
        "31st Nov, 2025",
        "2st Feb, 2026",
        "29 Feb, 2025",
        "31 May,, 2025",
        "23rd Dec, 2026 11:15 +0561",
        "2026-1212-2222",
        "2026-12-24T5:55:60+08:00",
        "2026-12-24T5:55:444+08:00",
        "2026-12-24T5:55:4+25:00",
        "1st Jan,",
    ] {
        assert_eq!(resolve("", &[s.to_owned()]), None, "{s}");
    }
}

#[test]
fn local_metadata_and_a_utc_time_can_supply_a_missing_publication_instant() {
    let meta = format!(r#"<meta name="article:published_time" content="{LOCAL}">"#);
    let html = page(&meta, "2024-02-29T21:20:00.000Z", "");
    let a = parse_with_url(&html, URL, "en");
    assert_eq!(a.publish_date.as_deref(), Some(LOCAL));
    assert!(a.dates.is_empty(), "retain the fork's raw candidate order");
    for bad in [
        page(&meta, "2024-02-29T21:20:01Z", ""),
        page(&meta, UTC, &ld("2024-02-29T21:19:00Z")),
        html.replace("published_time", "modified_time"),
        html.replace("<time ", "<time hidden "),
        html.replace("<time ", "<time class='related' "),
        html.replace("<h1>", "<h1>Other "),
        html.replace(
            "<time ",
            "<time datetime='2024-03-06T23:59:00Z'></time><time ",
        ),
        html.replace("<time ", "<time class='updated' ")
            .replace("Published", "Last updated"),
        html.replace("<article>", "<link rel='canonical' href='/other'><article>"),
        page(&meta.repeat(2), UTC, ""),
        page(&meta, "2024-02-29T21:20:00", ""),
    ] {
        assert_eq!(published(&bad), None, "{bad}");
    }
}

#[test]
fn the_matching_published_record_must_belong_to_this_story() {
    let record = ld("2024-03-01T06:20:00+0900");
    assert_eq!(published(&page("", LOCAL, &record)).as_deref(), Some(LOCAL));
    for bad in [
        record.replace("datePublished", "dateModified"),
        record.replace(TITLE, "Other story"),
        record.replace(URL, "https://example.com/other"),
        record.repeat(2),
        record.replace("NewsArticle", "Event"),
        record.replace("06:20:00", "06:21:00"),
        record.replace("datePublished", "isDeleted\":true,\"datePublished"),
    ] {
        assert_eq!(published(&page("", LOCAL, &bad)), None, "{bad}");
    }
}

#[test]
fn preserve_the_confirmed_local_day_without_moving_the_instant() {
    let property = format!(r#"<meta property="article:published_time" content="{UTC}">"#);
    let article = parse_with_url(&page(&property, LOCAL, &ld(LOCAL)), URL, "en");
    assert_eq!(article.dates, [UTC]);
    assert_eq!(article.publish_date.as_deref(), Some(LOCAL));
    for unconfirmed in [
        page(&property, LOCAL, ""),
        page(&property, LOCAL, &ld(UTC)),
        page(&property, LOCAL, &ld("2024-03-01T06:20:01+09:00")),
        page(&property, LOCAL, &ld(LOCAL).replace(TITLE, "Other story")),
    ] {
        assert_eq!(published(&unconfirmed).as_deref(), Some(UTC));
    }
    let west = "2024-02-29T13:20:00-08:00";
    assert_eq!(
        published(&page(&property, west, &ld(west))).as_deref(),
        Some(UTC)
    );
    let previous = "2024-02-28T09:00:00+01:00";
    assert_eq!(
        published(&page(&property.replace(UTC, previous), LOCAL, &ld(LOCAL))).as_deref(),
        Some(previous)
    );
}

#[test]
fn a_publication_clock_is_neither_a_link_nor_an_update() {
    let meta = format!(r#"<meta name="article:published_time" content="{LOCAL}">"#);
    let html = page(&meta, UTC, "");
    for bad in [
        html.replace("<time ", "<a href='/other'><time ")
            .replace("</time>", "</time></a>"),
        html.replace(&meta, "")
            .replace("<time ", &format!("<div>{meta}</div><time ")),
        html.replace("<time ", "<div itemprop='foo dateModified'><time ")
            .replace("</time>", "</time></div>"),
        html.replace("Published", "Updated: March 1"),
        html.replace("Published", "Last <b>modified</b>"),
        html.replace("Published", " "),
        html.replace("<time ", "<span>Last updated: <time ")
            .replace("</time>", "</time></span>"),
        html.replace("<time ", "<b>Modified</b> <time "),
        html.replace("<time ", "<div itemprop='comment'><time ")
            .replace("</time>", "</time></div>"),
        html.replace(
            "<time ",
            "<div itemscope itemtype='https://schema.org/Comment'><time ",
        )
        .replace("</time>", "</time></div>"),
        html.replace(
            &meta,
            &format!("{meta}<meta name='Article:Published_Time' content='2023-07-01T00:00:00Z'>"),
        ),
    ] {
        assert_eq!(published(&bad), None, "{bad}");
    }
}

#[test]
fn an_unowned_or_conflicting_record_does_not_date_a_report() {
    let record = ld(LOCAL);
    for bad in [
        record.replace(
            &format!(r#""url":"{URL}""#),
            r#""@id":"https://example.com/other#article""#,
        ),
        record.replace(&format!(r#""url":"{URL}","#), ""),
        record.replace(
            r#""datePublished""#,
            r#""@id":"https://example.com/other#article","datePublished""#,
        ),
        format!(
            r#"{record}<script type="application/ld+json">{{"@type":"NewsArticle","url":"https://example.com/other","datePublished":"2021-12-01T12:31:00Z"}}</script>"#
        ),
    ] {
        assert_eq!(published(&page("", LOCAL, &bad)), None, "{bad}");
    }
}

#[test]
fn utc_name_property_and_calendar_rollover_follow_the_same_rule() {
    for (utc, local) in [
        (UTC, LOCAL),
        ("2024-01-01T01:00:00+00:00", "2023-12-31T17:00:00-08:00"),
    ] {
        for attr in ["name", "property"] {
            let meta = format!(r#"<meta {attr}="article:published_time" content="{utc}">"#);
            assert_eq!(
                published(&page(&meta, local, &ld(local))).as_deref(),
                Some(local)
            );
        }
    }
}

#[test]
fn only_completed_streams_can_confirm_top_level_page_metadata() {
    let html = format!(
        r#"<title>{TITLE}</title><body>
        <meta property="og:title" content="{TITLE}"><meta property="og:url" content="{URL}">
        <meta name="article:published_time" content="{LOCAL}">
        <!--$?--><template id="B:1"></template><!--/$-->
        <div hidden id="S:1"><article><h1>{TITLE}</h1><time datetime="{UTC}">06:20</time><p>{FIRST}</p><p>{SECOND}</p></article></div>
        <script>$RC("B:1","S:1")</script>"#
    );
    assert_eq!(published(&html).as_deref(), Some(LOCAL));
    let branded = html.replace(
        &format!("og:title\" content=\"{TITLE}"),
        &format!("og:title\" content=\"{TITLE} | Daily Rail"),
    );
    assert_eq!(published(&branded).as_deref(), Some(LOCAL));
    for bad in [
        html.replace("$RC(", ""),
        html.replace("og:url", "x"),
        html.replace("og:title", "x"),
        html.replace("<div hidden", "<div data-private='true' hidden"),
        html.replace("<time ", "<time hidden "),
    ] {
        assert_eq!(parse_with_url(&bad, URL, "en").publish_date, None, "{bad}");
    }
}
