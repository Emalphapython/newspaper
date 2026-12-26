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
