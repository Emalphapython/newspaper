use emalpha_newspaper::parse;

const INTRO: &str =
    "The agency has published a list of the services available to the public in the region.";

#[test]
fn closing_rate_belongs_to_its_heading() {
    let html = format!("<article><p>{INTRO}</p><h2>Official exchange rate</h2><ul><li>19.74</li></ul><ul><li>21.95</li></ul></article>");
    let text = parse(&html, "en").text;
    assert!(text.ends_with("Official exchange rate\n\n19.74"), "{text}");
}

#[test]
fn directory_website_before_phone() {
    let html = format!("<article><p>{INTRO}</p><p>Union</p><p>HP:<a href='https://example.org/'> https://example.org/</a></p><p>電話: 042-227-2490</p><p>HP:<a href='/other'> https://other.example/</a></p><p>{INTRO}</p></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains("HP: https://example.org/\n\n電話:"), "{text}");
    assert!(!text.contains("other.example"));
}

#[test]
fn results_in_event_tables_and_deep_numbered_sections() {
    let prose = format!("<p>{INTRO}</p>").repeat(8);
    let html = format!("<article><div><p>Championship results:</p>
        <table class='vevent'><tr><td>Red</td><td><div>2-1</div></td><td>Blue</td></tr></table>
        <div>{prose}<section data-mw-section-id='1'><div><section data-mw-section-id='2'><div>
        <section data-mw-section-id='3'><h3>Group A</h3>
        <table width='50%' cellpadding='3'><tr><th>Team</th><th>Points</th></tr><tr><td>Yellow</td><td>12</td></tr></table>
        <table><tr><td>Yellow</td><td>5-0</td><td>Green</td></tr></table>
        </section></div></section></div></section></div></div></article>
        <section data-mw-section-id='4'><h3>Elsewhere</h3></section>");
    let text = parse(&html, "en").text;
    for expected in [
        "Red", "2-1", "Blue", "Group A", "Yellow", "12", "5-0", "Green",
    ] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
    assert!(!text.contains("Elsewhere"));
}

#[test]
fn result_summary_above_the_scoring_container() {
    let summary = "Semifinals – 01/10: The home team won 5-0 against the visiting team at Riverside – 05/10: The other semifinal ended 3-0";
    let prose = format!("<p>{INTRO}</p>").repeat(8);
    let html = format!("<article><div class='article__body'><p><strong>{summary}</strong></p><p>Video:</p><div class='adbox'>Ad</div><p>Final results</p><table class='vevent'><tr><td>Red</td><td>2-1</td><td>Blue</td></tr></table><div>{prose}</div></div></article>");
    let text = parse(&html, "en").text;
    assert!(text.starts_with(summary), "{text}");
    assert!(!text.contains("Ad"));
    let linked = html.replace(summary, &format!("<a href='/next'>{summary}</a>"));
    assert!(!parse(&linked, "en").text.contains(summary));
}
