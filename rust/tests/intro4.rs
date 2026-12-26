use emalpha_newspaper::parse;

#[test]
fn introductions_before_main_column() {
    let lead = "New housing funding supports local students.";
    let note = "Prices reflect median values.";
    let body = "The government will spend an additional billion dollars on the project next year.";
    let summary = format!("<p class='summary'>{lead}</p>");
    let first = format!("<div class='content-detail-first-paragraph'><p>{lead}</p></div>");
    let listing = format!(
        "<p class='lead'>{lead}</p><div class='tw'><table></table></div><p class='note'>{note}</p>"
    );
    for (tag, layout, intro) in [
        ("div", "page-content-inner", summary),
        ("div", "content-detail", first),
        ("main", "wrap", listing),
    ] {
        let html = format!(
            "<{tag} class='{layout}'>{intro}<section><p>{body}</p><p>{body}</p></section></{tag}>"
        );
        let text = parse(&html, "en").text;
        assert!(text.starts_with(lead), "{layout}: {text}");
        assert!(text.contains(body));
        if layout == "wrap" {
            assert!(text.contains(note));
        }
    }
}
