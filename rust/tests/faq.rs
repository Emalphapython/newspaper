use emalpha_newspaper::parse;
#[test]
fn listing_prices_and_questions_are_complementary() {
    let prices="<div><h2>Price ranges by model</h2><table><thead><tr><th>Model name</th><th>Price range</th></tr></thead><tbody><tr><td>The automatic version of the second series</td><td>₹2.75 lakh</td></tr></tbody></table></div>";
    let questions=format!("<div><h2>Common questions about this series</h2>{}</div>", "<div><h3>Is the automatic model available with a diesel engine?</h3><div>The diesel variant is available with automatic transmission in our city.</div></div>".repeat(4));
    let html=format!("<main><div><div><div>{prices}</div></div></div><article><p>Individual listing details do not belong here.</p></article><div><div><div>{questions}</div></div></div></main>");
    let text = parse(&html, "en").text;
    assert!(text.contains("diesel"));
    assert!(text.contains("₹2.75"), "{text}");
    assert!(!text.contains("Individual"));
    let ambiguous = html.replace(
        "<main>",
        &format!("<main>{}", prices.replace("2.75", "1.11")),
    );
    let text = parse(&ambiguous, "en").text;
    assert!(!text.contains("₹1.11") && !text.contains("₹2.75"));
}
#[test]
fn quote_lists_keep_explicit_answers() {
    let quotes = format!(
        "<div><ul>{}</ul></div>",
        "<li>Latest market price 45.23</li>".repeat(30)
    );
    let html = format!(
        r#"<section>{quotes}<div itemtype="https://schema.org/FAQPage"><div itemprop="acceptedAnswer"><p>The price to earnings ratio of this company is 57.00 on the exchange.</p></div></div></section>"#
    );
    let text = parse(&html, "en").text;
    assert!(text.contains("45.23"));
    assert!(text.contains("57.00"));
}
