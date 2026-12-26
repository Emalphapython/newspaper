use emalpha_newspaper::parse_with_url;
const URL: &str = "https://example.org/video/weather";
const PAGE: &str = r#"<meta property="og:title" content="Weather update"><meta property="og:url" content="https://example.org/video/weather/"><meta property="og:description" content="The forecaster explains why the first rain ...">
<h1>Weather update</h1>
<script type="application/ld+json">[{"@type":"VideoObject","name":"Weather update","description":"The forecaster explains why the first rain will arrive later than expected in the west of the country."}]</script>
<article><header><figure><figcaption class="figure-caption mt-1 px-1"><span>The forecaster explains why the first rain will arrive later than expected in the west of the country.</span></figcaption></figure></header></article>"#;
#[test]
fn video_caption() {
    let text = parse_with_url(PAGE, URL, "en").text;
    assert_eq!(text,"The forecaster explains why the first rain will arrive later than expected in the west of the country.");
    for icon in [
        "<i class='icon' aria-hidden='true'></i>",
        "<button aria-label='Play'></button>",
        "<span hidden>controls</span>",
    ] {
        let with_controls = PAGE.replace("</figcaption>", &format!("{icon}</figcaption>"));
        assert_eq!(
            parse_with_url(&with_controls, URL, "en").text,
            text,
            "{icon}"
        );
    }
}
#[test]
fn reject_unconfirmed_video() {
    for page in [
        PAGE.replace("<figure>", "<figure hidden>"),
        PAGE.replace(
            "</figcaption>",
            "<span data-access='paid'>draft information</span></figcaption>",
        ),
        PAGE.replace("<article>", "<article data-access='subscription-only'>"),
        PAGE.replace("<span>", "<span aria-hidden='true'>"),
        PAGE.replace("Weather update</h1>", "Different</h1>"),
        PAGE.replace("VideoObject", "Other"),
        PAGE.replace("\"name\":", "\"isAccessibleForFree\":false,\"name\":"),
        PAGE.replace("<span>The", "<span>Another"),
        format!("<link rel='canonical' href='https://example.org/video/other'>{PAGE}"),
    ] {
        assert!(parse_with_url(&page, URL, "en").text.is_empty(), "{page}");
    }
}
#[test]
fn public_story_in_page_wide_ad_layout() {
    let page = format!("<div class='main' id='ad_portal'><article>{PAGE}</article></div>");
    assert!(parse_with_url(&page, URL, "en").text.contains("first rain"));
    assert!(
        parse_with_url(&page.replace("<div ", "<div hidden "), URL, "en")
            .text
            .is_empty()
    );
}

#[test]
fn publication_times_do_not_hide_a_verified_video_summary() {
    let time = r#"<div class="date-time"><span class="published-date-time">Published<!-- -->: Feb. 14, 2025 at 3:40 PM EST</span><span>|</span><span class="updated-date-time">Updated: 15 hours ago</span></div>"#;
    let page = format!("{PAGE}{time}");
    let summary = "The forecaster explains why the first rain will arrive later than expected in the west of the country.";
    assert_eq!(parse_with_url(&page, URL, "en").text, summary);
    for flag in [
        "data-restricted='true'",
        "data-subscriber-only='true'",
        "data-is-paid='true'",
        "data-paywalled='true'",
        "class='subscription-required'",
        "class='restricted'",
        "class='article-lock'",
    ] {
        let gated = page.replace("<span>The", &format!("<span {flag}>The"));
        assert!(
            !parse_with_url(&gated, URL, "en").text.contains(summary),
            "{flag}"
        );
    }
    for variant in [
        page.replace("<figure>", "<figure hidden>"),
        page.replace("<article>", "<article class='subscription-only'>"),
        page.replace("<article>", "<article data-paid='true'>"),
        page.replace("<span>", "<span data-access='paid'>"),
        page.replace("Weather update</h1>", "Different story</h1>"),
        page.replace("VideoObject", "Other"),
        page.replace("\"name\":", "\"isAccessibleForFree\":false,\"name\":"),
        page.replace("<span>The", "<span>Different"),
    ] {
        assert!(!parse_with_url(&variant, URL, "en").text.contains(summary));
    }
    let report = "The management board followed the town hall meeting with a vote to delay the start of work until Monday.";
    let written = format!("{PAGE}<article><p>{report}</p><p>{report}</p></article>{time}");
    assert!(parse_with_url(&written, URL, "en").text.contains(report));
    let mislabeled = page.replace("15 hours ago", &format!("{report} {report}"));
    assert!(parse_with_url(&mislabeled, URL, "en").text.contains(report));
    let news = "3 miners dead, 12 missing after mine fire. Rescue efforts halted.";
    assert!(
        parse_with_url(&page.replace("15 hours ago", news), URL, "en")
            .text
            .contains(news)
    );
}
