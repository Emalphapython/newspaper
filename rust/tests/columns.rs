use emalpha_newspaper::parse;
const A: &str = "The council approved funding for a new school in the southern district.";
const B: &str = "The new school will open in September and have space for five hundred students.";
const C: &str = "Construction is scheduled to begin in May after the council completes the environmental impact study.";
const T: &str = "The new school will open next year";
const OTHER: &str =
    "The professional basketball team will play a final match in London before the season ends.";
fn head() -> String {
    format!("<meta property='og:type' content='article'><meta property='og:title' content='{T}'><h1>{T}</h1>")
}
#[test]
fn numbered_sections_share_an_article() {
    let section = |i, text| format!("<div id='paragraph-{i}'><div class='copy'>{text}</div></div>");
    let lead = section(1, format!("<p>{A}</p><p>{B}</p>"));
    let tail = section(2, format!("<p>{C}</p>").repeat(8));
    let html=format!("{}<div>{lead}{tail}<div id='recommendations'><div class='copy'><p>{OTHER}</p></div></div></div>",head());
    let body = parse(&html, "en").text;
    assert!(
        body.contains(A) && body.contains(C) && !body.contains(OTHER),
        "{body}"
    );
}
#[test]
fn scattered_dom_needs_visible_schema_evidence() {
    let lead = format!("<div><p>{A}</p><p>{B}</p><p>{OTHER}</p></div>");
    let tail = format!("<p>{C}</p>").repeat(8);
    let html = format!(
        r#"{}<script type="application/ld+json">{{"@type":"NewsArticle","headline":"{T}","articleBody":"{A} {B} Extra words in a summary. {C}"}}</script><div><div>{lead}</div></div><div><div><div>{tail}</div></div></div>"#,
        head()
    );
    let body = parse(&html, "en").text;
    assert!(
        body.contains(A) && body.contains(B) && body.contains(C) && !body.contains(OTHER),
        "{body}"
    );
    for bad in [
        html.replace(&lead, ""),
        html.replace("NewsArticle", "Product"),
        html.replace("Extra words in a summary. Construction", "Other event"),
    ] {
        assert!(!parse(&bad, "en").text.contains(A));
    }
}
#[test]
fn repeated_headed_secondary_stories_do_not_take_over() {
    let header = head()
        .replace("<h1>", "<article><header><h1 itemprop='headline'>")
        .replace("</h1>", "</h1></header>");
    let card=format!("<div class='additional'><div><h1>A different headline for a longer article</h1></div><div>{}</div></div>",format!("<p>{OTHER}</p>").repeat(7));
    let html=format!("{header}<div><div><div><p>{A}</p><p>{B}</p></div></div></div><div>{card}{card}</div></article>");
    let body = parse(&html, "en").text;
    assert!(
        body.contains(A) && body.contains(B) && !body.contains(OTHER),
        "{body}"
    );
}

#[test]
fn structured_prose_confirms_wrapped_quotes_without_erasing_breaks() {
    let lead=format!("<div><p>{A}</p><p>The council<br>will hear proposals for a new school in the southern district.</p></div>");
    let tail = format!("<p>{C}</p>").repeat(8);
    let html = format!(
        r#"{}<script type="application/ld+json">{{"@type":"NewsArticle","headline":"{T}","articleBody":"{A} The council will hear proposals for a new school in the southern district. {C}"}}</script><div><div>{lead}</div></div><div><div><div>{tail}</div></div></div>"#,
        head()
    );
    let body = parse(&html, "en").text;
    assert!(
        body.contains("The council\n\nwill hear proposals"),
        "{body}"
    );
}
