use emalpha_newspaper::parse;
const INTRO: &str =
    "The local financial board issued its report on the new costs for the coming year.";
fn extract(block: &str) -> String {
    parse(&format!(r#"<div class="article-content"><div class="text-content"><p>{INTRO}</p>{block}</div></div>"#),"en").text
}
#[test]
fn price_lines_follow_selected_intro() {
    let block="<p><strong>Report</strong><br>Here are the new prices for several cities:</p><p>* London: 69,44 TL<br>* Ankara: 70,44 TL<br>* Izmir: 70,64 TL</p>";
    let text = extract(block);
    assert!(
        text.contains("* London: 69,44 TL\n\n* Ankara: 70,44 TL\n\n* Izmir: 70,64 TL"),
        "{text}"
    );
    for marker in ["hidden", "class='premium'", "class='related'"] {
        assert!(!extract(&block.replace("<p>*", &format!("<p {marker}>*"))).contains("70,44"));
    }
}
#[test]
fn linked_names_are_not_links_to_other_stories() {
    let rows = ["Acme", "Beta", "Zulu"]
        .map(|label| format!(r#"<p><a href="/x">{label}</a>: Old price 25, new price 36 TL</p>"#))
        .join("");
    let text=extract(&format!("<h3>Revised price targets for banks</h3>{rows}<h3>Next quarter forecast</h3><p>{INTRO} Other news.</p>"));
    let paid = rows.replace("href=", "rel='sponsored' href=");
    assert!(!extract(&format!("<h3>Special offers today</h3>{paid}<h3>Next quarter forecast</h3><p>{INTRO} Other news.</p>")).contains("new price 36 TL"));
    assert_eq!(text.matches("new price 36 TL").count(), 3, "{text}");
    assert!(text.find("Beta:").unwrap() < text.find("Next quarter").unwrap());
}
#[test]
fn ranked_table_must_agree_with_final_paragraph() {
    let html="<div class='ck-editor article'><p>The largest holders were Japan 1094.0 billion and Britain 944.9 billion by the end of the year.</p><p>&nbsp;</p><table cellpadding=\"0\"><tr><td>Rank</td><td>Country</td><td>Value</td></tr><tr><td>1</td><td>Japan</td><td>1094.0</td></tr><tr><td>2</td><td>Britain</td><td>944.9</td></tr><tr><td>3</td><td>Belgium</td><td>503.4</td></tr></table></div>".replace("<td>","<td><p>").replace("</td>","</p></td>");
    assert!(parse(&html, "en").text.contains("3 Belgium 503.4"));
    for bad in [
        html.replace("<table ", "<table hidden "),
        html.replacen("1094.0", "1000.0", 1),
    ] {
        assert!(!parse(&bad, "en").text.contains("503.4"));
    }
}

#[test]
fn page_ad_layout_is_not_a_table_ad() {
    let lead="Japan led the list of holders in 2026 at 1094.0 billion, followed by Britain 944.9 billion.";
    let table="<table cellpadding=\"0\"><tr><td>1</td><td>Japan</td><td>1094.0</td></tr><tr><td>2</td><td>Britain</td><td>944.9</td></tr><tr><td>3</td><td>Belgium</td><td>503.4</td></tr></table>".replace("<td>","<td><p>").replace("</td>","</p></td>");
    let page = format!(
        "<body class='bg-from-ad'><div class='ck-editor article'><p>{lead}</p>{table}</div></body>"
    );
    assert!(parse(&page, "en").text.contains("3 Belgium 503.4"));
    let labeled = page.replace("class='ck-editor article'", "class='ad'");
    assert!(parse(&labeled, "en").text.contains("3 Belgium 503.4"));
    for other in [
        page.replace("class='ck-editor article'", "class='ad' data-ad-slot='1'"),
        page.replacen("1094.0", "11094.0", 1),
        page.replacen("1094.0", "1094.05", 1),
        page.replace("Japan led", "Britain led"),
    ] {
        assert!(!parse(&other, "en").text.contains("503.4"));
    }
}

#[test]
fn heading_and_spaced_price_rows() {
    let block="<h3>Today's grain prices</h3><div></div><div>Wheat: 11 USD</div><div></div><div>Oats: 12 USD</div><div>Rice: 17 USD</div><p>Here are the city rates:</p>";
    let text = parse(
        &format!("<article><div><p>{INTRO}</p>{block}</div></article>"),
        "en",
    )
    .text;
    assert!(text.contains("Wheat: 11 USD"), "{text}");
}
