use emalpha_newspaper::{parse, parse_with_url};

const HEAD: &str = "How the new railway changed a family business";
const FIRST: &str = "Our family had planned to close the bakery after the last mine shut down, writes a local reporter.";
const LAST: &str = "The opening of the railway has brought hundreds of passengers back to the village every week. The bakery hired four extra workers after winning a contract to supply the trains.";
const BIO: &str = "This reporter writes about business, transport, dining and other developments in the region for the local newspaper. She has previously worked on the economy desk and won several prizes for investigative journalism.";

fn page() -> String {
    let bio = [BIO; 3].join(" ");
    format!(
        r#"<title>{HEAD}</title><meta property="og:title" content="{HEAD}">
        <main><div class="page-main-content"><h1>{HEAD}</h1>
        <div data-element="page-description-body">{FIRST}<br><br>{LAST}</div>
        <hr><div class="bylines"><div class="author-bio">
        <p class="author-bio-text">{bio}</p></div></div></div></main>"#
    )
}

#[test]
fn visible_report_beats_a_longer_writer_profile() {
    for html in [
        page(),
        page().replace(
            "data-element=\"page-description-body\"",
            "itemprop=\"description\"",
        ),
    ] {
        let a = parse(&html, "en");
        assert_eq!(a.title, HEAD);
        assert_eq!(a.text, format!("{FIRST}\n\n{LAST}"));
    }
}

#[test]
fn remove_a_trailing_profile_only_when_it_accounts_for_the_entire_remainder() {
    let joined = page().replace("<div class=\"bylines\">", "<div>");
    assert_eq!(parse(&joined, "en").text, format!("{FIRST}\n\n{LAST}"));
    let follow_up = "The owners confirmed that the fourth worker starts in August, after the expected delivery of the new ovens.";
    let extended = joined.replace("<hr>", &format!("<p>{follow_up}</p><hr>"));
    assert!(parse(&extended, "en").text.contains(follow_up));
}

#[test]
fn no_substitution_if_identity_or_access_is_uncertain() {
    for change in [
        page().replace("data-element=", "hidden data-element="),
        page().replace("data-element=", "data-access=private data-element="),
        page().replace("data-element=", "class=related data-element="),
        page().replace("<h1>", "<h1>Another story about "),
        page().replace(
            "<hr>",
            &format!("<div data-element=page-description-body>{LAST}</div>"),
        ),
        page().replace("<br><br>", "<a href='/next'>Next report</a>"),
    ] {
        assert!(!parse(&change, "en").text.contains(LAST), "{change}");
    }
}

#[test]
fn a_video_needs_its_own_active_metadata_and_publication_time() {
    let url = "https://local.example/business/bakery";
    let video = format!(
        r#"<meta property="og:video:type" content="video/*">
        <script type="application/ld+json">{{"@type":"WebPage","url":"{url}","headline":"{HEAD}",
        "datePublished":"2025-04-04T11:17:00Z","dateModified":"2026-04-09T20:37:00Z",
        "mainEntityOfPage":{{"@type":"VideoObject","name":"{HEAD}"}}}}</script>{}"#,
        page()
    );
    let a = parse_with_url(&video, url, "en");
    assert_eq!(a.text, format!("{FIRST}\n\n{LAST}"));
    assert_eq!(a.publish_date.as_deref(), Some("2025-04-04T11:17:00+00:00"));
    for changed in [
        video.replace(
            "VideoObject",
            "VideoObject\",\"isDeleted\":true,\"value\":\"ignored",
        ),
        video.replace("application/ld+json", "text/plain"),
        video.replace(url, "https://local.example/business/other"),
        video.replace("2025-04-04", "2025-02-29"),
        video.replace(
            &format!("\"name\":\"{HEAD}\""),
            "\"name\":\"Another report\"",
        ),
    ] {
        assert!(!parse_with_url(&changed, url, "en").text.contains(LAST));
    }
}
