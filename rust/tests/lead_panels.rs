use emalpha_newspaper::parse;
const LEAD:&str="The central bank raised rates today because prices were rising faster than its 2% annual target.";
const BODY: &str =
    "The deposit facility rate, the main policy benchmark, will rise again in the coming months.";
const END:&str="The bank will make an announcement after the next meeting of its governing council, scheduled for the end of the year.";
#[test]
fn aside_immediately_before_selected_text() {
    let page=format!("<meta property='og:description' content='{LEAD}'><h1>Interest rates</h1><div><aside>{LEAD}</aside>{BODY}<br><br>{END}</div>");
    let t = parse(&page, "en").text;
    assert!(t.starts_with(LEAD) && t.contains(BODY), "{t}");
    for s in [
        page.replace("<aside>", "<aside hidden>"),
        page.replace("og:description", "other"),
    ] {
        assert!(!parse(&s, "en").text.contains(LEAD));
    }
}
#[test]
fn topic_and_subtitle() {
    let topic = "Interest rate updates for the 23rd day of the quarter";
    let page=format!("<meta property='og:description' content='{LEAD}'><div class='news-body'><div class='news_rutitr'>{topic}</div><div><h1>Interest rates</h1></div><div class='subtitle'><p itemprop='description'>{LEAD}</p></div><div class='body'><p>{BODY}</p><p>{END}</p></div></div>");
    let t = parse(&page, "en").text;
    assert!(
        t.contains(topic) && t.contains(LEAD) && t.contains(BODY),
        "{t}"
    );
}
#[test]
fn split_report_preserves_panels() {
    let page=format!("<meta property='og:description' content='{LEAD}'><main><h1>Interest rates</h1><div><div data-glossary-root class='prose'><p>{LEAD}</p></div></div><div><div data-glossary-root class='prose'><p>{BODY}</p><p>{END}</p></div></div></main>");
    let t = parse(&page, "en").text;
    for hidden in ["hidden", "aria-hidden='true'", "style='visibility:hidden'"] {
        let other = page.replacen(
            "data-glossary-root",
            &format!("data-glossary-root {hidden}"),
            1,
        );
        assert!(!parse(&other, "en").text.contains(LEAD));
    }
    assert_eq!(t, format!("{LEAD}\n\n{BODY}\n\n{END}"));
}

#[test]
fn a_restricted_panel_cannot_extend_the_opening() {
    let page = format!(
        r#"<meta property="og:description" content="{LEAD}"><main><div class="prose" data-glossary-root><p>{LEAD}</p></div><div class="prose" data-glossary-root data-access="paid"><p>Confidential.</p></div></main>"#
    );
    assert_eq!(parse(&page, "en").text, LEAD);
}
#[test]
fn panels_do_not_merge_sibling_reports_or_insert_promotions() {
    let first=format!("<meta property='og:description' content='{LEAD}'><main><article><div class='prose' data-glossary-root><p>{LEAD}</p></div>");
    for boundary in ["</article><article>", ""] {
        let class = if boundary.is_empty() {
            "advertisement"
        } else {
            ""
        };
        let html=format!("{first}{boundary}<div class='prose' data-glossary-root><p class='{class}'>Unrelated material.</p></div></article></main>");
        assert_eq!(parse(&html, "en").text, LEAD);
    }
}
