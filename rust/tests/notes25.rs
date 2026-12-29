use emalpha_newspaper::parse;

const FIRST: &str =
    "The ministry has announced the latest details of the changes in the market this week.";
const LAST: &str = "The figures show that the growth in trade has continued over the last year.";

fn check(markup: &str, expected: &str) {
    let render = |attr: &str| {
        parse(
            &format!(
                "<article><p>{FIRST}</p>{}<p>{LAST}</p></article>",
                markup.replace("MARK", attr)
            ),
            "en",
        )
        .text
    };
    let text = render("");
    assert!(text.contains(expected), "{text}");
    assert!(!render("hidden").contains(expected));
}

#[test]
fn citations() {
    check(
        &format!(
            r#"<div class="research-rich-text" MARK><p>{LAST}</p><h2 id="research-section-8">Sources</h2><p>1. <a href="https://example.org/a">Board report</a></p><p>2. <a href="https://example.org/b">Annual filing</a></p></div>"#
        ),
        "Sources\n\n1. Board report\n\n2. Annual filing",
    );
}
#[test]
fn definitions() {
    check(&format!("<section><ul><li><p><strong>Assets:</strong> {FIRST}</p></li></ul></p></section><section MARK><li><p><strong>SDR:</strong> IMF के अधिकार.</p></li></p></section><section><li><p><strong>Reserve:</strong> {LAST}</p></li></p></section>"),"SDR: IMF के अधिकार.");
}
#[test]
fn diary() {
    check(
        r#"<p class="wp-block-paragraph"><strong><u>DIARY</u></strong></p><p class="wp-block-paragraph"><strong>Tuesday 15 December</strong></p><ul class="wp-block-list" MARK><li>Annual results</li></ul><p class="wp-block-paragraph"><strong>Wednesday 16 December</strong></p><ul class="wp-block-list"><li>Rates decision</li></ul>"#,
        "Tuesday 15 December\n\nAnnual results\n\nWednesday 16 December\n\nRates decision",
    );
}
#[test]
fn table() {
    check("<table MARK><tbody><tr><th colspan='2'>Quarterly contracts</th></tr><tr><th>Company</th><th>Trade</th></tr><tr><td>AmRest</td><td class='xl65'>0,1</td></tr><tr><td>Mabion</td><td class='xl65'>0,2</td></tr></tbody></table>","AmRest 0,1\n\nMabion 0,2");
}
#[test]
fn caption() {
    check("<p MARK class='ac-single-post--marquee--caption'>Image: The CEO at the forum on December 11, 2026.</p>","Image: The CEO at the forum on December 11, 2026.");
}
#[test]
fn unrelated_caption() {
    let html=format!("<article><p>{FIRST}</p><p>{LAST}</p></article><article><p class='ac-single-post--marquee--caption'>Image: Other story</p></article>");
    assert!(!parse(&html, "en").text.contains("Other story"));
}
#[test]
fn preview() {
    let html="<article><div class='article_body'><section class='article_contents'><p id='content_highlight'>中外製薬は8日、医療関係者向けサイトをリニューアルしたと発表した。ケアネットとHOKUTO…</p><div class='guestNotice'>登録</div></section></div></article>";
    assert_eq!(
        parse(html, "ja").text,
        "中外製薬は8日、医療関係者向けサイトをリニューアルしたと発表した。ケアネットとHOKUTO…"
    );
}
#[test]
fn climate() {
    check("<div MARK class='ag-climate'><h3>Climate</h3><div class='ag-climate-card'><span class='k'>Wind</span><span class='v'>4.9 m/s</span><span class='d'>January peak.</span></div></div><h2>Questions people ask about town</h2>","Wind 4.9 m/s January peak.");
}

