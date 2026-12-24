use emalpha_newspaper::parse;

#[test]
fn review_keeps_standard_price_and_discount_conditions() {
    let prose = "<p>The company announced a series of changes to the terms of its mobile plans for the new year.</p>".repeat(4);
    let summary =
        "The package is available to existing customers at the reduced rate of €19.99 a month.";
    let html = format!(
        "{prose}<div data-star='0' data-vote='0'>
        <h2><a href='/buy'>Basic plan (€29.99/month)</a></h2>
        <div><div class='ratings-summary'><div><p>{summary}</p>
        <div><a href='/buy'>Buy now</a></div></div></div>
        <div><div><span>Benefits</span><ul><li>40 GB abroad</li></ul></div>
        <div><span>Restrictions</span><ul><li>Requires a second line</li>
        <li><a href='/more'>More offers</a></li></ul></div></div></div></div>{prose}"
    );
    let text = parse(&format!("<div>{html}</div>"), "en").text;
    assert!(
        text.contains(&format!(
            "Basic plan (€29.99/month)\n\n{summary}\n\nBenefits\n\n40 GB abroad\n\nRestrictions\n\nRequires a second line"
        )),
        "{text}"
    );
    assert!(!text.contains("Buy now") && !text.contains("More offers"));
}

#[test]
fn review_keeps_verdict_and_category_scores_in_order() {
    let prose = "<p>The company announced a series of changes to the terms of its mobile plans for the new year.</p>".repeat(4);
    let html = format!(
        "<div>{prose}<div data-star='0' data-vote='0'><div><div>
        <div><div data-percentage='78'><div>78%</div></div><span>Excellent!</span></div>
        <div><div><span>Value</span> <span><strong>70%</strong></span></div>
        <div><span style='width:70%'></span></div>
        <div><span>Coverage</span> <span>80%</span></div>
        <div><span>Roaming</span> <span>80%</span></div>
        <div><span>Terms</span> <span>80%</span></div>
        <div><span>Invalid</span> <span>180%</span></div></div>
        </div></div></div>{prose}</div>"
    );
    let text = parse(&html, "en").text;
    assert!(
        text.contains("78%\n\nExcellent!\n\nValue 70%\n\nCoverage 80%\n\nRoaming 80%\n\nTerms 80%"),
        "{text}"
    );
    assert_eq!(text.matches('%').count(), 5);
}
