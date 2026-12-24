use emalpha_newspaper::parse;
#[test]
fn gallery_keeps_visible_deck_matching_description() {
    let lead = "The price of gold has climbed to a new high after the central bank announced its decision on interest rates.";
    let a = "The committee met to discuss the report on the state of the economy.";
    let b = "The board plans to release the full report on Tuesday.";
    for (description, heading, expected) in [
        (lead, lead, format!("{lead}\n\n")),
        (
            "The price of gold has climbed to a new high after the central bank...",
            &format!("<p>{lead}</p>"),
            format!("{lead}\n\n"),
        ),
        (
            "An unrelated story about the government's plans for agriculture.",
            lead,
            String::new(),
        ),
    ] {
        let html = format!("<meta property='og:description' content=\"{description}\"><header><h1>Gold prices</h1><h2>{heading}</h2></header><section><article class='gallery-item' data-index='1' data-page-url='/gold'><figcaption><p>{a}</p></figcaption></article><article class='gallery-item' data-index='2' data-page-url='/gold'><figcaption><p>{b}</p></figcaption></article></section>");
        assert_eq!(parse(&html, "en").text, format!("{expected}{a}\n\n{b}"));
    }
}
