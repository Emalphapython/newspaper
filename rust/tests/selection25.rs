use emalpha_newspaper::parse;
const TITLE: &str = "Prices fall despite growth in sales";
const LEAD:&str="The company saw prices fall to a six month low as profits continued to decline in the second quarter.";
fn check(body: &str, expected: &str) {
    let html=format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:description' content='{LEAD}'><div>{body}</div><div>{}</div>", "<p>The latest portfolio news and advice from our experts on the best stocks to buy over the next year.</p>".repeat(15));
    assert_eq!(parse(&html, "en").text, expected);
    for other in [
        html.replace("<p class=", "<p hidden class="),
        html.replace(&format!("content='{LEAD}'"), "content='Different story'"),
    ] {
        assert_ne!(parse(&other, "en").text, expected);
    }
}
#[test]
fn lead_card() {
    check(
        &format!("<div class='kotegTitle'><h2><a>{TITLE}</a></h2><p class='lead'>{LEAD}</p></div>"),
        LEAD,
    );
}
#[test]
fn report() {
    check(&format!("<h1>{TITLE}</h1><span data-ga-body><p class='opening'>{LEAD}</p><div data-broker-button><p>Risk notice</p></div></span>"),LEAD);
}
#[test]
fn chart() {
    let tail = "At the close the share price was below the moving average.";
    check(
        &format!("<h1>{TITLE}</h1><p class='chartanalyse'>{LEAD}<br><br>{tail}</p>"),
        &format!("{LEAD}\n\n{tail}"),
    );
}
#[test]
fn excerpt() {
    check(&format!("<h1>{TITLE}</h1><div class='article-header__excerpt __with-paywall'><div class='introduction'><p class='opening'>{LEAD}</p></div></div><h3 class='paywall-title'>Subscribe</h3>"),LEAD);
}
#[test]
fn keep_selected_report() {
    let paragraphs=(1..=6).map(|n|format!("Report {n} showed that demand had declined across the region and that the market was still recovering from the downturn last year.")).collect::<Vec<_>>();
    let body = format!("<p>{}</p>", paragraphs.join("</p><p>"));
    let expected = paragraphs.join("\n\n");
    let header = format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:description' content='{LEAD}'><h1>{TITLE}</h1>");
    let excerpt = format!(
        "<div class='article-header__excerpt'><div class='introduction'><p>{LEAD}</p></div></div>"
    );
    for wrapper in [
        "main",
        "div class='story-body'",
        "div class='post-content'",
        "div class='prose'",
        "div",
    ] {
        let tag = wrapper.split_whitespace().next().unwrap();
        let html = format!("{header}{excerpt}<{wrapper}>{body}</{tag}>");
        assert_eq!(parse(&html, "en").text, expected, "{wrapper}");
    }
    let story = format!("<article><div class='entry-content'>{body}</div></article>");
    for page in [
        format!("{excerpt}{story}"),
        format!("{story}<div class='kotegTitle'><h2>{TITLE}</h2><p class='lead'>{LEAD}</p></div>"),
        format!("<span data-ga-body><p>{LEAD}</p></span>{story}"),
    ] {
        assert_eq!(parse(&format!("{header}{page}"), "en").text, expected);
    }
}
#[test]
fn reject_side_panels() {
    for wrapper in ["aside", "div role='complementary'", "div class='sponsored'"] {
        let tag = wrapper.split_whitespace().next().unwrap();
        let html=format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:description' content='{LEAD}'><h1>{TITLE}</h1><{wrapper} data-ga-body><p>{LEAD}</p></{tag}><div>{}</div>","<p>The latest portfolio news and advice from our experts on the best stocks to buy over the next year.</p>".repeat(15));
        assert!(!parse(&html, "en").text.contains(LEAD), "{wrapper}");
    }
}
