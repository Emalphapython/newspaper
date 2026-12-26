use emalpha_newspaper::parse_with_url;

const NESTED: &str = "https://example.org/multimedia/region/weather";
const REPORT: &str = "La tormenta inundó tres barrios y obligó a cerrar dos escuelas de la ciudad.";
fn nested_page() -> String {
    format!(
        r#"<link rel="canonical" href="{NESTED}">
    <meta property="og:url" content="{NESTED}">
    <meta property="og:title" content="Inundaciones en el sur">
    <meta property="og:description" content="&lt;span&gt;{REPORT}&lt;/span&gt;
    ">
    <script type="application/ld+json">{{"@type":"VideoObject","name":"Inundaciones en el sur","description":"{REPORT}","uploadDate":"2025-08-14T12:05:00-05:00"}}</script>
    <section><h1>Inundaciones en el sur</h1><div><p><span>{REPORT}</span></p></div></section>
    <div><p>En este sitio utilizamos cookies para personalizar su experiencia y para medir el tráfico. Si continúa navegando, acepta el uso de estos servicios. Puede consultar nuestra política y obtener más información<a href="/politica-de-cookies"> aquí.</a></p><div><button>Entiendo</button></div></div>"#
    )
}

#[test]
fn verified_video_across_routes_beats_a_consent_prompt() {
    let html = nested_page();
    let parsed = parse_with_url(&html, NESTED, "es");
    assert_eq!(parsed.text, REPORT);
    assert_eq!(
        parsed.publish_date.as_deref(),
        Some("2025-08-14T12:05:00-05:00")
    );
    let plain = html
        .replace("&lt;span&gt;", "")
        .replace("&lt;/span&gt;", "");
    assert_eq!(parse_with_url(&plain, NESTED, "es").text, REPORT);
    let date = format!(
        r#"<meta property="article:published_time" content="2025-08-15T08:55:00+02:00">{html}"#
    );
    assert_eq!(
        parse_with_url(&date, NESTED, "es").publish_date.as_deref(),
        Some("2025-08-15T08:55:00+02:00")
    );
}

#[test]
fn nested_video_needs_public_copy_and_one_identity() {
    let html = nested_page();
    for wrong in [
        html.replace("<p><span>", "<p hidden><span>"),
        html.replace("<span>", "<span data-paid='true'>"),
        html.replace("<p><span>", "<p><span>Otra noticia. "),
        html.replace("<div><p><span>", "<div class='related'><p><span>"),
        html.replace("<script", "<template><script")
            .replace("</script>", "</script></template>"),
        html.replace("<h1>", "<h1>Otra "),
        html.replace("href=\"https://example.org", "href=\"https://other.org"),
        html.replace("\"name\":", "\"isDraft\":true,\"name\":"),
        html.replace(
            "\"name\":",
            "\"url\":\"https://example.org/elsewhere\",\"name\":",
        ),
        html.replace("2025-08-14", "2025-02-30"),
        html.replace("&lt;span&gt;", "&lt;span hidden&gt;"),
        format!(r#"<meta property="og:title" content="Different">{html}"#),
    ] {
        let result = parse_with_url(&wrong, NESTED, "es");
        assert!(
            result.text.is_empty(),
            "unexpected {} for {wrong}",
            result.text
        );
        assert!(result.publish_date.is_none());
    }
}

#[test]
fn a_policy_link_in_reporting_is_not_a_consent_prompt() {
    let html = nested_page()
        .replace("En este sitio utilizamos", "El tribunal prohibió el uso de")
        .replace("<div><p>El tribunal", "<article><p>El tribunal")
        .replace("</button></div></div>", "</button></div></article>");
    assert!(parse_with_url(&html, NESTED, "es")
        .text
        .contains("El tribunal"));
}

#[test]
fn a_judgment_with_a_cookie_link_cannot_be_replaced_by_a_clip() {
    let html = nested_page()
        .replace(
            "En este sitio utilizamos",
            "El tribunal multó a la empresa por el uso de",
        )
        .replace("/politica-de-cookies", "/sentencias/cookies");
    let report = parse_with_url(&html, NESTED, "es");
    assert!(report.text.starts_with("El tribunal multó"));
    assert!(report.publish_date.is_none());
}

#[test]
fn a_video_must_belong_to_the_active_story() {
    let page = nested_page();
    for html in [
        page.replace("<script ", "<script data-private='true' "),
        page.replace("\"name\":", "\"isRestricted\":true,\"name\":"),
        page.replace("\"name\":", "\"deletedAt\":\"2026-01-01\",\"name\":"),
        page.replace(
            "\"name\":",
            "\"mainEntityOfPage\":{\"@id\":\"https://example.org/elsewhere\"},\"name\":",
        ),
        page.replace("</h1>", "</h1></section><section>"),
        page.replace("</h1>", "</h1><h2>Más vídeos</h2>"),
        format!(
            r#"<script type="Application/LD+JSON; charset=UTF-8">{{"@type":"NewsArticle","headline":"Otra noticia"}}</script>{page}"#
        ),
    ] {
        let result = parse_with_url(&html, NESTED, "es");
        assert!(result.text.is_empty(), "{html}");
        assert!(result.publish_date.is_none());
    }
}

#[test]
fn dedicated_video_keeps_the_caption_despite_harmless_metadata_variation() {
    let html = PAGE.replace(
        "\"name\":",
        &format!(r#""url":"{URL}/","uploadDate":"2025-02-30","name":"#),
    );
    let html = format!(
        r#"<meta property="og:title" content="Weather update"><script type="application/ld+json">{{"@type":"Event","status":"scheduled"}}</script>{html}"#
    );
    let article = parse_with_url(&html, URL, "en");
    assert_eq!(article.text, parse_with_url(PAGE, URL, "en").text);
    assert!(article.dates.is_empty());
    assert!(article.publish_date.is_none());
}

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
