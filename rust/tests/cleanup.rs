use emalpha_newspaper::parse;

#[test]
fn article_caption_asides_preserve_context_without_sidebars() {
    let html = r#"<article><p>The city unveiled its new bridge this morning.</p>
        <aside class="caption-left"><p>The temporary bridge to the east will open tomorrow.</p></aside>
        <aside class="caption-left related-stories"><p>Read about the upcoming election here.</p></aside>
        <aside><p>Find other stories about the region and its attractions.</p></aside>
        <p>Commuters can cross the new bridge starting Monday.</p></article>"#;
    assert_eq!(
        parse(html, "en").text,
        "The city unveiled its new bridge this morning.\n\nThe temporary bridge to the east will open tomorrow.\n\nCommuters can cross the new bridge starting Monday."
    );
}

#[test]
fn visibility_and_navigation_markers_exclude_non_article_text() {
    let html = r#"<article><p>The city unveiled its new bridge this morning.</p>
        <div role="navigation"><p>Go to the home page and find the latest reports.</p></div>
        <div class="story-highlights"><p>These highlights repeat the article.</p></div>
        <p style="DISPLAY : none !important; display:block">This hidden preview was replaced before publication.</p>
        <p style="display:none; display:block">Commuters can use the bridge starting Monday.</p></article>"#;
    assert_eq!(
        parse(html, "en").text,
        "The city unveiled its new bridge this morning.\n\nCommuters can use the bridge starting Monday."
    );
}

#[test]
fn explicit_article_body_survives_conflicting_class_name() {
    let html = r#"<div class="social-story" itemprop="text articleBody">
        <p>The city unveiled its new bridge this morning.</p></div>"#;
    assert_eq!(
        parse(html, "en").text,
        "The city unveiled its new bridge this morning."
    );
}

#[test]
fn visible_display_overrides_hidden() {
    for value in ["block flow", "var(--layout)"] {
        let html = format!("<article><p style='display:none;display:{value}'>The stadium will open to the public on Friday.</p></article>");
        assert_eq!(
            parse(&html, "en").text,
            "The stadium will open to the public on Friday."
        );
    }
}

#[test]
fn sports_and_list_labels_preserve_prose() {
    let html = "<article><div class='pitch'><p>The ground crew prepared the pitch for the game.</p></div><ol><li class='count'>The final count was announced by the officials.</li></ol></article>";
    let body = parse(html, "en").text;
    assert!(body.contains("ground crew"), "{body}");
    assert!(body.contains("final count"), "{body}");
}

#[test]
fn error_headline_can_be_an_article() {
    let html = "<title>Page Not Found: Inside the broken internet</title><div class='error-wrapper'><h1>Page Not Found: Inside the broken internet</h1><p>The team tracked down the cause of the broken links.</p></div>";
    assert!(parse(html, "en").text.contains("team tracked"));
}

#[test]
fn form_controls_and_dialogs_cannot_substitute_for_an_article() {
    let message = "Select the country where you would like to receive updates from our team.";
    for widget in [
        format!("<select><option>{message}</option></select>"),
        format!("<textarea>{message}</textarea>"),
        format!("<div role='dialog'><p>{message}</p></div>"),
        format!("<div role='menu'><p>{message}</p></div>"),
    ] {
        assert_eq!(
            parse(&format!("<div>{widget}</div>"), "en").text,
            "",
            "{widget}"
        );
    }
}

#[test]
fn transient_ui_cannot_override_embedded_article() {
    let story = "The city council approved the plan to reopen the park in the spring.";
    for widget in [
        "notificationPopup",
        "loading-indicator",
        "login-panel",
        "login_set",
    ] {
        let html = format!(
            r#"<title>Park reopens</title>
        <div class="{widget}"><p>Please sign up to get our latest updates every week.</p></div>
        <script type="application/ld+json">{{"@type":"Article","headline":"Park reopens","articleBody":"{story}"}}</script>"#
        );
        assert_eq!(parse(&html, "en").text, story, "{widget}");
    }
}
