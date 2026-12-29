use emalpha_newspaper::parse;
const A: &str =
    "The authors proposed a model to measure how efficiently museum resources are used.";
const B: &str =
    "References to the work of many authors on the subject are available in the publication.";
#[test]
fn paper_summary_before_keyword_and_related_panels() {
    let body=format!("<article><div><section class='item authors'>Editorial team</section><section class='item abstract'><h2>Abstract</h2><div class='abstract-body'>{A}</div></section><section class='item keywords'>Museum</section><style></style><section><h2>Related papers</h2><ul><li><a href='/more'>More articles</a></li></ul></section><script></script><section class='item references'><h2>References</h2>{}</section></div></article>",format!("<p>{B}</p>").repeat(6));
    let text = parse(&body, "en").text;
    assert!(text.contains(A) && !text.contains(B), "{text}");
    assert!(
        !parse(&body.replace("class='abstract-body'", "hidden"), "en")
            .text
            .contains(A)
    );
}
#[test]
fn expanded_methodology_belongs_to_the_heading() {
    let note =
        "The import price index excludes taxes and duties in the calculation of changes in price.";
    let body=format!("<article><div class='bodytext'><p>{A}</p><p>{B}</p><div class='factbox state-expanded-desktop'><div class='content'><h2>Methodology</h2><div class='fact collapsableContent'><p>{note}</p></div><button>Click</button></div></div><p>The next set of results will be available at the end of the year.</p></div></article>");
    let text = parse(&body, "en").text;
    assert!(text.contains(&format!("Methodology\n\n{note}")), "{text}");
    assert_eq!(text.matches(note).count(), 1);
    let labeled = body.replace(
        "class='fact collapsableContent'",
        "class='fact collapsableContent advertisement'",
    );
    assert_eq!(parse(&labeled, "en").text, text);
    for bad in [
        body.replace("class='fact collapsableContent'", "hidden"),
        body.replace(
            "class='fact collapsableContent'",
            "class='fact collapsableContent advertisement' data-ad-slot='1'",
        ),
    ] {
        assert!(!parse(&bad, "en").text.contains(note));
    }
}
