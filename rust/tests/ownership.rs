use emalpha_newspaper::parse;

const TITLE: &str = "Factory managers announce the annual innovation awards";
const LEAD: &str = "The company held a contest to recognize employees who had improved production.";

fn heading() -> String {
    format!("<meta property='og:title' content='{TITLE}'><meta property='og:description' content='{LEAD}'><h1>{TITLE}</h1>")
}

#[test]
fn photo_story_ends_before_promotion() {
    let mut page=format!("<div class='photostory-view'>{}<div data-role='sapo'>{LEAD}</div><div class='entry-body' data-role='content'>", heading());
    let mut expected = LEAD.to_owned();
    for i in 0..3 {
        let line = format!("{LEAD} Photo {i}.");
        page.push_str(&format!("<div data-type='simpleimage'><figure><img src='image'><figcaption><p>{line}</p></figcaption></figure></div>"));
        expected.push_str(&format!("\n\n{line}"));
    }
    page.push_str("<div><p>Join us at the investment forum to learn more about our partners in development.</p></div></div></div>");
    assert_eq!(parse(&page, "en").text, expected);
    let follow_up = (0..5).map(|i|format!("Members of the council will return to the city next week to discuss their plans for the coming year. Details on item {i}.")).collect::<Vec<_>>();
    let report = page.replace(
        "Join us at the investment forum to learn more about our partners in development.",
        &follow_up.join("</p><p>"),
    );
    assert!(parse(&report, "en").text.contains(&follow_up.join("\n\n")));
    let hidden = page.replace("<figure>", "<figure hidden>");
    assert!(!parse(&hidden, "en").text.contains("Photo 0."));
}

#[test]
fn public_summary_instead_of_signup() {
    let signup=(0..8).map(|i|format!("<p>Join us to enjoy the many benefits of your free subscription to the service, including bonus {i} and free gifts.</p>")).collect::<String>();
    let page=format!("<article>{}<div class='article-body'><p class='article-summary'>{LEAD}</p><div class='login-signage'><div>{signup}</div></div></div></article>",heading());
    assert_eq!(parse(&page, "en").text, LEAD);
    for flag in ["hidden", "aria-hidden='true'", "data-access='paid'"] {
        let hidden = page.replace("<p class=", &format!("<p {flag} class="));
        assert!(!parse(&hidden, "en").text.contains(LEAD));
    }
}

#[test]
fn article_body_instead_of_weather() {
    let weather=(0..20).map(|i|format!("<p>City {i} 30℃ dusty and sunny over the region during the early hours of the morning and across the southern part of the country.</p>")).collect::<String>();
    let lines = (0..3)
        .map(|i| format!("{LEAD} Item {i} was presented."))
        .collect::<Vec<_>>();
    let page=format!("{}<div class='weather-widget'>{weather}</div><article itemprop='articleBody'><p>{}</p></article>",heading(),lines.join("</p><p>"));
    assert_eq!(parse(&page, "en").text, lines.join("\n\n"));
    let mixed = page.replace(
        &lines[0],
        &format!(
            "{}</p><p>Officials <strong>denied</strong> plans to increase taxes next year.",
            lines[0]
        ),
    );
    let mut expected = lines;
    expected.insert(
        1,
        "Officials denied plans to increase taxes next year.".into(),
    );
    assert_eq!(parse(&mixed, "en").text, expected.join("\n\n"));
}

#[test]
fn registration_modal_is_not_the_story() {
    let rows = council_rows();
    let page=format!("{}<article><div class='post-headline'><h3>{TITLE}</h3></div><div class='post-excerpt'>{LEAD}</div><div class='post-content'></div></article><div class='register-login'>{rows}</div>",heading());
    assert_eq!(parse(&page, "en").text, LEAD);
    for flag in ["hidden", "data-access='paid'", "data-sponsored='true'"] {
        let changed = page.replace(
            "class='post-excerpt'",
            &format!("{flag} class='post-excerpt'"),
        );
        assert_ne!(parse(&changed, "en").text, LEAD);
    }
}

