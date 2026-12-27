use emalpha_newspaper::parse;

// Reconstructed from paired output. The original page layout was unavailable.
const NOTICE: &str = "<p>This article (“Article”) has been prepared by Example Ltd and its related bodies corporate who are authorised to provide general financial product advice.</p>
<p>Any information/advice provided in this article is general in nature and does not take into account your objectives, financial situation or needs.</p>
<p>This Article may contain information on past performance of particular investments. Please note past performance is neither an indicator nor a guarantee of future performance.</p>
<p>Copyright 2026 Example Ltd. All Rights Reserved. No part of this Article, or its content, may be reproduced in any form without our prior consent.</p>";
const LEAD: &str = "The fleet operator reported a sharp increase in revenue in Australia during the first half of the year.";
const DETAIL: &str = "The company also appointed a new chief executive in October to oversee the expansion of its fleet.";

#[test]
fn financial_notice_alone_leaves_retry_available() {
    assert!(parse(&format!("<article>{NOTICE}</article>"), "en")
        .text
        .is_empty());
}

#[test]
fn keep_reporting_even_between_notice_paragraphs() {
    let mixed = NOTICE.replace("<p>Copyright", &format!("<p>{LEAD}</p><p>Copyright"));
    for body in [
        mixed,
        format!("<p>{LEAD}</p>{NOTICE}"),
        format!("{NOTICE}<p>{LEAD}</p>"),
    ] {
        assert!(parse(&format!("<article>{body}</article>"), "en")
            .text
            .contains(LEAD));
    }
}

#[test]
fn longer_notice_competing_with_a_visible_story() {
    for attr in ["", " hidden"] {
        let html = format!(
            "<article><div{attr}><p>{LEAD}</p><p>{DETAIL}</p></div><div>{NOTICE}</div></article>"
        );
        let text = parse(&html, "en").text;
        if attr.is_empty() {
            assert!(text.contains(LEAD) && text.contains(DETAIL), "{text}");
        } else {
            assert!(text.is_empty(), "{text}");
        }
    }
}

#[test]
fn discard_only_the_disclosure_after_reporting() {
    for html in [
        format!("<main><article><p>{LEAD}</p><p>{DETAIL}</p></article><div>{NOTICE}</div></main>"),
        format!("<article><p>{LEAD}</p><p>{DETAIL}</p>{NOTICE}</article>"),
    ] {
        assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{DETAIL}"));
    }
}

fn disclosure_page(body: &str) -> String {
    format!(
        r#"<main><h1>Annual results</h1>
        <div class="article-body"><div>{body}</div></div>
        <div class="faq"><p>Who prepares this report?</p></div>
        <div class="legal-disclaimer"><div>{NOTICE}</div></div></main>"#
    )
}

#[test]
fn disclosure_cannot_outscore_a_separate_editorial_body() {
    let body = format!("<h2>Key figures</h2><ul><li>Sales rose 17% to $9 million across all regional operations.</li></ul><p>{LEAD}</p><p>{DETAIL}</p>");
    let page = disclosure_page(&body);
    for html in [
        page.clone(),
        page.replace("class=\"article-body\"", "itemprop=\"articleBody\""),
    ] {
        let text = parse(&html, "en").text;
        assert!(
            text.contains("17%") && text.contains(LEAD) && text.contains(DETAIL),
            "{text}"
        );
        assert!(!text.contains("general financial product advice"));
    }
}

#[test]
fn empty_or_hidden_article_is_not_evidence_for_the_faq() {
    for body in [
        String::new(),
        format!("<div hidden><p>{LEAD}</p></div>"),
        format!("<div data-status='draft'><p>{LEAD}</p></div>"),
    ] {
        let text = parse(&disclosure_page(&body), "en").text;
        assert!(text.is_empty(), "{text}");
    }
}
