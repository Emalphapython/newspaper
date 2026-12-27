use emalpha_newspaper::parse;

const START: &str = "The monitoring service counted more than two hundred small earthquakes around the mountain in the last day, mostly at shallow depths.";
const WARNING: &str = "Officials warned residents to stay away from the summit and told air crews that hot ash could reach the flight paths above the area.";
const INTRO: &str = "The following hazards remain possible under the current alert level:";
const HAZARDS: [&str; 5] = [
    "Sudden explosions",
    "Lava flows",
    "Ashfall",
    "Rockfalls",
    "Mudflows in heavy rain",
];

fn bulletin(list: &str) -> String {
    format!("<title>Scientists register more tremors on the mountain</title><div id=article-content><p>{START}</p><p>{WARNING}</p><p>{INTRO}</p>{list}</div>")
}

#[test]
fn plain_items_complete_the_last_paragraph_of_a_warning() {
    let list = format!("<ul><li>{}</li></ul>", HAZARDS.join("</li><li>"));
    let expected = [START, WARNING, INTRO]
        .into_iter()
        .chain(HAZARDS)
        .collect::<Vec<_>>()
        .join("\n\n");
    for html in [
        list.clone(),
        list.replace("Lava flows", "<strong>Lava flows</strong>")
            + "<div class=newsletter>Subscribe</div>",
    ] {
        assert_eq!(parse(&bulletin(&html), "en").text, expected);
    }
}

#[test]
fn adjacent_controls_or_unrelated_lists_do_not_complete_a_warning() {
    let list = format!("<ul><li>{}</li></ul>", HAZARDS.join("</li><li>"));
    for changed in [
        list.replace("<ul>", "<ul hidden>"),
        list.replace("<ul>", "<ul class=related>"),
        list.replace("Ashfall", "<a href='/unrelated'>Ashfall</a>"),
        list.replace("Lava flows", "<span aria-hidden=true>Lava flows</span>"),
        list.replace("<ul>", "<ul data-access=private>"),
        format!("<nav>{list}</nav>"),
        format!("<div>Elsewhere</div>{list}"),
    ] {
        let text = parse(&bulletin(&changed), "en").text;
        assert!(text.contains(START) && !text.contains("Mudflows"), "{text}");
    }
}

#[test]
fn long_prose_split_across_list_items() {
    let first = "The board voted to approve the plans for the new library on Monday, after a series of community hearings that continued throughout the summer.";
    let last = "The library will offer classes in the summer to children of all ages and plans to stay open throughout the school holidays later this year.";
    let html = format!("<meta property='og:type' content='article'><div class='article'><ul><li>{}</li><li>{}</li><li><p>The most popular stories in the world today.</p></li></ul></div>", format!("<p>{first}</p>").repeat(5), format!("<p>{last}</p>").repeat(3));
    assert_eq!(
        parse(&html, "en").text,
        [vec![first; 5], vec![last; 3]].concat().join("\n\n")
    );
}

#[test]
fn a_second_wrapped_list_completes_the_report() {
    let cue = INTRO.replace("hazards", "<a href='/safety'>hazards</a>");
    let list = format!("<div><ul><li>{}</li></ul></div>", HAZARDS.join("</li><li>"));
    let page = format!(
        "<div id='story-body'><div><p>{START}</p></div><div><p>{WARNING}</p></div>\
         <div><p>The first signs of activity included:</p></div>\
         <div><ul><li>Steam</li><li>Ash</li><li>Tremors</li></ul></div>\
         <div><p>{cue}</p></div>{list}<div><h2>Read more</h2></div></div>"
    );
    let prefix = format!("{START}\n\n{WARNING}\n\nThe first signs of activity included:\n\nSteam\n\nAsh\n\nTremors\n\n{INTRO}");
    assert_eq!(
        parse(&page, "en").text,
        format!("{prefix}\n\n{}", HAZARDS.join("\n\n"))
    );
    for invalid in [
        list.replace("<div>", "<div data-access='private'>"),
        list.replace("<div>", "<div hidden>"),
        list.replace("<div>", "<div class='related'>"),
        list.replace("<div>", "<div>Other stories"),
        list.replace("Ashfall", "<a href='/other'>Ashfall</a>"),
        format!("<h2>Other stories</h2>{list}"),
    ] {
        assert_eq!(parse(&page.replace(&list, &invalid), "en").text, prefix);
    }
}

#[test]
fn a_separate_list_article_must_not_replace_the_prose_it_follows() {
    let other = "<article><div><ul><li>Emergency brakes</li><li>Automatic alarms</li><li>First aid kits</li></ul></div></article>";
    let first = "The new train will begin service across the country next month.";
    let fact = "The operator has introduced several new features for passengers.";
    let body = format!(
        "<div><p>{first}</p></div><div><p>{fact}</p></div>\
        <div><p>The following features are included:</p></div>\
        <div><ul><li>Luggage racks</li><li>USB outlets</li><li>Folding tables</li></ul></div>\
        <div><p>The following safety features are included:</p></div>"
    );
    for label in ["story-body", "article-body"] {
        let report = format!("<div id='{label}'>{body}</div>");
        let text = parse(&format!("{report}{other}"), "en").text;
        assert!(
            text.contains(first) && text.contains(fact) && text.contains("Folding tables"),
            "{text}"
        );
        assert!(!text.contains("Emergency brakes"));
        assert!(parse(&format!("<div hidden>{report}</div>{other}"), "en")
            .text
            .contains("Emergency brakes"));
    }
    assert!(parse(other, "en").text.contains("Emergency brakes"));
}
