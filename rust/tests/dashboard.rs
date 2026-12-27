use emalpha_newspaper::parse;

#[test]
fn a_masked_price_grid_alone_leaves_the_article_retryable() {
    let quotes = "<p>+9,5% 21.450,0 Strong Buy 2,42 Aaaaaaa</p><p>15.120,0</p>
        <p>-6,1% 3.100,0 Hold 0,64 Aaaaaa Aaa</p><p>2.150,0</p>
        <p>+3,0% 4.020,0 Buy 0,72 Aaaaaaaaa</p><p>3.000,0</p>
        <p>+1,2% 12.350,0 Strong Buy 0,48</p>";
    let extract = |rows: &str| parse(&format!("<article>{rows}</article>"), "en").text;
    assert!(extract(quotes).is_empty());
    for label in ["Aaa", "AAA", "한국", "BETA"] {
        let labeled = quotes.replacen("Aaaaaaa", label, 1);
        assert!(extract(&labeled).contains(label));
    }
    let fact = "The bank left deposit rates unchanged at 3.5 percent.";
    for mixed in [
        format!("<p>{fact}</p>{quotes}"),
        format!("{quotes}<p>{fact}</p>"),
        quotes.replacen("</p>", &format!("</p><p>{fact}</p>"), 1),
    ] {
        assert!(extract(&mixed).contains(fact));
    }
}

#[test]
fn dashboard_keeps_trading_summary_before_dense_table() {
    let ownership = format!("<section><h2>Ownership</h2><div><table><tr><th>Stake</th></tr>{}</table></div>{}</section>", "<tr><td>Each investor in the company owns 12.5 percent of the shares.</td></tr>".repeat(8), "<p>The investors in the company are represented on the board of directors.</p>".repeat(10));
    let lead = "West Bay Holdings is listed on the national exchange, under the ticker WBH (ISIN 12345678).";
    let html=format!("<main><div><h1>West Bay Holdings shares</h1><p>{lead}</p></div><section><h2>Last trade</h2><p>13,100 USD</p><p><span aria-hidden='true'>▲</span>+<!-- -->50 (+0.38%)<span>since yesterday</span></p><p hidden>Stale value</p></section><div><figure><figcaption>Trading range</figcaption><div aria-describedby='keys'><p id='keys'>Use the arrow keys to move around in this chart.</p><p>Low 7,428 USD · High 18,499 USD</p></div></figure></div><div><section><h2>Key figures</h2><dl><div><dt>Shares outstanding<span>for this class</span></dt><dd>6,718,200</dd></div></dl></section>{ownership}</div></main>");
    let text = parse(&html, "en").text;
    assert!(text.contains("investor"));
    for fact in [
        lead,
        "+50 (+0.38%) since yesterday",
        "Shares outstanding for this class",
        "13,100 USD",
        "Low 7,428 USD · High 18,499 USD",
        "6,718,200",
    ] {
        assert!(text.contains(fact), "{fact} missing from {text}");
    }
    assert!(!text.contains("Stale value"));
    assert!(!text.contains("arrow keys"));
    assert!(!parse(
        &html.replace("West Bay Holdings shares", "Unrelated report"),
        "en"
    )
    .text
    .contains(lead));
}

#[test]
fn definitions_inside_the_winner_do_not_validate_other_charts() {
    let rows =
        "<p>The investors in the company are represented on the board of directors.</p>".repeat(10);
    let html=format!("<main><div><h1>West Bay Holdings shares</h1><p>West Bay Holdings was founded in 1995 and operates in the southern region.</p></div><section><div><p>Each bar represents an audited year.</p></div></section><div><section><dl><dt>Shares</dt><dd>600</dd></dl><table><tr><td>Investors</td></tr></table>{rows}</section></div></main>");
    let text = parse(&html, "en").text;
    assert!(text.contains("investors"));
    assert!(!text.contains("Each bar"));
}
