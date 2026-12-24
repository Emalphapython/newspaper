use emalpha_newspaper::parse;
#[test]
fn malformed_link_in_header_does_not_swallow_article() {
    let body = "The station opens in May after a year of repairs to its roof and windows.";
    for header in [
        "<a><div><div>X</div> <div>Y</a></div></div>",
        "<a><div><div>X</div> <div><a>Y</a></div></div></a>",
    ] {
        let html = format!("<header>{header}</header><article><p>{body}</p></article>");
        assert_eq!(parse(&html, "en").text, body);
        let linked = html
            .replace("<article>", "<a><article>")
            .replace("</article>", "</article></a>");
        assert!(parse(&linked, "en").text.is_empty());
    }
}
