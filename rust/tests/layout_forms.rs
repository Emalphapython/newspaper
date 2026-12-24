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
