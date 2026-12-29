use emalpha_newspaper::parse;

#[test]
fn spanish_story_column_is_not_an_ad_slot() {
    let first = "The city council has agreed to open the new park to the public this summer after a long debate.";
    let last = "The park will have a new playground and a footpath to the town centre when it opens in July.";
    let body = format!("<p>{first}</p><div class='ad'><p>Sponsored</p></div><p>{last}</p>");
    let page = format!("<p>Updated today.</p><div class='cuerpo-articulo'><div class='cuerpo-ad' id='cuerpo-ad'>{body}</div></div>");
    let slot = page.replace("class='ad'", "class='ad' data-ad-slot='inline'");
    assert_eq!(parse(&slot, "en").text, format!("{first}\n\n{last}"));
    for layout in [page.clone(), page.replace("cuerpo-articulo", "wrapper")] {
        let story = parse(&layout, "en").text;
        assert!(story.starts_with(first) && story.ends_with(last));
        assert_eq!(
            story,
            parse(&layout.replace("class='ad'", "class='box'"), "en").text
        );
    }
    let brief = page.replace(last, "Short.");
    assert!(parse(&brief, "en").text.starts_with(first));
    for excluded in [
        page.replace("class='cuerpo-ad'", "class='cuerpo-ad paywall'"),
        page.replace("class='cuerpo-ad'", "class='cuerpo-ad premium'"),
        format!("<div class='paywall'>{page}</div>"),
        page.replace("cuerpo-articulo", "related"),
        page.replace("id='cuerpo-ad'", "id='cuerpo-ad' data-ad-slot='wall'"),
        page.replace("cuerpo-articulo", "cuerpo-articulo premium"),
        page.replace("cuerpo-ad'", "cuerpo-ad' hidden"),
    ] {
        assert!(!parse(&excluded, "en").text.contains(first));
    }
}
