use emalpha_newspaper::parse;
#[test]
fn split_body_uses_corroborated_visible_prefix() {
    let a =
        "The agency has issued a statement that reveals the full cost of the new public building.";
    let b="Construction of the building will take about five years according to the official forecast.";
    let c="The government will open another office across the country to help with demand for appointments.";
    let title = "Local agency announces construction plans";
    let tail = format!("<p class='story-text'>{c}</p>").repeat(5);
    let lead=format!("<div><p class='story-text'>{a}</p><p>Unrelated widget</p><p class='story-text'>{b}</p></div>");
    let html = format!(
        r#"<meta property="og:type" content="article"><meta property="og:title" content="{title}"><script type="application/ld+json">{{"@type":"NewsArticle","headline":"{title}","articleBody":"{a} {b} {c}"}}</script><main><h1>{title}</h1><div><div>{lead}</div></div><div><div><div>{tail}</div></div></div></main>"#
    );
    let body = parse(&html, "en").text;
    assert!(body.starts_with(&format!("{a}\n\n{b}\n\n{c}")), "{body}");
    assert!(!body.contains("widget"));
    for input in [
        html.replace(&lead, &format!("<div hidden>{lead}</div>")),
        html.replace("NewsArticle", "Product"),
        html.replace("\"headline\":\"", "\"headline\":\"Another "),
    ] {
        let text = parse(&input, "en").text;
        assert!(text.starts_with(c) && !text.contains(a), "{text}");
    }
}
