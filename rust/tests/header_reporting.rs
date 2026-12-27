use emalpha_newspaper::parse_with_url;

const URL: &str = "https://example.net/industry/jobs";
const TITLE: &str = "New factories plan thousands of jobs after expansion";
const DISPLAY: &str = "Corporate survey highlights a shortage of engineers";
const PIC: &str = "https://media.example.net/photo/factory.jpg";
const CAPTION: &str = "The surveyed factories cited financing as their biggest obstacle. Fifteen percent plan to hire an average of 1.6 engineers per plant.";
const LEAD: &str = "Most of the manufacturing firms in the latest industry survey reported lower production costs and an increase in domestic output.";
const LAST: &str = "The industry association said the factories would invest in new equipment to help double their capacity over the next decade.";

fn page() -> String {
    format!(
        r#"<title>{TITLE}</title><meta property="og:title" content="{TITLE}">
        <meta property="og:url" content="{URL}"><meta property="og:image" content="{PIC}">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"{DISPLAY}","mainEntityOfPage":{{"@id":"{URL}/"}}}}</script>
        <article><div><header><h1>{DISPLAY}</h1>
        <figure><img src="{PIC}" alt=""><figcaption>{CAPTION} ©Studio</figcaption></figure>
        </header></div><div><section><p></p><div><p><strong>{LEAD}</strong></p></div>
        <p>{LAST}</p></section></div></article>"#
    )
}
fn body(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn keep_a_public_caption_with_its_confirmed_opening() {
    let html = page();
    let expected = format!("{CAPTION}\n{LEAD}\n\n{LAST}");
    // A card after this story does not change ownership of its own cover.
    let neighbor = format!("{html}<article><h1>Other story</h1></article>");
    assert_eq!(body(&neighbor), expected);
    for x in [
        html.clone(),
        html.replace(" ©Studio", ""),
        html.replace(DISPLAY, TITLE),
    ] {
        let a = parse_with_url(&x, URL, "en");
        assert_eq!(a.title, TITLE);
        assert_eq!(a.text, expected);
        assert_eq!(a.text.split("\n\n").count(), 2);
    }
    let jp="企業の調査では資金調達が最大の障害で、対象となった事業者の１５％が追加の採用を予定しています。";
    assert_eq!(
        body(&html.replace(CAPTION, jp)),
        expected.replace(CAPTION, jp)
    );
}

#[test]
fn a_report_in_a_photo_survives_but_a_credit_alone_keeps_the_retry_available() {
    let html = page();
    let short = html.replace(LEAD, "").replace(LAST, "");
    // A complete report may already have been selected as a photo story.
    assert_eq!(body(&short), format!("{CAPTION} ©Studio"));
    assert!(body(&short.replace("<figure>", "<figure hidden>")).is_empty());
    let credit="© The metropolitan archive and the association of regional photographers. All rights reserved.";
    let attribution = short
        .replace(CAPTION, credit)
        .replace(" ©Studio", "")
        .replace("<figcaption>", "<figcaption itemprop='creditText'>");
    assert!(body(&attribution).is_empty());
    assert!(!body(&html.replace(CAPTION, credit)).contains(credit));
    let duplicated = html.replace(LAST, CAPTION);
    assert_eq!(body(&duplicated).matches(CAPTION).count(), 1);
}

#[test]
fn reject_unrelated_ambiguous_or_hidden_header_images() {
    let html = page();
    for x in [
        html.replace("<figure>", "<figure hidden>"),
        html.replace("<figure>", "<figure data-sponsored='true'>"),
        html.replace("<figure>", "<figure data-private='true'>"),
        html.replace("<figure>", "<figure itemprop='comment'>"),
        html.replace("<header>", "<header aria-hidden='true'>"),
        html.replace("<figcaption>", "<figcaption data-status='deleted'>"),
        html.replace("<img ", "<img hidden "),
        html.replace("<img ", "<img src='/other.jpg'><img "),
        html.replace("og:image", "unverified"),
        html.replace("<img src=", "<img src='/other.jpg' data-src="),
        html.replace(
            "<header>",
            "<header><figure><img src='/other.jpg'></figure>",
        ),
        html.replace("<header>", "<header><h1>Earlier story</h1>"),
        html.replace("<header>", "<header><a href='/other'>")
            .replace("</header>", "</a></header>"),
        html.replace("</header>", "</header><h2>Related stories</h2>"),
        html.replace("</header>", "</header></div></article><article><div>"),
        html.replace(
            "og:url\" content=\"",
            "og:url\" content=\"https://other.test/",
        ),
        html.replace(&format!("<h1>{DISPLAY}"), "<h1>Unrelated market data"),
        html.replace(&format!("{URL}/"), "https://example.net/other"),
    ] {
        assert!(!body(&x).contains(CAPTION), "{x}");
    }
}

#[test]
fn the_primary_image_and_the_visible_caption_must_agree() {
    let html = page();
    let graph = format!(
        r##"{{"@graph":[{{"@type":"Article","headline":"{DISPLAY}","url":"{URL}","image":{{"@id":"#cover"}}}},{{"@type":"ImageObject","@id":"#cover","url":"{PIC}","caption":"{CAPTION} ©Studio"}}]}}"##
    );
    let (before, rest) = html
        .split_once(r#"<script type="application/ld+json">"#)
        .unwrap();
    let (_, after) = rest.split_once("</script>").unwrap();
    let render = |record: &str| {
        format!(r#"{before}<script type="application/ld+json">{record}</script>{after}"#)
    };
    assert_eq!(
        body(&render(&graph)),
        format!("{CAPTION}\n{LEAD}\n\n{LAST}")
    );
    for wrong in [
        graph.replace(PIC, "https://other.test/unrelated.png"),
        graph.replace(CAPTION, "The company sold the factory."),
        graph.replacen("#cover", "#other", 1),
        graph.replace(r##"{"@id":"#cover"}"##, r#""https://other.test/new.jpg""#),
    ] {
        assert_eq!(body(&render(&wrong)), format!("{LEAD}\n\n{LAST}"));
    }
}

#[test]
fn do_not_import_a_credit_or_promotion_or_duplicate_a_split_detail() {
    let html = page();
    for bad in [
        html.replace("<figure>", "<figure class='promotion'>"),
        html.replace("<figure>", "<figure class='promotional'>"),
        html.replace("<figure>", "<figure data-story-id='unverified'>"),
        html.replace(
            &format!(r#"<meta property="og:image" content="{PIC}">"#),
            "",
        )
        .replace(
            "<section>",
            &format!(r#"<section><meta property="og:image" content="{PIC}">"#),
        ),
        html.replace("<figure>", "<figure data-story-url='/sports'>"),
        html.replace("<figcaption>", "<figcaption itemprop='creditText'>"),
        html.replace(
            "<figcaption>",
            "<figcaption>Alternate.</figcaption><figcaption>",
        ),
        html.replace(
            "<img ",
            "<a href='/advert'><img src='/advert.png'></a><img ",
        ),
    ] {
        assert!(!body(&bad).contains(CAPTION), "{bad}");
    }
    let duplicated = html.replace(LAST, &CAPTION.replace(". Fifteen", ".</p><p>Fifteen"));
    let result = body(&duplicated);
    assert_eq!(result.matches("1.6 engineers").count(), 1, "{result}");
}
