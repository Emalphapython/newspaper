use emalpha_newspaper::parse_with_url;

const TITLE: &str = "Central bank releases its annual forecast";
const URL: &str = "https://press.example/economy";
const INTRO: &str =
    "The bank revised its estimate for the year after a survey of the country's largest firms.";
const GROWTH: &str =
    "The bank expects output to rise by only 0.5% this year, down from the previous estimate.";
const RATE: &str = "The committee raised the rate from 4.50% to 4.75% in a split vote on Tuesday.";
const END: &str =
    "Members of the board will meet again in June after the government releases its figures.";
const QUOTE: &str =
    "The governor called the decision \"a necessary step\" to restore stability to the market.";
const FINISH: &str = "The minutes of the meeting will be made public at the end of the month.";

fn page(content: &str, declared: &str) -> String {
    let record = serde_json::json!({
        "@type": "NewsArticle", "headline": TITLE, "url": format!("{URL}/"),
        "isAccessibleForFree": true, "articleBody": declared
    });
    format!(
        "<title>{TITLE}</title><meta property='og:type' content='article'>\
        <meta property='og:title' content='{TITLE}'><meta property='og:url' content='{URL}/'>\
        <script type='application/ld+json'>{record}</script><main><h1>{TITLE}</h1>\
        <div>{content}</div></main>"
    )
}

fn report(content: &str, declared: &str) -> String {
    parse_with_url(&page(content, declared), URL, "en").text
}

#[test]
fn visible_opening_blocks_belong_to_the_same_declared_report() {
    let content = format!(
        "<article class='article-body lead'><p>{INTRO}</p></article>\
         <section><a href='/elsewhere'><article><h2>Other news from the capital</h2></article></a></section>\
         <article class='article-body'><p><strong>{GROWTH}</strong></p></article>\
         <div class='banner'>Our latest offer</div>\
         <article class='article-body'><h2>Rate decision</h2><p>{RATE}</p></article>\
         <article class='article-body last'><p>{QUOTE}</p><p>{END}</p><p>{}</p></article>",
         FINISH.replace("the meeting", "<strong><a href='/minutes'>the meeting</a></strong>")
    );
    let lines = [INTRO, GROWTH, "Rate decision", RATE, QUOTE, END, FINISH];
    let declared = lines.join(" ").replace('"', r#"\""#);
    assert_eq!(report(&content, &declared), lines.join("\n\n"));
}

#[test]
fn a_partial_record_or_a_different_owner_cannot_authorize_a_join() {
    let content = format!(
        "<article class='article-body lead'><p>{INTRO}</p></article>\
         <article class='article-body'><p>{GROWTH}</p><p>{RATE}</p><p>{END}</p></article>"
    );
    let declared = [INTRO, GROWTH, RATE, END].join(" ");
    let expected = [GROWTH, RATE, END].join("\n\n");
    assert_eq!(
        report(&content, &declared),
        [INTRO, GROWTH, RATE, END].join("\n\n")
    );
    for attr in [
        "hidden",
        "data-article-id='other'",
        "data-paid='true'",
        "data-story-url='/other'",
        "role='article' data-href='/other'",
        "data-publication-status='draft'",
        "itemprop='comment'",
    ] {
        let changed = content.replacen("<article ", &format!("<article {attr} "), 1);
        assert_eq!(report(&changed, &declared), expected, "{attr}");
    }
    for changed in [
        declared.replace(INTRO, ""),
        declared.replace(RATE, "The committee voted to hold the rate at 4.50%."),
        format!("{declared} Additional withheld details."),
    ] {
        assert_eq!(report(&content, &changed), expected);
    }
    let full = page(&content, &declared);
    for changed in [
        full.replace("<main>", "<meta name='access' content='private'><main>"),
        full.replace("\"isAccessibleForFree\":true", "\"isAccessibleForFree\":false"),
        full.replace("<h1>", "<h1 data-story-url='/different'>"),
        full.replace("<main>", "<meta property='og:type' content='website'><main>"),
        full.replace("economy/", "another-report/"),
        full.replace("<main>", "<h1>Another story</h1><main>"),
        full.replace("<main>", "<script type='application/ld+json'>{\"@type\":\"NewsArticle\",\"headline\":\"Other\"}</script><main>"),
    ] {
        assert_eq!(parse_with_url(&changed, URL, "en").text, expected, "{changed}");
    }
}

#[test]
fn wrapped_forecast_lines_and_each_table_row_keep_their_context() {
    let forecasts = ["Inflation: 2.8%", "Growth: 0.5%", "Interest rate: 4.75%"];
    let list = forecasts
        .map(|s| format!("<li><div><div><p>{s}</p></div></div></li>"))
        .join("");
    let table = "<div><div><div class='responsive-table'><table><tbody>\
        <tr><th><p>Asset</p></th><th><p>Price</p></th></tr>\
        <tr><td><p>GOLD</p></td><td><p>4100</p></td></tr>\
        <tr><td><p>OIL</p></td><td><p>74</p></td></tr></tbody></table></div></div></div>";
    let content = format!(
        "<p>{INTRO}</p><p>{GROWTH}</p><p>The committee's projections:</p><ul>{list}</ul>\
        <p>{RATE}</p><p><strong>Expected prices</strong></p>{table}<p>{END}</p><p>{FINISH}</p>"
    );
    let expected = [
        INTRO,
        GROWTH,
        "The committee's projections:",
        forecasts[0],
        forecasts[1],
        forecasts[2],
        RATE,
        "Expected prices",
        "Asset Price",
        "GOLD 4100",
        "OIL 74",
        END,
        FINISH,
    ]
    .join("\n\n");
    assert_eq!(report(&content, &content), expected);
    for changed in [
        content.replace("<ul>", "<ul hidden>"),
        content.replace("<li>", "<li data-post-id='unrelated'>"),
        content.replace("<td>", "<td data-private='true'>"),
        content.replace("GOLD", "<a href='/promoted'>GOLD</a>"),
        content.replace(
            "Growth: 0.5%",
            "<span data-story-url='/other'>Growth: 0.5%</span>",
        ),
    ] {
        let extracted = report(&changed, &content);
        assert!(
            extracted.contains(INTRO) && !extracted.contains("GOLD") && !extracted.contains("2.8%"),
            "{extracted}"
        );
    }
}
