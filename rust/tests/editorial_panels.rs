use emalpha_newspaper::parse;
const PROSE: &str = "<p>The central bank governor announced that the board would meet again later in the year.</p><p>The decision took officials by surprise after two years of unchanged interest rates.</p>";
const FACTS: [&str; 3] = [
    "On November 26 the committee met to discuss its proposed changes for the coming year.",
    "Several members of the board renewed their calls for more funding for the project.",
    "The first round of changes would have to be implemented before the spring elections.",
];
#[test]
fn editorial_bullets_in_the_same_column() {
    let items = FACTS.map(|x| format!("<li>{x}</li>")).join("");
    let page=format!("<article><div><div class='c-bullets o-content-from-editor'><div><ul>{items}</ul></div></div><div class='o-content-from-editor'>{PROSE}</div></div></article>");
    check(&page, "c-bullets");
}
#[test]
fn titled_points_beside_numbered_story() {
    let items = FACTS.map(|x| format!("<p>{x}</p>")).join("");
    let page=format!("<div><div class='card-title'><h1>Economic data</h1><div><div class='keypoint-lists' id='keypoint-content'>{items}</div></div></div><div class='detail'><div id='paragraph-1'>{PROSE}{PROSE}{PROSE}</div></div></div>");
    check(&page, "keypoint-lists");
}
fn check(page: &str, marker: &str) {
    let text = parse(page, "en").text;
    assert!(text.contains("two years"), "{text}");
    for fact in FACTS {
        assert_eq!(text.matches(fact).count(), 1, "{text}");
    }
    let blocked = page.replace(
        &format!("class='{marker}"),
        &format!("hidden class='{marker}"),
    );
    assert!(!parse(&blocked, "en").text.contains("November 26"));
}
#[test]
fn expandable_indicators_keep_short_values() {
    let page=format!("<article>{PROSE}<section aria-label='Indicators'><div><details><summary><span>Unemployment</span><strong>10.0%</strong></summary><p>The rate rose two points over the last year in the northern region.</p></details><details><summary><span>Output</span><strong>1.3%</strong></summary><p>The growth rate is the highest recorded in more than four years.</p></details></div></section>{PROSE}</article>");
    let text = parse(&page, "en").text;
    assert!(
        text.contains("Unemployment 10.0%") && text.contains("Output 1.3%"),
        "{text}"
    );
    let mixed = page.replace(
        "<span>Unemployment</span><strong>10.0%</strong>",
        "<span>Growth</span>−<strong>10.0</strong>%",
    );
    assert!(parse(&mixed, "en").text.contains("−10.0%"));
    assert!(!parse(&page.replace("<strong>", "<strong hidden>"), "en")
        .text
        .contains("10.0%"));
}
