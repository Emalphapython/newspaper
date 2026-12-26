use emalpha_newspaper::parse;

const NEWS: &str = "The central bank reported a rise in the cost of loans for consumers this year.";

#[test]
fn appended_stories_cannot_displace_main_analysis() {
    let extra = "<p>The global ranking was led by a country in a different region.</p>".repeat(10);
    let html = format!("<article><div id='mvp-content-main'><p>{NEWS}</p></div><div class='mvp-post-add-story'><div>{extra}</div></div></article>");
    assert_eq!(parse(&html, "en").text, NEWS);
}

#[test]
fn company_profile_before_market_disclaimer() {
    let profile = "North Bay Ltd was founded in 1998 and has its headquarters in the city of York.";
    let audit = "The auditor for North Bay Ltd is the independent firm of West and Associates.";
    let notice = NEWS.repeat(8);
    let facts = "<div class='Accordion_accordion_content__a'>The peers of North Bay Ltd are <a href='/one'>One Ltd</a>, Two Ltd.</div>
        <div class='Accordion_accordion_content__b'>The promoters of North Bay Ltd are Alice and Bob.</div>
        <div class='Accordion_accordion_content__c'>The peers of North Bay Capital are Other Firms.</div>
        <div hidden><div class='Accordion_accordion_content__d'>The peers of North Bay Ltd are Hidden Ltd.</div></div>
        <div class='Accordion_accordion_content__e'>The current price of North Bay Ltd is $3.</div>";
    let html = format!("<div><h1>North Bay Ltd Share Price</h1>{facts}<div class='sidebar'><div class='CompanyAbout_company_about_container__test'><p>{profile}</p><p>{audit}</p><p hidden>Private details.</p></div></div></div><div class='dsc_txt_wrp'><p>{notice}</p></div>");
    assert_eq!(parse(&html, "en").text, format!("{profile}\n\n{audit}\n\nThe peers of North Bay Ltd are One Ltd, Two Ltd.\n\nThe promoters of North Bay Ltd are Alice and Bob."));
    assert_eq!(
        parse(&html.replace("North Bay Ltd Share", "Other Share"), "en").text,
        notice
    );
    assert_eq!(
        parse(
            &html.replace("class='sidebar'", "hidden class='sidebar'"),
            "en"
        )
        .text,
        notice
    );
}

#[test]
fn economic_release_keeps_reported_and_projected_values() {
    let html = format!("<article><div id='post-content'><div><p>{NEWS}</p><p>{NEWS}</p><div class='post-module'><div data-module='event'><h2>Economic indicator</h2><div><div><h3>Annual change</h3></div><div><p><strong>Expected:</strong> <span>3.6%</span></p><p><strong>Prior:</strong> <span>3.7%</span></p><p hidden>Stale</p></div></div></div></div></div></div></article>");
    let text = parse(&html, "en").text;
    for fact in [NEWS, "Annual change", "Expected: 3.6%", "Prior: 3.7%"] {
        assert!(text.contains(fact), "{fact} missing in {text}");
    }
    assert!(!text.contains("Stale"));
}

#[test]
fn legal_summary_keeps_statutory_references() {
    let lead =
        "The insurance fund is an independent reserve set up for the protection of depositors.";
    let html = format!("<article><div><h1>Insurance fund</h1><div><p>{lead}</p></div><div><div class='law-statute-pills'><span>• Banking Act 1990</span><span hidden>Repealed</span><a href='/other'>More</a></div></div></div><div><p>{NEWS}</p><p>{NEWS}</p><p>{NEWS}</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.starts_with(&format!("{lead}\n\n• Banking Act 1990\n\n{NEWS}")),
        "{text}"
    );
    assert!(!text.contains("Repealed") && !text.contains("More"));
}
