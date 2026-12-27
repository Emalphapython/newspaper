use emalpha_newspaper::parse;

const OPEN: &str =
    "The cost of living rose again in the capital as the government withdrew fuel subsidies.";
const CLOSE: &str =
    "Economists said the central bank would review the figures at its next meeting in January.";

fn outline() -> String {
    let sections = (1..=12).map(|i| format!("<li><h2>{i}. Market overview</h2><p>Key facts and figures for the year</p><ol><li>Overview of the market and its size</li><li>Growth by region and by sector</li></ol></li>")).collect::<String>();
    format!("<ol class='toc-root list-unstyled'>{sections}</ol>")
}

#[test]
fn report_outline_does_not_displace_public_copy() {
    let html = format!("<div class='tab-content'>
        <div role='tabpanel' class='tab-pane active show'><h1>Inflation rises</h1><p>{OPEN}</p><aside>Buy the report</aside><p>{CLOSE}</p>
        <div class='company-panel'><p>Interactive company directory for the report.</p>
          <div class='company-toolbar'><input type='text'><select><option>Sort by rank</option></select></div>
          <div><table><tr><td>Corporate directory listings</td></tr></table></div></div></div>
        <div role='tabpanel' class='tab-pane'><div>{}</div></div></div>",outline());
    assert_eq!(parse(&html, "en").text, format!("{OPEN}\n\n{CLOSE}"));
    let static_table = html.replace("<input type='text'>", "");
    assert!(parse(&static_table, "en")
        .text
        .contains("Interactive company directory"));
}

#[test]
fn outline_alone_cannot_replace_restricted_copy() {
    let html = format!(
        "<div class='subscriber-only'><p>{OPEN}</p></div><div role='tabpanel'>{}</div>",
        outline()
    );
    assert_eq!(parse(&html, "en").text, "");
}

#[test]
fn ordinary_numbered_reporting_remains() {
    let html = format!(
        "<div role='tabpanel'>{}</div>",
        outline().replace("toc-root", "findings")
    );
    assert!(parse(&html, "en").text.contains("Growth by region"));
}

#[test]
fn the_active_article_takes_priority_over_a_long_methodology_tab() {
    let methods = "This section explains the methods we use to collect, aggregate and check the monthly industry statistics.";
    let background = format!("<p>{methods}</p>").repeat(18);
    let page = format!(
        r#"<main><section class="pane on" id="report"><article><h1>Prices rose in the capital</h1>
        <div><p>{OPEN}</p><p>{CLOSE}</p></div></article></section>
        <section class="pane" id="details"><div>{background}</div></section></main>"#
    );
    // The publisher also renders a directory of company cards as articles.
    let cards = "<article><h3>Capital Bikes</h3><p>The company has dealerships in three major cities.</p></article>".repeat(4);
    for active in [
        page.clone(),
        page.replace(&background, &format!("{background}{cards}")),
        page.replace("pane on", "tab-pane active")
            .replace("class=\"pane\"", "class=\"tab-pane\""),
        page.replace("pane on", "pane is-active"),
        format!(
            r#"<script type="application/ld+json">{{"@type":"WebSite","headline":"Publisher home"}}</script>{page}"#
        ),
    ] {
        let text = parse(&active, "en").text;
        assert!(text.contains(OPEN) && text.contains(CLOSE), "{text}");
        assert!(!text.contains(methods));
    }
    for ordinary in [
        page.replacen("<div>", "<div><h2><a href='/other'>Other news</a></h2>", 1),
        page.replace("<h1>", "<a href='/other'><h1>")
            .replace("</h1>", "</h1></a>"),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","headline":"A different report"}}</script>{page}"#
        ),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","headline":"Prices rose in the capital","url":"https://example.com/something-else"}}</script>{page}"#
        ),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","headline":"Prices rose in the capital","isAccessibleForFree":false}}</script>{page}"#
        ),
        format!(r#"<link rel="canonical" href="https://example.com/something-else">{page}"#),
        page.replace(
            "</div></article>",
            "<p data-status='draft'>An unrelated preliminary estimate.</p></div></article>",
        ),
        page.replace(&background, &format!("<article>{background}</article>")),
        page.replace(
            "<main>",
            "<meta property='og:title' content='Unrelated story'><main>",
        ),
        page.replacen("<div>", "<div data-status='draft'>", 1),
        page.replacen("<div>", "<div data-page-url='/another'>", 1),
        page.replace(&background, &format!("<p>{OPEN} {CLOSE}</p>{background}")),
        page.replace(OPEN, &format!("{}…", &OPEN[..68]))
            .replace(CLOSE, &format!("{}...", &CLOSE[..70])),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","headline":"Prices rose in the capital","articleBody":"{methods}"}}</script>{page}"#
        ),
        page.replace("pane on", "pane"),
        page.replace("class=\"pane\"", "class=\"pane on\""),
        page.replace("<article>", "<article hidden>"),
        page.replace(&format!("<p>{CLOSE}</p>"), ""),
        page.replace("<article>", "<article data-page-url='/different'>"),
        page.replace("<h1>", "<h1 hidden>"),
        page.replace("<h1>", "<h1><a href='/other'>More news</a>"),
        page.replace(CLOSE, OPEN),
        page.replace(
            "<main>",
            "<title>Baseball scores from around the world</title><main>",
        ),
        page.replace(
            &format!("<p>{OPEN}"),
            &format!("<p data-status='draft'>{OPEN}"),
        ),
        page.replace(
            &background,
            &format!("<p>{OPEN}</p><p>{CLOSE}</p>{background}"),
        ),
        page.replace(
            &background,
            &format!("<article itemprop='articleBody'>{background}</article>"),
        ),
    ] {
        assert!(parse(&ordinary, "en").text.contains(methods), "{ordinary}");
    }
}
