use emalpha_newspaper::{inspect, parse, parse_with_url};

const REQUEST: &str = "https://m.example.org/economy/price-index/9165";
const HEADLINE: &str =
    "The rail operator will open a station on Tuesday after the work is complete";

fn page(site: &str, label: &str, block: &str) -> String {
    let headlines = (0..8)
        .map(|i| format!("<h2><a href='/local/{i}'>Travel authority update {i}</a></h2>"))
        .collect::<String>();
    format!(
        "<html><head><title>{site}</title><meta property='og:site_name' content='{site}'>
        <meta property='og:type' content='website'><meta property='og:title' content='{site}'>
        <meta property='og:url' content='https://www.example.org'>
        <link rel='canonical' href='https://www.example.org/'></head>
        <body><h1>{site}</h1><main><section>
        <a href='/transport/station/1254'><div title='{label}'></div></a>
        {block}</section>{headlines}</main></body></html>"
    )
}

#[test]
fn a_homepage_slide_is_not_the_requested_story() {
    for (language, site, label) in [
        ("en", "Daily Gazette", HEADLINE),
        (
            "ar",
            "صحيفة المال",
            "المصرف المركزي يعلن عن قراره الجديد بشأن سعر الفائدة في الاجتماع المقبل",
        ),
        (
            "ja",
            "朝刊新聞",
            "輸出回復を受けて貿易収支は４カ月ぶりの黒字。工業製品の輸出は昨年比で１３％増えた。",
        ),
    ] {
        let html = page(site, label, &format!("<div>{label}</div>"));
        let result = inspect(&html, REQUEST, language);
        assert_eq!(result.article.title, site);
        assert_eq!(result.article.language, language);
        assert!(
            result.article.text.is_empty(),
            "{language} returned {label}"
        );
        assert!(result.links.is_empty());
        for tag in ["article", "p"] {
            let story = page(site, label, &format!("<{tag}>{label}</{tag}>"));
            assert_eq!(parse_with_url(&story, REQUEST, language).text, label);
        }
    }
}

#[test]
fn a_homepage_card_with_a_linked_image_can_caption_an_unrelated_slide() {
    let html = page("Daily Gazette", HEADLINE, &format!("<h3>{HEADLINE}</h3>")).replace(
        &format!("<div title='{HEADLINE}'></div>"),
        &format!("<img alt='{HEADLINE}'>"),
    );
    assert!(parse_with_url(&html, REQUEST, "en").text.is_empty());
}

#[test]
fn a_short_report_survives_generic_site_metadata_and_related_headlines() {
    for story in [
        format!("<p>{HEADLINE}</p>"),
        format!("<article class='ads'>{HEADLINE}</article>"),
        format!("<section itemprop='articleBody'>{HEADLINE}</section>"),
        format!("<div class='article-body'>{HEADLINE}</div>"),
        format!("<div>{HEADLINE}</div><p>The investment totals $54 million.</p>"),
    ] {
        let html = page("Daily Gazette", HEADLINE, &story);
        let text = parse_with_url(&html, REQUEST, "en").text;
        assert!(text.contains(HEADLINE), "{story} produced {text}");
    }
}

#[test]
fn one_link_or_generic_metadata_alone_cannot_invalidate_a_story() {
    let html = page("Daily Gazette", HEADLINE, &format!("<div>{HEADLINE}</div>"));
    for other in [
        html.replace("website", "article"),
        html.replace(
            "/transport/station/1254",
            "/economy/price-index/9165?src=slide",
        ),
        html.replace("/transport/station/1254", "/other/price-index/9165/"),
        html.replace("https://www.example.org/", REQUEST),
        html.replace(
            "property='og:url' content='https://www.example.org'",
            &format!("property='og:url' content='{REQUEST}'"),
        ),
        html.replace("title='The rail", "title='An unrelated"),
        html.replace(
            "</head>",
            "<meta property='og:type' content='article'></head>",
        ),
        html.replace("</head>", "<base href='https://other.test/'></head>"),
        html.replace(
            "<h1>Daily Gazette",
            "<h1>Public works budget and new investments",
        ),
        html.replace(
            "</main>",
            "<article><p>Independent reporting.</p></article></main>",
        ),
    ] {
        let text = parse_with_url(&other, REQUEST, "en").text;
        assert!(text.contains(HEADLINE), "{other} produced {text}");
    }
    assert_eq!(parse(&html, "en").text, HEADLINE);
    assert_eq!(
        parse_with_url(&html, "https://www.example.org/", "en").text,
        HEADLINE
    );
}

#[test]
fn an_inactive_link_is_not_proof_that_the_visible_text_belongs_elsewhere() {
    let html = page("Daily Gazette", HEADLINE, &format!("<div>{HEADLINE}</div>"));
    for other in [
        html.replace("<a href='/transport", "<a hidden href='/transport"),
        html.replace("<div title=", "<div aria-hidden='true' title="),
        html.replace("<a href='/transport", "<template><a href='/transport")
            .replacen("</a>", "</a></template>", 1),
        html.replace("<a href='/transport", "<div hidden><a href='/transport")
            .replacen("</a>", "</a></div>", 1),
    ] {
        assert_eq!(parse_with_url(&other, REQUEST, "en").text, HEADLINE);
    }
}
