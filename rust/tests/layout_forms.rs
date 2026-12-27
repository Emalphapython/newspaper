use emalpha_newspaper::parse;
const FIRST:&str="The bridge will reopen for the first time in three years after workers finished painting its towers on Monday.";
const LAST:&str="Traffic will resume in both directions at the weekend and the first bus will leave the station shortly after dawn.";
#[test]
fn reading_region_in_legacy_forms() {
    let story = format!("<p>{FIRST}</p><p>{LAST}</p>");
    for shell in [
        "<form><div class='board-detail'><div class='detail-body caption para'>BODY</div></div></form>",
        "<form><div class='v_news_content'>BODY</div></form>",
        "<section class=article><form><div class=arti_txt>BODY</div></form></section>",
    ] {
        let page=shell.replace("BODY",&story).replace("<form>","<form><input type=hidden><p>Sign up to receive email notifications.</p>");
        assert_eq!(parse(&page,"en").text,format!("{FIRST}\n\n{LAST}"));
        for bad in [page.replace("type=hidden","type=email"),page.replace("<form>","<form hidden>"),page.replace("<form>","<form class=paywall>"),page.replace("<form>","<form><textarea></textarea>"),page.replace(LAST,FIRST)] {
            assert_eq!(parse(&bad,"en").text,"");
        }
    }
}

#[test]
fn separate_paragraph_wrappers_in_the_same_reading_region() {
    let zh = (
        "本月六日晚，學院召開了教職員代表大會，宣布校舍修繕計畫的最新進度。",
        "會議首先討論了校舍改善的時間表，並決定在下學期開始之前完成圖書館和實驗室的整修工作。代表們也要求財務部門在下次會議之前公開各項經費的使用情況。",
    );
    for (lang, (first, last)) in [("zh", zh), ("en", (FIRST, LAST))] {
        for layout in ["v_news_content", "arti_txt"] {
            let inner = format!("<div><p>{first}</p></div><div> </div><div><p>{last}</p></div>");
            let page = format!("<form><div class='{layout}'><div>{inner}</div></div></form>");
            let text = parse(&page, lang).text;
            assert_eq!(text, format!("{first}\n\n{last}"), "{lang} {layout}");
        }
    }
}

#[test]
fn separate_stories_in_an_editor_are_not_one_body() {
    let extra =
        "The football club has reached an agreement with its new head coach for the next season.";
    for label in ["itemid='/sport'", "data-article-id='other'"] {
        for name in ["arti_txt", "v_news_content"] {
            let page = format!(
                "<form><div class='{name}'><div><p>{FIRST}</p><p>{LAST}</p></div>
                <div {label}><p>{extra}</p></div></div></form>"
            );
            let text = parse(&page, "en").text;
            assert!(
                text.contains(FIRST) && text.contains(LAST) && !text.contains(extra),
                "{name} {label} {text}"
            );
        }
    }
}

#[test]
fn a_linked_headline_breaks_a_reading_column() {
    for name in ["arti_txt", "v_news_content"] {
        let page = format!(
            "<form><div class='{name}'><div><div><p>{FIRST}</p></div><div><p>{LAST}</p></div></div>
             <h2><a href='/sports'>New coach named</a></h2>
             <p>The local team named a new coach and announced the full squad for the next season on Tuesday.</p>
             <p>The players will start with the new training programme at the beginning of next month.</p></div></form>"
        );
        let text = parse(&page, "en").text;
        assert_eq!(text, format!("{FIRST}\n\n{LAST}"), "{name}");
    }
}
#[test]
fn a_form_cannot_recover_a_restricted_or_unrelated_panel() {
    let page = format!("<form><div class='arti_txt'><div><p>{FIRST}</p></div><div><p>{LAST}</p></div></div></form>");
    for flag in [
        "data-private='true'",
        "data-members-only='true'",
        "data-status='draft'",
    ] {
        for tag in ["<form", "<div class", "<p"] {
            let marked = page.replace(tag, &format!("{tag} {flag}"));
            assert!(parse(&marked, "en").text.is_empty(), "{marked}");
        }
    }
    let sports =
        "The football club announced that it has appointed a replacement for its head coach.";
    let second = format!("<div><p><b>Sponsored content</b></p><p>{sports}</p></div>");
    let page =
        format!("<div class='v_news_content'><div><p>{FIRST}</p><p>{LAST}</p></div>{second}</div>");
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn keep_the_story_across_a_citation_or_a_link_to_the_same_page() {
    let update = "The new timetable was updated after engineers found damage during their final inspection of the bridge.";
    for heading in [
        "<h2>What the <a href='/lab'>laboratory</a> found</h2>",
        "<h2><a href='/bridge#updates'>Inspection update</a></h2>",
        "<h2><a href='/sources/report.pdf'>Source report</a></h2>",
    ] {
        let page = format!("<form><div class='v_news_content'><div><p>{FIRST}</p><p>{LAST}</p></div>{heading}<p>{update}</p></div></form>");
        let text =
            emalpha_newspaper::parse_with_url(&page, "https://example.org/bridge", "en").text;
        assert!(
            text.contains(FIRST) && text.contains(LAST) && text.contains(update),
            "{heading} {text}"
        );
    }
}

#[test]
fn stay_inside_the_public_reading_column() {
    let article =
        format!("<div class='arti_txt'><div><p>{FIRST}</p></div><div><p>{LAST}</p></div></div>");
    for wrapper in [
        "<aside>",
        "<footer>",
        "<div data-private='true'>",
        "<div class='feed'>",
    ] {
        let html = format!("{wrapper}<form>{article}</form>");
        assert!(parse(&html, "en").text.is_empty(), "{wrapper}");
    }
    let html = format!("<form><input type='hidden'>{article}<div data-status='draft'><p>Unpublished comments.</p></div></form>");
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn menu_settings_on_site_wrapper() {
    let page=format!("<div class='site -menu-off-canvas -menu-icon-small'><nav><p>Other sections of the paper.</p></nav><main><article><p>{FIRST}</p><p>{LAST}</p></article></main></div>");
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
    for bad in [
        "site menu",
        "site sidebar",
        "site related",
        "menu",
        "site paywall",
    ] {
        assert_eq!(
            parse(&page.replace("site ", &format!("{bad} ")), "en").text,
            ""
        );
    }
}
