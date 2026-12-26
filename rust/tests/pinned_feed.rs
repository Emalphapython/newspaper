use emalpha_newspaper::parse_with_url;

#[test]
fn pinned_story_matches_requested_page_and_heading() {
    let url = "https://example.org/feed/methane";
    let title = "Parliament delays methane rule";
    let other = format!("<article>{}</article>", "<p>The opposition was asked to act responsibly after the protest in the city last week.</p>".repeat(8));
    let page=format!("<title>{title}</title><link rel='canonical' href='{url}'><meta property='og:title' content='{title}'><main><div class='sticky-post'><article><h2>{title}</h2><div class='markup'><p>The vote was <a href='/source'>341</a> to 224.</p><p>The rules will apply next winter.</p></div></article></div>{other}</main>");
    let t = parse_with_url(&page, url, "en").text;
    assert!(
        t.contains("341") && t.contains("next winter") && !t.contains("opposition"),
        "{t}"
    );
    for bad in [
        page.replace("<h2>", "<h2>Other "),
        page.replace(url, "https://example.org/feed/other"),
        page.replace("class='sticky-post'", "hidden class='sticky-post'"),
    ] {
        assert!(!parse_with_url(&bad, url, "en").text.contains("341"));
    }
}
