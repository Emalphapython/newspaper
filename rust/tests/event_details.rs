use emalpha_newspaper::parse_with_url;
use serde_json::json;

const URL: &str = "https://example.org/festival/river";
const NAME: &str = "A spring concert by the river";
const LEAD: &str = "The city orchestra will play a selection of works by young composers in the main hall on the banks of the river.";
const END: &str = "The evening will end with the first performance of a new piece commissioned by the city for its centenary.";
const FACTS: &str = "On 24/03/2027\n\nRiver Hall | East Bank\n\nFree admission";
const EXTRA: &str = "The city has also agreed to provide an additional train service to the venue before the concert.";

fn page() -> String {
    let event = json!({
        "@type":"MusicEvent","name":NAME,"url":URL,"mainEntityOfPage":{"@id":URL},
        "startDate":"2027-03-24T19:30:00+01:00",
        "location":{"name":"River Hall","url":"https://example.org/hall"},
        "description":format!("{LEAD}\n{END}").replace("centenary", "centen&#97;ry")
    });
    let cards=(0..12).map(|i| format!(
        "<li><div><div><a href='/show/{i}'>Other concert {i}</a> <span>On 19/05/2027</span>
        <a href='/arena'>City arena</a> <span>The touring orchestra is set to open a new season in the capital and is expected to announce the rest of its programme this week […]</span></div>
        <div><a href='/show/{i}'><img></a></div></div></li>")).collect::<String>();
    format!(
        r#"<title>Festival – {NAME}</title><link rel='canonical' href='{URL}'>
        <meta property='og:title' content='Festival – {NAME}'>
        <meta property='og:type' content='article'><meta property='og:url' content='{URL}'>
        <script type='application/ld+json'>[{event}]</script>
        <div><h1>{NAME}</h1>
        <p class='fact'><i></i>On 24/03/2027</p>
        <p class='fact'><i></i><a href='/hall'>River Hall</a> | <a href='/east'>East Bank</a></p>
        <p class='fact'><i></i>Free admission</p>
        <div class='description'><p>{LEAD}</p><p>{END}</p></div>
        <div><p>You can now make this site one of your preferred sources in search results across the world.</p><button>Choose</button></div>
        <div><h2>More performances</h2><ul>{cards}</ul></div></div>"#
    )
}

#[test]
fn visible_event_details_stay_with_the_description_instead_of_other_listings() {
    let parsed = parse_with_url(&page(), URL, "en");
    assert_eq!(parsed.text, format!("{FACTS}\n\n{LEAD}\n\n{END}"));
    assert!(parsed.publish_date.is_none());
}

#[test]
fn an_unconfirmed_or_inaccessible_event_does_not_restore_linked_facts() {
    let html = page();
    for wrong in [
        html.replace("<a href='/hall'>", "<a hidden href='/hall'>"),
        html.replace("<a href='/hall'>", "<a data-access='private' href='/hall'>"),
        html.replace("<h1>", "<h1>Different "),
        html.replace(
            "<title>Festival – A spring concert by the river",
            "<title>Another festival",
        ),
        html.replace(
            "\"@id\":",
            "\"url\":\"https://example.org/elsewhere\",\"@id\":",
        ),
        html.replace("\"@id\":", "\"isAccessibleForFree\":false,\"@id\":"),
        html.replace("<h1>", "<h1>Other heading</h1><h1>"),
        html.replace("<script type=", "<script data-private='true' type="),
        html.replace("<p class='fact'>", "<p class='fact' itemprop='comment'>"),
        html.replace(
            "<p class='fact'>",
            "<p class='fact' data-story-url='/other'>",
        ),
        html.replace("<p class='fact'>", "<p class='fact' data-private='true'>"),
        html.replace("<p class='fact'>", "<p class='fact' data-is-paid='true'>"),
        html.replace(
            "</script>",
            "</script><script type='application/ld+json'>{\"@type\":\"Article\"}</script>",
        ),
        html.replace("<div><h1>", "<div data-story-id='other'><h1>"),
        html.replace(
            "<i></i>Free",
            "<i></i><span aria-hidden='true'>New</span>Free",
        ),
        html.replace("2027-03-24T", "2027-03-25T"),
        html.replace("https://example.org/hall", "https://example.org/park"),
        html.replace("centen&#97;ry", "anniversary"),
        html.replace("\"@type\":", "\"isAccessibleForFree\":false,\"@type\":"),
        html.replace(
            "href='https://example.org/festival/river'",
            "href='https://example.org/other'",
        ),
    ] {
        let text = parse_with_url(&wrong, URL, "en").text;
        assert!(!text.contains("River Hall | East Bank"), "{text}");
    }
}

#[test]
fn a_list_cannot_shorten_a_longer_report() {
    let html = page().replace("</ul></div>", &format!("</ul></div><p>{EXTRA}</p>"));
    let text = parse_with_url(&html, URL, "en").text;
    for line in [LEAD, END, EXTRA] {
        assert!(text.contains(line), "{text}");
    }
    assert!(!text.contains("Other concert"), "{text}");
}

#[test]
fn the_list_can_be_the_report() {
    let html = page();
    for list in [
        html.replace("<img>", ""),
        html.replace("/show/", "/show?part="),
        html.replace("/show/", "/show#section"),
        html.replace("[…]", "."),
        html.replace("<h1>", "<h3>").replace("</h1>", "</h3>"),
        html.replace("<div class='description'>", "<div hidden>"),
        html.replace("href='/show/8'><img>", "href='/other'><img>"),
    ] {
        let text = parse_with_url(&list, URL, "en").text;
        assert!(text.contains("Other concert 10"), "{text}");
    }
}

#[test]
fn price_revisions_and_cancelled_events_are_not_announced_as_current() {
    let html = page();
    for variant in [
        html.replace(
            "Free admission",
            "<span style='text-decoration:line-through'>50</span>15 EUR",
        ),
        html.replace(
            "Free admission",
            "<span class='old-price'>100</span><span class='new-price'>75 EUR</span>",
        ),
        html.replace(
            "\"@type\":",
            "\"eventStatus\":\"https://schema.org/EventCancelled\",\"@type\":",
        ),
        html.replace(
            "\"@type\":",
            "\"canonicalUrl\":\"https://example.org/elsewhere\",\"@type\":",
        ),
        html.replace(
            "<p class='fact'>",
            "<p class='fact' data-article-url='/other'>",
        ),
    ] {
        let text = parse_with_url(&variant, URL, "en").text;
        assert!(!text.contains("River Hall | East Bank"), "{text}");
        assert!(text.contains(LEAD) && text.contains(END));
    }
}

#[test]
fn a_roundup_can_itself_consist_of_linked_summaries() {
    let html = page()
        .replace("MusicEvent", "NewsArticle")
        .replace("Other concert", "Earnings update")
        .replace(
            "The touring orchestra is set to open a new season",
            "The bank increased its quarterly profit by 17.3%",
        )
        .replace("On 24/03/2027", "Market close");
    let text = parse_with_url(&html, URL, "en").text;
    assert!(
        text.contains("Earnings update 10") && text.contains("17.3%"),
        "{text}"
    );
}

#[test]
fn a_conference_program_is_part_of_the_event() {
    let html = page()
        .replace("<a href='/arena'>City arena</a>", "")
        .replace("Other concert", "Keynote speaker")
        .replace(
            "The touring orchestra is set to open a new season",
            "The speaker expects growth of 3.6%",
        );
    let text = parse_with_url(&html, URL, "en").text;
    assert!(
        text.contains("Keynote speaker 10") && text.contains("3.6%"),
        "{text}"
    );
}

#[test]
fn a_same_day_program_with_times_and_venue_links_is_still_reporting() {
    for start in ["14:00", "24/03/2027"] {
        let html = page()
            .replace("19/05/2027", start)
            .replace("Other concert", "Panelist")
            .replace(
                "The touring orchestra",
                "The speaker predicts exports of $15 billion and",
            );
        let text = parse_with_url(&html, URL, "en").text;
        assert!(
            text.contains("Panelist 10") && text.contains("$15 billion"),
            "{text}"
        );
    }
}

#[test]
fn a_festival_can_span_several_days() {
    let html = page()
        .replace(
            "\"startDate\":",
            "\"endDate\":\"2027-03-26T22:30:00+01:00\",\"startDate\":",
        )
        .replace("19/05/2027", "25/03/2027")
        .replace("Other concert", "Featured act")
        .replace("More performances", "Day two of the festival")
        .replace(
            "The touring orchestra",
            "The orchestra received a $70,000 city grant and",
        );
    let text = parse_with_url(&html, URL, "en").text;
    assert!(
        text.contains("Featured act 10") && text.contains("$70,000"),
        "{text}"
    );
}

#[test]
fn an_event_can_have_a_date_only_end() {
    let html = page().replace(
        "\"startDate\":",
        "\"endDate\":\"2027-03-24\",\"startDate\":",
    );
    assert_eq!(
        parse_with_url(&html, URL, "en").text,
        format!("{FACTS}\n\n{LEAD}\n\n{END}")
    );
}
