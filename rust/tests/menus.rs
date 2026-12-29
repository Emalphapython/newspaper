use emalpha_newspaper::parse;

const HEAD: &str = "The regulator has issued a decision on competition in the cable market";
const LEAD: &str = "Cable makers and their trade group have agreed to revise the way they set their wholesale prices.";
const DETAIL: &str = "Investigators said the firms had shared costs over ten years and coordinated their quarterly increases.";

fn layout() -> String {
    format!(
        r#"<title>{HEAD}</title><meta property="og:title" content="{HEAD}">
        <meta property="og:type" content="article"><meta property="og:description" content="{LEAD}">
        <div id="navigation" role="navigation">
        <header><nav><p>This is a line about an unrelated story in the menu.</p></nav></header>
        <main><h1>{HEAD}</h1><section><p>{LEAD}</p><p>{DETAIL}</p></section></main>
        <footer><p>Get the latest promotions from our sponsors.</p></footer></div>"#
    )
}

#[test]
fn an_outer_page_shell_can_include_both_navigation_and_a_proven_story() {
    let story = layout();
    let shell = r#"id="navigation" role="navigation""#;
    for html in [
        story.clone(),
        story
            .replace(shell, "class='footer-spacing'")
            .replace("main>", "article>"),
        story
            .replace(shell, "class='column-menu'")
            .replace("<main>", "<div class='menu-type-expanded-menu'><section>")
            .replace("</main>", "</section></div>"),
        story
            .replace(shell, "class='page-menu'")
            .replace("main>", "section>")
            .replace(
                "content=\"Cable makers",
                "content=\"Writer Name Cable makers",
            )
            .replace("<section><p>", "<section><p>Writer Name</p><p>"),
    ] {
        let result = parse(&html, "en").text;
        assert!(
            result.contains(LEAD) && result.ends_with(DETAIL),
            "{result}"
        );
        assert!(!result.contains("unrelated") && !result.contains("sponsors"));
    }
}

#[test]
fn a_navigation_panel_with_unverified_headline_or_scope_stays_out() {
    let story = layout();
    for s in [
        story.replace("<main>", "<main hidden>"),
        story.replace("<main>", "<main data-paid='true'>"),
        story.replace("<main>", "<main class='related'>"),
        story.replace("<h1>", "<h1 hidden>"),
        story.replace("<h1>", "<h1>Other "),
        story.replace("<h1>", "<h1>Other story</h1><h1>"),
        story.replace("content=\"article\"", "content=\"website\""),
        story
            .replace("<footer>", "<aside>")
            .replace("</footer>", "</aside>"),
        story
            .replace("<header>", "<nav>")
            .replace("</header>", "</nav>"),
        story.replace("<main>", "<main></main><main>"),
        story.replace("id=\"navigation\"", "class='newsletter navigation'"),
        story.replace(r#"id="navigation" role="navigation""#, "class='menu'"),
        story.replace(r#"id="navigation" role="navigation""#, "class='footer'"),
        story
            .replace("<div id=\"navigation\"", "<nav id=\"navigation\"")
            .replace("</div>", "</nav>"),
    ] {
        assert!(!parse(&s, "en").text.contains(DETAIL), "{s}");
    }
}

#[test]
fn a_visible_subtitle_after_the_heading_keeps_an_attributed_fact() {
    let summary = "The commission said all seven producers will have to file quarterly compliance reports until 2030.";
    let template = layout()
        .replace(&format!("content=\"{LEAD}\""), &format!("content=\"{summary}\""))
        .replace(&format!("<h1>{HEAD}</h1>"), &format!("<div class='heading'><h1>{HEAD}</h1><div class='article-header-subtitle'>{summary}</div></div>"));
    for kind in [
        "article-header-subtitle",
        "report-subtitle",
        "page_subtitle",
    ] {
        let s = template.replace("article-header-subtitle", kind);
        assert_eq!(
            parse(&s, "en").text,
            format!("{summary}\n\n{LEAD}\n\n{DETAIL}"),
            "{kind}"
        );
    }
    for s in [
        template.replace("article-header-subtitle", "related"),
        template.replace("article-header-subtitle", "promo"),
        template.replace(
            "class='article-header-subtitle'",
            "hidden class='article-header-subtitle'",
        ),
        template.replace(
            "class='article-header-subtitle'",
            "data-ad-slot='top' class='article-header-subtitle'",
        ),
        template.replace(
            &format!("content=\"{summary}\""),
            "content=\"Unrelated news\"",
        ),
    ] {
        assert_eq!(parse(&s, "en").text, format!("{LEAD}\n\n{DETAIL}"));
    }
}

fn page() -> String {
    format!(
        r#"<title>Press office - {HEAD}</title>
        <meta property="og:title" content="Press office - {HEAD}">
        <meta name="description" content="Cable makers and their trade group have agreed to revise the way they set their wholesale prices…">
        <main><section id="content-menu"><div><h1>B98 - {HEAD}</h1>
        <div><p>{LEAD}</p><p>{DETAIL}</p><p><a href="/ruling">Read the decision</a></p></div>
        </div></section></main>"#
    )
}

#[test]
fn a_layout_label_cannot_hide_a_corroborated_article() {
    let html = page();
    for s in [
        html.clone(),
        html.replace("content-menu", "menu-body"),
        html.replace("content-menu", "news_menu")
            .replace("B98 - ", "")
            .replace("Press office - ", ""),
        html.replace(r#"id="content-menu""#, r#"class="page content-menu""#)
            .replace(
                "</div></section>",
                "<div data-ad-slot='rail'><p>Other story</p></div></div></section>",
            ),
    ] {
        assert_eq!(parse(&s, "en").text, format!("{LEAD}\n\n{DETAIL}"));
    }
}

#[test]
fn a_navigation_panel_or_an_unrelated_teaser_is_not_the_story() {
    let html = page();
    for s in [
        html.replace("content-menu","menu"),
        html.replace("content-menu","footer-menu"),
        html.replace("<section", "<section role='navigation'"),
        html.replace("<section", "<section data-paid='true'"),
        html.replace("<section", "<section hidden"),
        html.replace("<section", "<section data-ad-slot='banner'"),
        html.replace("<section", "<section class='related'"),
        html.replace("<section", "<section class='promo'"),
        html.replace("<h1>", "<nav><a href='/index'>Topics</a></nav><h1>"),
        html.replace("<h1>", "<h1>Second story</h1><h1>"),
        html.replace("<h1>", "<h1 hidden>"),
        html.replace(&format!("B98 - {HEAD}"), "B98 - A different ruling on the banking industry"),
        html.replace(&format!("<p>{LEAD}"), "<p>It is a different story entirely, even though this article is listed with the original heading."),
        html.replace(&format!("<p>{DETAIL}</p>"), &format!("<p><a href='/other'>{DETAIL}</a></p>")),
    ] {
        assert!(parse(&s, "en").text.is_empty(), "{s}");
    }
}