fn council_rows() -> String {
    (0..5).map(|i|format!("<p class='copy'>Members of the council will return to the city next week to discuss their plans for the coming year. Details on item {i}.</p>")).collect()
}

#[test]
fn matching_lead_before_adjacent_report() {
    let rows = council_rows();
    let metadata = heading().split("<h1>").next().unwrap().to_owned();
    let page = format!(
        r#"{metadata}<article><header style="display:contents"><h1>{TITLE}</h1></header><div><div class="section"><p class='copy'>{LEAD}</p></div></div><div class="section">{rows}</div></article>"#
    );
    let text = parse(&page, "en").text;
    assert!(text.starts_with(&format!("{LEAD}\n\nMembers of the council")));
    assert_eq!(text.matches("Details on item").count(), 5);
    for flag in ["hidden", "data-sponsored='true'", "class='teaser'"] {
        let changed = page.replace("</header><div>", &format!("</header><div {flag}>"));
        assert!(!parse(&changed, "en").text.contains(LEAD));
    }
}

#[test]
fn public_answers_displace_navigation_only_with_bound_controls() {
    let menu=(0..4).map(|j|format!("<section class='c-expandable'><h3>Results for the municipal election across district {j}</h3><ul><li><a href='/'>Return home</a></li></ul></section>")).collect::<String>();
    let panels=(0..3).map(|j|format!("<div class='c-collapse'><button id='q{j}' aria-controls='a{j}' aria-expanded='false'>How does the process work in round {j}?</button><div class='c-collapse__content' id='a{j}' aria-hidden='true' aria-labelledby='q{j}'><div class='c-content'><p>{LEAD} Round {j}.</p></div></div></div>")).collect::<String>();
    let page = format!(
        "{}<article><div class='o-lt-show__main'>{panels}</div><div>{menu}</div></article>",
        heading()
    );
    let text = parse(&page, "en").text;
    assert!(text.contains("Round 2."));
    assert!(!text.contains("district"));
    for (node, bad) in [
        ("class='c-content'", "class='c-content' hidden"),
        ("class='c-content'", "class='c-content' inert"),
        (
            "class='c-content'",
            "class='c-content' data-access='premium'",
        ),
        ("class='c-content'", "class='c-content' data-paid='true'"),
        ("c-collapse__content", "ad c-collapse__content"),
        ("c-collapse__content", "related c-collapse__content"),
    ] {
        assert!(
            !parse(&page.replace(node, bad), "en")
                .text
                .contains("Round 2."),
            "{bad}"
        );
    }
    for bad in [
        "disabled",
        "hidden",
        "aria-disabled='true'",
        "aria-disabled='TRUE'",
        "class='d-none'",
        "data-paid='true'",
    ] {
        assert!(
            !parse(&page.replace("<button", &format!("<button {bad}")), "en")
                .text
                .contains("Round 2.")
        );
    }
    assert!(
        !parse(&page.replace("aria-controls='a", "aria-controls='x"), "en")
            .text
            .contains("Round 2.")
    );
}

#[test]
fn restore_rankings_before_background() {
    let rows = (0..3)
        .map(|j| format!("<tr><td><p>Team {j}</p></td><td><p>Prize {j}</p></td></tr>"))
        .collect::<String>();
    let background = council_rows();
    let head = heading().replace("<h1>", "<article><header><h1>");
    let page=format!("{head}<div class='custom-excerpt'>{LEAD}</div></header><div class='article-rich-content'><section><div><p>The company won three prizes in the annual awards for operational performance.</p></div><div><h3>Highlights</h3><div><table class='article-data-table'><tbody>{rows}</tbody></table></div></div><div><h3>Background</h3>{background}</div></section></div></article>");
    let text = parse(&page, "en").text;
    assert!(text.contains("Team 1: Prize 1"));
    assert!(text.contains("Details on item 4."));
    assert_eq!(text.matches("won three prizes").count(), 1);
    assert!(!parse(&page.replace("<table", "<table hidden"), "en")
        .text
        .contains("Team 1: Prize 1"));
}
