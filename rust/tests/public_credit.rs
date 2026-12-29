use emalpha_newspaper::parse_with_url;

const URL: &str = "https://paper.example/district/ABCDE12345/";
const HEAD: &str = "Council approves riverside park";
const BY: &str = "By Helen Hill in Riverside";
const CAPTION: &str = "A new walkway would link the station and the main gate. Video by Daily Wire";
const OPEN: &str = "The council will consider a proposal for a new riverside park on Friday after a hearing with local residents.";
const SECOND: &str = "Members had not voted on the proposal when the previous session ended, so the chair called a special meeting.";
const RESULT: &str = "After a two-hour debate, the council approved the proposal by six votes to three. Work begins in the spring.";

fn page() -> String {
    format!(
        r#"<title>{HEAD}</title><meta property="og:type" content="article">
        <link rel="canonical" href="{URL}"><meta property="og:url" content="{URL}">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"{HEAD}",
        "isAccessibleForFree":true,"mainEntityOfPage":{{"@id":"{URL}"}},
        "author":[{{"@type":"Person","name":"Helen Hill"}}]}}</script>
        <article><h1>{HEAD}</h1><figure><figcaption>{CAPTION}</figcaption></figure>
        <p><em>{BY}</em></p><div><p>{OPEN}</p></div><p>{SECOND}</p>
        <div id="inline-blog-container-48"></div></article>
        <script id="fusion-metadata" type="application/javascript">window.Fusion=window.Fusion||{{}};Fusion.globalContent={{
        "type":"story","_id":"ABCDE12345","isPublished":true,"contentCode":"free","headline":"{HEAD}",
        "canonicalUrl":"/district/ABCDE12345/","websiteUrl":"/district/ABCDE12345/",
        "credits":{{"by":[{{"name":"Helen Hill"}}]}},
        "elements":[{{"type":"text","content":"{OPEN}"}},{{"type":"text","content":"{SECOND}"}},
        {{"type":"custom_embed","embed":{{"id":"48"}}}},{{"type":"text","content":"{RESULT}"}}]}};
        Fusion.contentCache={{"live-blog-posts":{{"other":{{"data":[{{"articleBody":"Other district."}}]}}}}}};</script>"#
    )
}

fn text(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn an_attributed_public_preview_keeps_its_credit_and_gains_the_final_result() {
    let html = page();
    for credit in [BY, "By Helen Hill"] {
        for result in [RESULT, "Passed, 6–3."] {
            let case = html.replace(BY, credit).replace(RESULT, result);
            assert_eq!(
                text(&case),
                format!("{CAPTION}\n\n{credit}\n\n{OPEN}\n\n{SECOND}\n\n{result}")
            );
        }
    }
    let hidden = html.replace("<p><em>", "<p data-private='true'><em>");
    assert_eq!(text(&hidden), format!("{OPEN}\n\n{SECOND}\n\n{RESULT}"));
    let plain = html
        .replace(
            &format!("<figure><figcaption>{CAPTION}</figcaption></figure>"),
            "",
        )
        .replace("live-blog-posts", "media")
        .replace("custom_embed", "image");
    assert_eq!(
        text(&plain),
        format!("{BY}\n\n{OPEN}\n\n{SECOND}\n\n{RESULT}")
    );
}

#[test]
fn a_byline_never_overrides_identity_access_or_the_visible_wording() {
    let html = page();
    for (from, to) in [
        ("Person", "Organization"),
        ("\"author\"", "\"editor\""),
        (
            "Person\",\"name\":\"Helen Hill\"",
            "Person\",\"name\":\"Helen Hall\"",
        ),
        (
            "\"by\":[{\"name\":\"Helen Hill\"",
            "\"by\":[{\"name\":\"Helen Hall\"",
        ),
        ("By Helen Hill", "By Helen Hall"),
        ("in Riverside", "in Riverside confirmed the result."),
        ("\"free\"", "\"premium\""),
        ("isAccessibleForFree\":true", "isAccessibleForFree\":false"),
        ("<div><p>", "<div data-story-url='/other'><p>"),
        ("<p><em>", "<p data-article-url='/other'><em>"),
        ("<h1>", "<h1>Other report "),
        ("<p>Members had not", "<p>Members had"),
        ("<p>Members", "<p>Correction: Members"),
        (
            "<p>Members",
            "<p>Correction: An appeal was filed.</p><p>Members",
        ),
    ] {
        let changed = html.replace(from, to);
        assert_ne!(changed, html);
        let body = text(&changed);
        assert!(!body.contains(RESULT), "{from}: {body}");
        if to.contains("Correction") {
            assert!(body.contains("Correction"), "{body}");
        }
    }
    let one = html.replace(&format!("<p>{SECOND}</p>"), "");
    assert!(!text(&one).contains(RESULT));
    let short = html.replace(SECOND, "Voting began.");
    assert!(!text(&short).contains(RESULT));
}

#[test]
fn conflicting_credits_and_withheld_results_do_not_extend_a_preview() {
    let sample = page();
    for html in [
        sample.replace(r#""credits":{"#, r#""credits":{"isPrivate":true,"#),
        sample.replace(
            r#""credits":"#,
            r#""author":{"name":"Another Writer"},"credits":"#,
        ),
        sample.replace(
            "</article>",
            &format!("<blockquote data-deleted='true'>{RESULT}</blockquote></article>"),
        ),
        sample.replace(
            "</article>",
            &format!("<div hidden>{RESULT}</div></article>"),
        ),
        sample
            .replace("||{};Fusion", "||{};if(false){;Fusion")
            .replace(";</script>", ";}</script>"),
    ] {
        assert_ne!(html, sample);
        let body = text(&html);
        assert!(body.contains(SECOND) && !body.contains(RESULT), "{body}");
    }
}

#[test]
fn public_credits_cannot_restore_a_withdrawn_block_or_override_the_current_record() {
    let sample = page();
    for template in [
        sample.replace(
            "</article>",
            &format!("<span data-deleted='true'>{RESULT}</span></article>"),
        ),
        sample.replace(
            "</article>",
            &format!("<div data-paywall='true'>{RESULT}</div></article>"),
        ),
        sample.replace(
            r#""@type":"NewsArticle""#,
            r#""@type":"NewsArticle","articleBody":"The proposal was withdrawn before the vote.""#,
        ),
    ] {
        assert_ne!(template, sample);
        let body = text(&template);
        assert!(body.contains(OPEN) && !body.contains(RESULT), "{body}");
    }
}
