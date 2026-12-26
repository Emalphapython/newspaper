use emalpha_newspaper::parse;

const LEAD: &str =
    "The city purchased the land for the new terminal after several rounds of public consultation.";
const END: &str = "The council will review the findings of the report at its next meeting in June.";

#[test]
fn linked_neutral_citations_belong_to_the_case_analysis() {
    let citation = "Case: Revenue v Dock Company Ltd [2026] UKUT 417 (TCC)";
    let html=format!("<article><p>{LEAD}</p><h2>Appeal decision</h2><p><a href='/case'>{citation}</a></p><p><a href='/more'>Read our article on the tax changes in 2026</a></p><p>{END}</p></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains(citation), "{text}");
    assert!(!text.contains("Read our article"));
}

#[test]
fn abstract_precedes_the_longer_list_of_references() {
    let sources = (1..=10)
        .map(|i| format!("<p>Source {i}. {END}</p>"))
        .collect::<String>();
    let html=format!("<article><div><section class='item abstract'><h2>Abstract</h2><p>{LEAD}</p></section><section class='item references'><h2>References</h2><div>{sources}</div></section></div></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD), "{text}");
    assert!(!text.contains("Source 1."));
    assert!(parse(&html.replace(LEAD, ""), "en")
        .text
        .contains("Source 1."));
}

#[test]
fn article_abstract_takes_priority_over_author_and_license_panels() {
    let widget =
        "<p>Permission to share the paper is granted under the license of the journal.</p>"
            .repeat(8);
    let html = format!(
        "<article><div><section class='authors'>{widget}</section>
         <section class='abstract'><h2>Abstract</h2><p>{LEAD}</p></section>
         <section class='references'><p>{END}</p></section></div>
         <div class='license'>{widget}</div></article>"
    );
    assert_eq!(parse(&html, "en").text, format!("Abstract\n\n{LEAD}"));
}

#[test]
fn embedded_faq_keeps_its_question_and_answer() {
    let question = "When will the council meet?";
    let faq=format!("<div itemtype='https://schema.org/FAQPage'><h2>FAQs</h2><div itemprop='mainEntity' itemtype='https://schema.org/Question'><input type='checkbox' id='toggle'><label itemprop='name' for='toggle'>{question}</label><div itemprop='acceptedAnswer'><div itemprop='text'><p>{END}</p></div></div></div></div>");
    let html=format!("<article><div class='article-body'><p>{LEAD}</p><p>{LEAD} The cost was significant.</p>{faq}<p>Further details are available in the report of the finance committee.</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains(LEAD) && text.contains(END) && text.contains(question),
        "{text}"
    );
}

#[test]
fn paper_title_does_not_disqualify_the_abstract() {
    let sources = (0..10)
        .map(|i| format!("<p>Source {i}. {END}</p>"))
        .collect::<String>();
    let page = format!("<article><div><section class='item'><h3 class='page_title'>The city terminal</h3></section><section class='item abstract'><h2>Abstract</h2><p>{LEAD}</p></section><section class='item references'><h2>References</h2><div>{sources}</div></section></div></article>");
    assert_eq!(parse(&page, "en").text, format!("Abstract\n\n{LEAD}"));
}

#[test]
fn separated_bibliography_must_not_displace_the_report() {
    let prose="政府は今後十年間にわたってエネルギー政策を見直すと発表した。国内の企業にも新しい規制が適用される予定だ。";
    let story = (1..=4)
        .map(|i| format!("<p>{i}月に{prose}</p>"))
        .collect::<String>();
    let refs = (1..=12).map(|i|format!(r#"<li>Economic Research Institute, “Japan Proposes New Financing for Renewable Energy in Asia,” December {i}, 2025, <a href="https://example.org/reports/{i}">https://example.org/reports/{i}</a>.</li>"#)).collect::<String>();
    let page = format!(
        "<main><div><div>{story}</div></div><div><div><hr><ol>{refs}</ol></div></div></main>"
    );
    let text = parse(&page, "ja").text;
    assert!(
        text.contains("1月に") && text.contains("4月に") && !text.contains("Economic Research"),
        "{text}"
    );
    let standalone = parse(&page.replace(&story, ""), "ja").text;
    assert!(standalone.contains("Economic Research"));
}