#[test]
fn hidden_or_promoted_notes() {
    for attr in [
        "class='sponsored'",
        "inert",
        "class='d-none'",
        "class='newsletter'",
        "class='comments'",
        "class='ad'",
        "data-ad-slot='in_article'",
        "class='paid-content'",
        "data-premium='true'",
        "data-paywall='true'",
        "inert",
        "data-sponsored='true'",
        "class='sponsored-post'",
    ] {
        let html=format!("<article><p>{FIRST}</p><div {attr}><div class='ag-climate'><h3>Climate</h3><div class='ag-climate-card'><span>Secret wind</span></div></div><div class='research-rich-text'><p>{LAST}</p><h2 id='research-section-1'>Sources</h2><p>1. <a href='https://example.org/a'>Secret filing</a></p><p>2. <a href='https://example.org/b'>Secret report</a></p></div></div><p>{LAST}</p><h2>Questions people ask about town</h2></article>");
        let text = parse(&html, "en").text;
        assert!(!text.contains("Secret"), "{attr} {text}");
    }
}
#[test]
fn hidden_or_promoted_caption() {
    for attr in [
        "aria-hidden='TRUE'",
        "id='advertisement'",
        "id='ad-slot'",
        "id='related'",
        "data-sponsored='true'",
        "id='sponsored-post'",
        "data-ad-slot='in_article'",
        "class='paid-content'",
        "data-premium='true'",
        "data-paywall='true'",
        "inert",
    ] {
        let marker = match attr.strip_prefix("class='") {
            Some(class) => format!("class='ac-single-post--marquee--caption {class}"),
            None => format!("class='ac-single-post--marquee--caption' {attr}"),
        };
        let html =
            format!("<article><p>{FIRST}</p><p {marker}>Image: Private</p><p>{LAST}</p></article>");
        assert!(!parse(&html, "en").text.contains("Private"), "{attr}");
    }
}
#[test]
fn climate_in_another_story() {
    let html=format!("<article><p>{FIRST}</p><p>Climate change is the reason.</p><h2>Questions people ask about town</h2><p>{LAST}</p></article><article><div class='ag-climate'><h3>Climate</h3><div class='ag-climate-card'><span>Secret wind</span></div></div></article>");
    let text = parse(&html, "en").text;
    assert!(!text.contains("Secret"), "{text}");
    assert!(text.contains("Climate change is the reason."), "{text}");
}

#[test]
fn climate_heading_is_not_a_sentence_prefix() {
    let html=format!("<article><p>{FIRST}</p><p>Climate change is the reason.</p><div class='ag-climate'><h3>Climate</h3><div class='ag-climate-card'><span>Wind</span><span>4.9 m/s</span></div></div><h2>Questions people ask about town</h2><p>{LAST}</p></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains("Climate change is the reason."), "{text}");
    assert!(text.contains("Climate\n\nWind 4.9 m/s"), "{text}");
}

#[test]
fn linked_notes_between_selected_paragraphs() {
    check(
        r#"<h5 class="titolo-articolo">Market rules in November</h5><div class="aref" MARK><a class="aref-link" href="/viewer?x">Ministerial decree of October 15</a> ( <i>GU November 21</i>)</div>"#,
        "Market rules in November\n\nMinisterial decree of October 15 ( GU November 21)",
    );
    check(
        r#"<p MARK>October 29, 2026 &#8211; <a href="https://example.org/a">Medical stockpile audit</a></p>"#,
        "October 29, 2026 – Medical stockpile audit",
    );
}

#[test]
fn keep_editorial_paragraphs_outside_the_ad_slot() {
    let offer = "Our special offer includes a free subscription to the daily newspaper for all new customers in the city.";
    for attr in [
        "data-ad-slot='123'",
        "class='advertisement'",
        "class='advertisement' data-ad-slot='rail'",
        "data-premium='true'",
        "class='paid-content'",
        "data-premium='false'",
        "class='editorial'",
    ] {
        let page = format!(
            "<article><p>{FIRST}</p><div {attr}><p>{offer}</p></div><p>{LAST}</p></article>"
        );
        let text = parse(&page, "en").text;
        assert!(text.contains(FIRST) && text.contains(LAST), "{attr} {text}");
        assert_eq!(
            text.contains(offer),
            matches!(
                attr,
                "data-premium='false'" | "class='editorial'" | "class='advertisement'"
            ),
            "{attr} {text}"
        );
    }
}

#[test]
fn rotating_ads_do_not_change_neighboring_reporting() {
    let lead = "The city council voted to approve the final budget on Tuesday after several months of debate.";
    let end = "Members of the council will return to the city next week to discuss their plans for the coming year.";
    let promo = "<p>Customers who travel to the city will receive a discount on the price of every flight this month.</p>".repeat(3);
    let expected = format!("{lead}\n\n{end}");
    for attr in ["class='advertisement'", "data-ad-slot='987'"] {
        for copy in ["", "<script>renderAdvert()</script>", "<p>Our special offer includes a free subscription to the daily newspaper for all new customers in the city.</p>", &promo] {
            for index in 0..3 {
                let mut blocks = vec![format!("<p>{lead}</p>"), format!("<p>{end}</p>")];
                blocks.insert(index,format!("<div {attr}>{copy}</div>"));
                let page=format!("<article>{}</article>",blocks.concat());
                let text=parse(&page,"en").text;
                if attr=="class='advertisement'" {
                    assert_eq!(text,parse(&page.replace(attr,"class='box'"),"en").text);
                    let facts=text.split("\n\n").filter(|p|*p==lead || *p==end).collect::<Vec<_>>();
                    assert_eq!(facts,[lead,end],"{copy} at {index}");
                    assert!(!text.contains("renderAdvert"));
                } else {
                    assert_eq!(text,expected,"{attr} {copy} at {index}");
                }
            }
        }
    }
}
