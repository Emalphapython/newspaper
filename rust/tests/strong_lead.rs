use emalpha_newspaper::parse;

#[test]
fn adjacent_emphasized_lead_matches_description() {
    let lead = "Foreign capital inflows reached 3.8 billion dollars, rising 69% year over year.";
    let body = "The city has opened a new office to help companies with the application process.";
    let page = |intro: &str, first: &str| {
        parse(&format!("<meta property='og:description' content='{lead}'><div><h2>Local investment</h2><span>Friday</span><div><button>Like</button></div>{intro}<div><p>{first}</p><p>{body}</p></div></div>"), "").text
    };
    let intro = format!("<strong>{lead}</strong>");
    assert_eq!(page(&intro, body), format!("{lead}\n\n{body}\n\n{body}"));
    assert_eq!(page(&intro, lead), format!("{lead}\n\n{body}"));
    for other in [
        format!("<strong hidden>{lead}</strong>"),
        format!("<strong>{lead} More.</strong>"),
    ] {
        assert_eq!(page(&other, body), format!("{body}\n\n{body}"));
    }
}
