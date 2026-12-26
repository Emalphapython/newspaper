use emalpha_newspaper::parse;
#[test]
fn opening_prose_nested_across_ad() {
    let first="The government announced new emergency measures in February to address the outbreak. The ministry has since sent more doctors to rural hospitals.";
    let last="The health budget is expected to double next year to cover an increase in the number of children needing vaccinations. This was confirmed by the ministry yesterday.";
    let html=format!("<article><h1>Public health review</h1><div class='article-body'><div class='prose'><div><article><div class='news-details'><div>{}</div></div></article></div></div><div class='not-prose'><p>Unwanted promotion</p></div><div class='prose'>{}</div></div></article>",format!("<p>{first}</p>").repeat(4),format!("<p>{last}</p>").repeat(7));
    let text = parse(&html, "en").text;
    assert!(
        text.starts_with(first) && text.ends_with(last) && !text.contains("promotion"),
        "{text}"
    );

    // The outer story has a corroborated headline and its own paragraphs.
    // Its first section is still part of the report after scoring the title.
    let fact = "The ministry also reported a shortage of doctors in three districts.";
    let titled = format!("<title>Public health review | News</title>{html}").replacen(
        &format!("<p>{last}</p>"),
        &format!("<p>{fact}</p>"),
        1,
    );
    let result = parse(&titled, "en").text;
    assert!(result.starts_with(first) && result.contains(fact) && result.ends_with(last));
    assert!(!result.contains("promotion"));

    for boundary in ["<h1>Different report</h1>", "<form>Subscribe</form>"] {
        let other = html.replace(
            "<article><div class='news-details'>",
            &format!("<article>{boundary}<div class='news-details'>"),
        );
        let output = parse(&other, "en").text;
        assert!(output.contains(last) && !output.contains(first));
    }
}
