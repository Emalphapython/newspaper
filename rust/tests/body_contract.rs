//! Editorial content should survive markup changes without inviting navigation.
use emalpha_newspaper::parse;

const START: &str = "The main story opens with the latest news from the city.";
const END: &str = "These are the details of the plan unveiled by the council.";

#[test]
fn keep_section_titles_with_their_stories() {
    for tag in ["h2", "h3", "h4", "h5", "h6"] {
        let html =
            format!("<article><p>{START}</p><{tag}>New budget</{tag}><p>{END}</p></article>");
        assert_eq!(
            parse(&html, "en").text,
            format!("{START}\n\nNew budget\n\n{END}"),
            "{tag}"
        );
    }
}

#[test]
fn linked_roundup_heading_needs_surrounding_prose() {
    let label =
        "<p><strong><a href='/story'>Council votes to change the budget</a> (AP)</strong></p>";
    let html = format!("<article><p>{START}</p>{label}<p>{END}</p></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{START}\n\nCouncil votes to change the budget (AP)\n\n{END}")
    );
    assert_eq!(parse(label, "en").text, "");
    let html = format!("<article><p>{START}</p><nav>{label}</nav><p>{END}</p>{label}</article>");
    assert_eq!(parse(&html, "en").text, format!("{START}\n\n{END}"));
}

#[test]
fn keep_boundaries_between_independent_articles() {
    let html = format!("<main><article><p>Yesterday the mayor of a different city opened a new office.</p></article><article><p>{START}</p><p>{END}</p></article></main>");
    assert_eq!(parse(&html, "en").text, format!("{START}\n\n{END}"));
}

#[test]
fn quoted_css_and_comments_do_not_reverse_visibility() {
    let page = format!(
        r#"<article><p style='background:url("abc;display:none;def")'>{START}</p>
        <p style="display: /* hidden */ none">This duplicate must be suppressed.</p></article>"#
    );
    assert_eq!(parse(&page, "en").text, START);
}

#[test]
fn unrelated_links_cannot_borrow_an_empty_bold_anchor() {
    let page = format!("<article><p>{START}</p><p><strong><a href='#'></a></strong><a href='/other'>Read these stories from our region.</a></p><p>{END}</p></article>");
    assert_eq!(parse(&page, "en").text, format!("{START}\n\n{END}"));
}

#[test]
fn article_list_does_not_become_one_story() {
    let page = format!("<main><article><p>{START}</p></article><article><p>{END}</p></article><article><p>The local team has played the final game of the season.</p></article></main>");
    assert_eq!(parse(&page, "en").text.split("\n\n").count(), 1);
}

#[test]
fn retain_short_japanese_prose_in_story() {
    let page = "<article><p>政府は方針を発表した</p><p>来週にも議論が始まる</p></article>";
    assert_eq!(
        parse(page, "ja").text,
        "政府は方針を発表した\n\n来週にも議論が始まる"
    );
}

#[test]
fn failure_pages_should_signal_a_retry() {
    for page in ["<title>Forbidden</title><p>HTTP Error 403. The requested URL is forbidden.</p>",
        "<title>Page Not Found | Example</title><div id='error-wrapper'><p>Try going back to the previous page and searching again.</p></div>"] {
        assert_eq!(parse(page, "en").text, "");
    }
    assert_eq!(
        parse(
            &format!("<title>Forbidden</title><article><p>{START}</p></article>"),
            "en"
        )
        .text,
        START
    );
}

#[test]
fn keep_opening_section_label_and_partially_linked_headings() {
    let html = format!(
        "<main><article><p><em><strong>LOCAL BRIEFS</strong></em><br></p><p>{START}</p>         <h4>New library, <i><a href='/library'>The Riverside Branch of the Public Library</a></i></h4>         <p>{END}</p><nav><h4>More <a href='/topics'>news around the county today</a></h4></nav>         <h4><a href='/related'>Read the latest news about the library</a></h4></article></main>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("LOCAL BRIEFS\n\n\n\n{START}\n\nNew library, The Riverside Branch of the Public Library\n\n{END}")
    );
}

#[test]
fn retain_link_heavy_sentences_between_story_paragraphs() {
    let prose = "<p>The <a href='/agency'>Regional Center for Watershed and Marine Conservation</a> will oversee implementation by <a href='/groups'>the Lakes Authority and the Department of Regional Planning</a>.</p>";
    let navigation = "<p>See <a href='/articles'>the complete list of articles about this week's local planning commissions</a>.</p>";
    let html = format!("<article><p>{START}</p>{prose}{navigation}<p>{END}</p></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{START}\n\nThe Regional Center for Watershed and Marine Conservation will oversee implementation by the Lakes Authority and the Department of Regional Planning.\n\n{END}")
    );
    assert_eq!(parse(prose, "en").text, "");
}

#[test]
fn retain_attributed_source_and_author_notes_at_story_edges() {
    let html = format!(
        "<article><p>by <a href='/reporter'>Sam Chartwell</a></p>         <p>{START}</p><p>{END}</p><p>[via <a href='/source'>The Independent Press</a>]<br></p>         <p><a href='/channel'>Visit our news channel for more updates</a></p></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("by Sam Chartwell\n\n{START}\n\n{END}\n\n[via The Independent Press]\n\n")
    );
}

#[test]
fn retain_kicker_next_to_headline_when_body_is_nested() {
    let html = format!(
        "<main><article><h4>Read our other reports</h4><div><h3>Local government</h3></div>         <h1>City Council Announces Changes</h1><div itemprop='articleBody'><p>{START}</p><p>{END}</p></div>         </article></main>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("Local government\n\n{START}\n\n{END}")
    );
}

#[test]
fn retain_emphasized_section_label_in_a_legacy_body() {
    let html =
        format!("<div><p><strong>PICTURE BOOKS</strong></p><p>{START}</p><p>{END}</p></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("PICTURE BOOKS\n\n{START}\n\n{END}")
    );
}

#[test]
fn skip_heading_in_a_header_control() {
    let html = format!(
        "<article><section><header><h3>Replay:</h3><p>{START}</p></header><p>{END}</p></section></article>"
    );
    assert_eq!(parse(&html, "en").text, format!("{START}\n\n{END}"));
}

#[test]
fn retain_a_signed_compilation_credit_after_the_last_paragraph() {
    let credit = "<p>-- Compiled by Sam Lee</p>";
    let html = format!("<div><p>{START}</p><p>{END}</p>{credit}</div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{START}\n\n{END}\n\n-- Compiled by Sam Lee")
    );
    assert_eq!(parse(credit, "en").text, "");
}

#[test]
fn opening_label_can_have_parenthetical_context() {
    let html = format!("<div><p><strong>PLANNING COMMITTEE</strong> (Meeting times)</p><p>{START}</p><p>{END}</p></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("PLANNING COMMITTEE (Meeting times)\n\n{START}\n\n{END}")
    );
}
