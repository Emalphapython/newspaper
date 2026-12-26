use emalpha_newspaper::parse;
const PROSE:&str="The representatives of the committee voted for the proposed change to the law after several weeks of public hearings.";
const DETAIL:&str="The trade association warned that the proposed restrictions could raise prices for customers. This would affect smaller businesses as well.";
fn body(extra: &str) -> String {
    parse(
        &format!("<article><div><p>{PROSE}</p>{extra}<p>{PROSE}</p></div></article>"),
        "en",
    )
    .text
}
#[test]
fn caption_confirmed_by_adjacent_image() {
    let html=format!("<div><div><img alt='{DETAIL}'></div><div class='photo__caption'><span class='photo-caption'>{DETAIL}</span></div><div class='photo-source'>Credit</div></div>");
    let result = body(&html);
    assert_eq!(result.matches(DETAIL).count(), 1, "{result}");
    assert!(!result.contains("Credit"));
    assert!(!body(&html.replace(&format!("alt='{DETAIL}'"), "alt='other'")).contains(DETAIL));
}
#[test]
fn embedded_infobox() {
    let html=format!("<div><div><div><div class=infobox-title>Trade associations and their response to the proposed measures</div><div>{DETAIL}<br><br>{PROSE}</div></div></div></div>");
    let result = body(&html);
    assert!(result.contains(DETAIL), "{result}");
    assert!(
        !body(&html.replace(DETAIL, &format!("<a href='/more'>{DETAIL}</a>"))).contains(DETAIL)
    );
}
