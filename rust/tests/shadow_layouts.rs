use emalpha_newspaper::parse;

const LEAD: &str =
    "The commission published a report on electricity costs after a year of public consultations.";
const END: &str =
    "Households will receive a credit on their bills starting in the first week of September.";

#[test]
fn differently_styled_continuous_stories() {
    let title = "Energy commission approves new credits";
    let extra=(0..9).map(|i|format!("<p>Unrelated company number {i} said it had raised additional funds to expand into overseas markets this year.</p>")).collect::<String>();
    let h=format!("<title>{title}</title><meta property='og:title' content='{title}'><div class='primary'><h1>{title}</h1><p>{LEAD}</p><p>{END}</p></div><div class='following'><h1>Companies raise funds for new plans</h1>{extra}</div><div class='following'><h1>Investment plans in the coming year</h1>{extra}</div>");
    let v = parse(&h, "en");
    assert!(
        v.text.contains(LEAD) && v.text.contains(END) && !v.text.contains("Unrelated"),
        "{}",
        v.text
    );
}
#[test]
fn abstract_with_usage_chart() {
    let sources = (0..8)
        .map(|i| format!("<p>Reference {i}. {END}</p>"))
        .collect::<String>();
    let h=format!("<article><div><section class='item abstract'><h2>Abstract</h2><p>{LEAD}</p></section><section class='item downloads_chart'><h2>Usage</h2><div><canvas></canvas></div></section><section class='item references'><h2>References</h2>{sources}</section></div></article>");
    let v = parse(&h, "en");
    assert!(v.text.contains(LEAD) && !v.text.contains("Reference 1"));
}
#[test]
fn short_news_inside_inert_form() {
    let text="本次比赛共历时五天，分为预赛、半决赛、决赛三个阶段，共有八个专业的代表队参加了比赛。比赛结束后，组委会还评选出了体育道德风尚奖和优秀运动员。";
    let h=format!("<form><div><div class='v_news_content'><p>大学足球联赛昨日闭幕。</p><p>{text}</p></div></div></form>");
    assert!(parse(&h, "zh").text.contains(text));
    assert!(
        !parse(&h.replace("<form>", "<form><input type=email>"), "zh")
            .text
            .contains(text)
    );
}
#[test]
fn taxonomy_in_article_permalink() {
    let h=format!("<main><div class='container article_scroll_post_httpsnewscomshare-market-bank-share-price-news-today'><article><p>{LEAD}</p><p>{END}</p></article></div></main>");
    assert!(parse(&h, "en").text.contains(LEAD));
    assert!(!parse(&h.replace("container", "container share"), "en")
        .text
        .contains(LEAD));
}
#[test]
fn raw_pdf_is_not_html() {
    let h = format!("%PDF-1.7\n1 0 obj\n<p>{LEAD}</p><p>{END}</p>");
    assert!(parse(&h, "en").text.is_empty());
}

#[test]
fn encoded_pdf_payload_is_not_a_story() {
    let encoded = format!("JVBERi0xLjcK{}", "QUFB".repeat(256));
    let page = format!("<article><p>{encoded}</p></article>");
    assert!(parse(&page, "en").text.is_empty());
    let story=format!("<article><p>JVBERi0xLjcK is an example of an encoded file header. {LEAD}</p><p>{END}</p></article>");
    assert!(parse(&story, "en").text.contains(END));
    assert!(parse(&page.replace("JVBERi0x", "MONEYnow"), "en")
        .text
        .contains("MONEYnow"));
}

#[test]
fn share_in_verified_relative_article_path() {
    let h = format!(
        "<main><article><div class='story article_scroll_post_financebank-share-price-42' data-page-url='/finance/bank-share-price-42'>
        <p>{LEAD}</p><div class='share'><p>Share this story with friends</p></div><p>{END}</p></div></article></main>"
    );
    let text = parse(&h, "en").text;
    assert!(text.contains(LEAD) && text.contains(END));
    assert!(!text.contains("friends"));
    for other in [
        h.replace("/finance/", "/sports/"),
        h.replace("story article", "share article"),
        h.replace("bank-share", "bank-promo-share"),
        h.replace("article>", "section>"),
    ] {
        assert!(!parse(&other, "en").text.contains(LEAD));
    }
}
