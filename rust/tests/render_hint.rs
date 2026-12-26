use emalpha_newspaper::{parse, should_render};

#[test]
fn javascript_article_slot_requires_independent_evidence() {
    let shell = r#"<div id="__nuxt"><div class="news-view-content"></div></div>
        <script>window.__NUXT__={post:{},error:null}</script><script src="/app.js"></script>"#;
    let empty = parse(shell, "");
    assert!(empty.text.is_empty());
    assert!(should_render(shell, &empty));
    for page in [
        shell.replace("post:{}", "menu:{}"),
        shell.replace("news-view-content", "navigation"),
        shell.replace("src=", "data-src="),
        shell.replace("error:null", "error:{statusCode:404}"),
        format!("<div class='paywall'></div>{shell}"),
        format!("<meta name='access' content='premium'>{shell}"),
        format!("<title>Access denied</title>{shell}"),
        shell
            .replace("news-view-content", "news-view-content hidden")
            .replace("<div class", "<div hidden class"),
    ] {
        assert!(!should_render(&page, &empty), "{page}");
    }
    let rendered = shell.replace("</div></div>", "<p>The company increased exports by thirty percent in the last quarter after opening its new factory.</p></div></div>");
    let story = parse(&rendered, "en");
    assert!(story.text.contains("thirty percent"));
    assert!(!should_render(&rendered, &story));
    assert!(!should_render(shell, &story));
}

#[test]
fn inactive_slots_and_non_executable_assets_are_insufficient() {
    let page = r#"<div class="article-body"></div><script>window.state={article:null}</script><script src="app.js"></script>"#;
    let empty = parse("", "");
    assert!(should_render(page, &empty));
    for inert in [
        page.replace("<div", "<div style='display: none'"),
        page.replace("<div", "<div aria-hidden='TRUE'"),
        page.replace("<div", "<div inert"),
        page.replace("<script src", "<script type='text/plain' src"),
        page.replace("app.js", "javascript:void(0)"),
        format!("<template>{page}</template>"),
        format!("<aside>{page}</aside>"),
        format!("<h1>Verify you are human</h1>{page}"),
        format!("<main>Please enable JavaScript and cookies to continue</main>{page}"),
    ] {
        assert!(!should_render(&inert, &empty), "{inert}");
    }
}

#[test]
fn render_decision_explains_empty_and_visible_pages() {
    use emalpha_newspaper::{diagnose, Article};
    let empty = Article::default();
    let page = r#"<div itemprop="articleBody" aria-busy="true"></div><script type="module" src="bundle.js"></script>"#;
    let result = diagnose(page, &empty);
    assert_eq!(result.status, "render_required");
    assert!(result.reasons.contains(&"loading_placeholder"));
    assert!(result.reasons.contains(&"external_script"));
    let no_model = page.replace("true", "false");
    assert_eq!(diagnose(&no_model, &empty).status, "no_evidence");
    let next = format!(
        r#"{no_model}<script type="application/json">{{"props":{{"story":null}}}}</script>"#
    );
    let decision = diagnose(&next, &empty);
    assert_eq!(decision.status, "render_required");
    assert!(decision.reasons.contains(&"unloaded_application_state"));
    assert_eq!(
        diagnose(&format!("<div data-access='locked'></div>{page}"), &empty).status,
        "blocked"
    );
    let article = Article {
        text: "Rates fell 2%.".into(),
        ..Default::default()
    };
    assert_eq!(diagnose(page, &article).status, "content");
}
