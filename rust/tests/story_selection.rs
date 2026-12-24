use emalpha_newspaper::parse;

const TITLE: &str = "Rail journeys from the capital grow this year";
const START: &str =
    "The transport ministry confirmed ridership has grown by a quarter since last year.";
const END: &str =
    "More regional express trains are due in the spring to meet the higher passenger demand.";
const OTHER: &str =
    "The resort is opening a new restaurant to serve local seafood and fresh produce every day.";

fn page(tag: &str, class: &str) -> String {
    let block = |heading: &str, body: &str| {
        format!("<section><div class='{class}'><{tag}>{heading}</{tag}>{body}</div></section>")
    };
    let story = block(TITLE, &format!("<p>{START}</p><p>{END}</p>"));
    let other = block(
        "A new restaurant opens at a coastal hotel",
        &format!("<p>{OTHER}</p>").repeat(8),
    );
    format!("<title>{TITLE} | Travel | Gazette</title><meta property='og:title' content='{TITLE} | Gazette'><main>{other}{story}</main>")
}

#[test]
fn branded_metadata_identifies_repeated_story() {
    for (tag, class) in [("h1", "story-content"), ("h2", "gallery-description")] {
        let html = page(tag, class);
        let story = parse(&html, "en");
        assert!(
            story.text.contains(START) && story.text.contains(END) && !story.text.contains(OTHER),
            "{tag}: {}",
            story.text
        );
        assert!(parse(&html.replace("content='Rail", "content='Bus"), "en")
            .text
            .contains(OTHER));
    }
}

#[test]
fn regular_subheadings_are_not_independent_gallery_slides() {
    assert!(parse(&page("h2", "chapter"), "en").text.contains(OTHER));
}
