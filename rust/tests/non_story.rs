use emalpha_newspaper::{diagnose, parse};

const CONTROL: &str = "Tap to enable a layout that focuses on the article.";
const CREDIT: &str = "Por Fiorella Cubas 28/12/2026, 04:22 p.m.";
const TITLE: &str = "Regional investment outlook";

fn page(body: &str) -> String {
    let paragraphs = body.replace("\n\n", "</p><p>");
    format!(
        r#"<html><head><title>{TITLE}</title>
        <meta property="article:published_time" content="2026-12-28T16:22:52-05:00"></head>
        <body><article><h1>{TITLE}</h1><p>{paragraphs}</p></article></body></html>"#
    )
}

fn expect_retry(body: &str, lang: &str) {
    let html = page(body);
    let article = parse(&html, lang);
    assert!(article.text.is_empty(), "{body} -> {}", article.text);
    assert_eq!(article.title, TITLE);
    assert_eq!(
        article.publish_date.as_deref(),
        Some("2026-12-28T16:22:52-05:00")
    );
    assert_eq!(diagnose(&html, &article).status, "no_evidence");
}

#[test]
fn a_reading_control_alone_leaves_retry_available() {
    for (lang, body) in [
        ("en", CONTROL),
        ("en", "Click here to activate reader mode."),
        ("es", "Toca para activar el modo de lectura."),
        ("fr", "Cliquez pour activer le mode de lecture."),
        ("pt", "Clique para ativar o modo de leitura."),
    ] {
        expect_retry(body, lang);
    }
}

#[test]
fn an_author_and_publication_stamp_alone_leave_retry_available() {
    for (lang, body) in [
        ("es", CREDIT),
        ("en", "Por María del Río 22/03/2025, 10:20 a. m."),
        ("pt", "Por João Batista 22/03/2025 09:10"),
        ("fr", "Par Léa Dubois | 22/03/2025 10:20"),
        ("en", "By Amina O’Neill\n\n2025-03-22 09:10"),
    ] {
        expect_retry(body, lang);
    }
    expect_retry(&format!("{CONTROL}\n\n{CREDIT}"), "en");
}

#[test]
fn mixed_notices_are_still_not_reporting() {
    let signup = "Sign up for our newsletter.";
    for notice in [CONTROL, CREDIT] {
        let body = format!("{signup}\n\n{notice}");
        expect_retry(&body, "en");
        let fact = "Gold rose 4%.";
        let output = parse(&page(&format!("{body}\n\n{fact}")), "en").text;
        assert_eq!(output.matches(fact).count(), 1, "{body} -> {output}");
    }
}

#[test]
fn retain_short_reporting_alongside_interface_text_or_a_byline() {
    for (lang, fact) in [
        ("en", "The bank cut rates to 3%."),
        ("es", "Las ventas crecieron 6%."),
        ("ja", "株価は３％上昇した。"),
        ("ko", "금리가 3%로 내렸다."),
    ] {
        for body in [
            fact.to_owned(),
            format!("{CONTROL}\n\n{fact}"),
            format!("{fact}\n\n{CREDIT}"),
            format!("{CREDIT} {fact}"),
        ] {
            let output = parse(&page(&body), lang).text;
            assert_eq!(output.matches(fact).count(), 1, "{body} -> {output}");
        }
    }
}

#[test]
fn preserve_quotations_and_substantive_date_references() {
    for (lang, body) in [
        ("en", "The app now says “Tap to enable reading mode.”"),
        (
            "en",
            "Tap to enable reader mode. Demand for the software rose 5%.",
        ),
        ("en", "By 2025-03-22 09:10, oil was up 4%."),
        (
            "es",
            "Por mayoría el Senado aprobó el presupuesto el 28/12/2026, 04:22 p.m.",
        ),
        ("en", "By Lina Vega 30/02/2025, 18:10"),
    ] {
        assert_eq!(parse(&page(body), lang).text, body);
    }
}

#[test]
fn a_title_case_dispatch_is_not_a_personal_name() {
    for line in [
        "By Court Order Trading Suspended 2025-01-30 08:00",
        "Por Orden Judicial Cierre Total 22/02/2025 11:22",
    ] {
        assert!(parse(&page(line), "en").text.contains(line));
    }
}

#[test]
fn a_split_author_stamp_and_control_leave_retry_available() {
    let stamp = "By Amina O’Neill\n\n2025-03-22 09:10";
    expect_retry(&format!("{CONTROL}\n\n{stamp}"), "en");
    expect_retry(&format!("{stamp}\n\n{CONTROL}"), "en");
    let fact = "The pier closed.";
    let html = page(&format!("{stamp}\n\n{fact}"));
    assert!(parse(&html, "en").text.contains(fact));
}
