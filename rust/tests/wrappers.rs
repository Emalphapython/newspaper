use emalpha_newspaper::parse;

#[test]
fn ad_columns_around_the_page_do_not_hide_verified_reporting() {
    let title = "Parliament adopts the national water strategy";
    let first = "The new strategy will protect the water supply of the coastal region for the next thirty years, the minister said.";
    let second = "The first regional projects are due to begin in March with support from the national development fund.";
    let third = "The council approved a budget of 12 million dollars to fund the repairs and voted to conduct a review in July.";
    let page = format!(
        r#"<meta property="og:title" content="{title}"><meta property="og:description" content="{first}">
        <main><div class="container vertical-ad-con"><div class="row"><h1>{title}</h1>
        <div class="article-body"><p>{first}</p><div class="ad-slot"><p>Apply for a discount today.</p></div>
        <p>{second}</p><p>{third}</p></div></div></div></main>"#
    );
    let body = format!("{first}\n\n{second}\n\n{third}");
    for layout in ["vertical-ad-con", "horizontal-ad-container"] {
        let report = page.replace("vertical-ad-con", layout);
        assert_eq!(parse(&report, "en").text, body);
        let label = report.replace("<main><div ", "<main><div id='ads' ");
        assert_eq!(parse(&label, "en").text, body);
        let unrelated =
            "The new government announced the election results at a separate event in the capital.";
        for fragment in [
            format!("<p data-private='true'>{unrelated}</p>"),
            format!("<p><strong data-status='draft'>{unrelated}</strong></p>"),
            format!("<section><h2>More news</h2><p>{unrelated}</p></section>"),
            format!("<p itemid='https://news.example/other'>{unrelated}</p>"),
        ] {
            let injected = report.replace(&format!("<p>{third}"), &format!("{fragment}<p>{third}"));
            assert_eq!(parse(&injected, "en").text, body);
        }
        for flag in [
            r#""requiresLogin":true"#,
            r#""isPublished":false"#,
            r#""isDraft":true"#,
            r#""isRestricted":true"#,
            r#""isDeleted":true"#,
            r#""isPublic":false"#,
            r#""deletedAt":"2026-07-01""#,
            r#""hasPart":[{"isRestricted":true}]"#,
            r#""mainEntity":{"isRestricted":true}"#,
        ] {
            for data in [
                format!(r#"{{"@type":"NewsArticle","headline":"{title}",{flag}}}"#),
                format!(r#"{{{flag},"@graph":[{{"@type":"NewsArticle"}}]}}"#),
                format!(r#"[{{"@graph":[{{"@type":"NewsArticle",{flag}}}]}}]"#),
            ] {
                let flagged =
                    format!(r#"<script type="application/ld+json">{data}</script>{report}"#);
                assert!(parse(&flagged, "en").text.is_empty(), "{data}");
            }
        }
        let public = format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isPublic":true,"isRestricted":false,"deletedAt":null}}</script>{report}"#
        );
        assert_eq!(parse(&public, "en").text, body);
        // A page-level membership label can coexist with a visible story.
        // The label never authorizes a hidden or explicitly gated region.
        let labeled = format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isMembersOnly":true}}</script>{report}"#
        );
        assert_eq!(parse(&labeled, "en").text, body);
        for other in [
            labeled.replace("class=\"article-body\"", "class=\"article-body\" hidden"),
            labeled.replace(
                "class=\"article-body\"",
                "class=\"article-body\" data-access='members-only'",
            ),
            public.replace("<script ", "<script data-private='true' "),
            report.replace("<main><div ", "<main><div id='ads' data-ad-slot='top' "),
            report.replace("<main><div ", "<main><div data-article-id='other' "),
            report
                .replace("<main>", "<aside>")
                .replace("</main>", "</aside>"),
            report.replace("<h1>", "<h1>Other story "),
            report.replace(
                "class=\"article-body\"",
                "class=\"article-body\" data-paid=\"true\"",
            ),
            report.replace("class=\"row\"", "class=\"row\" hidden"),
            report.replace("class=\"row\"", "class=\"row sponsored\""),
            report.replace("class=\"row\"", "class=\"row\" data-private=\"true\""),
            report.replace("class=\"container ", "class=\"container ad-slot "),
            report.replace(&format!("<p>{first}"), "<p>A different opening"),
        ] {
            assert!(!parse(&other, "en").text.contains(second), "{other}");
        }
    }
}

#[test]
fn sharing_disabled_on_content_wrapper() {
    let html = r#"<div class="entry-content no-share">
        <p>The farmers harvested the last of the apples today.</p>
        <div class="no-share share-links"><p>Share this story with your friends.</p></div>
        <p>The orchard will reopen in the spring.</p></div>"#;
    assert_eq!(parse(html, "en").text,
        "The farmers harvested the last of the apples today.\n\nThe orchard will reopen in the spring.");
}

#[test]
fn page_wide_form_can_contain_an_article() {
    let html = r#"<form><p>Enter your name to get the latest news.</p>
        <main><article><p>The city will open the bridge on Monday.</p></article></main>
        <p>Sign up for the latest news today.</p></form>"#;
    assert_eq!(
        parse(html, "en").text,
        "The city will open the bridge on Monday."
    );
    assert_eq!(
        parse(
            "<form><p>Enter your name to get the latest news.</p></form>",
            "en"
        )
        .text,
        ""
    );
}

#[test]
fn ad_column_layout_contains_main_story() {
    let html = r#"<div class="page-inner layout-ads-2col">
        <main><p>The library has opened a new wing for children.</p>
        <div class="inline-ads"><p>Buy these books for your family today.</p></div>
        <p hidden>This paragraph remains hidden.</p></main></div>"#;
    let body = parse(html, "en").text;
    assert!(body.starts_with("The library has opened a new wing for children."));
    assert!(!body.contains("remains hidden"));
    assert_eq!(
        body,
        parse(&html.replace("inline-ads", "insert"), "en").text
    );
    let slot = html.replace(
        "class=\"inline-ads\"",
        "class=\"inline-ads\" data-ad-slot='inline'",
    );
    assert_eq!(
        parse(&slot, "en").text,
        "The library has opened a new wing for children."
    );
}

#[test]
fn layout_modifiers_do_not_hide_the_story_or_unhide_widgets() {
    let story = "The city will open the bridge on Monday.";
    for layout in [
        "with-share",
        "has-share-float",
        "have-share_sticky",
        "wrapper--with-ads",
        "row-with-ad",
        "disable-ads",
        "social-after-title",
    ] {
        let html = format!(
            r#"<div class="entry-content {layout}">
                <div class="share-links"><p>Please share this story with your friends.</p></div>
                <p>{story}</p>
                <div class="promo-with-ads"><p>Buy a new car at the store today.</p></div>
                <div class="ads {layout}"><p>Take advantage of the offer today.</p></div>
            </div>"#
        );
        let body = parse(&html, "en").text;
        assert!(
            body.starts_with(story) && !body.contains("share this") && !body.contains("new car")
        );
        assert_eq!(
            body,
            parse(&html.replace("class=\"ads ", "class=\"box "), "en").text
        );
        let slot = html.replace("class=\"ads ", "data-ad-slot='offer' class=\"ads ");
        assert_eq!(parse(&slot, "en").text, story, "{layout}");
    }
}

#[test]
fn web_forms_postback_wraps_visible_prose() {
    let html = r#"<form method="post"><input type="hidden" name="__VIEWSTATE">
        <div><p>Heavy rain flooded the roads across the city.</p>
        <label for="join">Subscribe to receive the latest news.</label>
        <p hidden>The river was much higher last month.</p>
        <p>Crews will reopen the bridge on Monday.</p></div>
        <footer><p>Sign up for the latest local news.</p></footer></form>"#;
    assert_eq!(
        parse(html, "en").text,
        "Heavy rain flooded the roads across the city.\n\nCrews will reopen the bridge on Monday."
    );
    assert!(parse(&html.replace("__VIEWSTATE", "csrf"), "en")
        .text
        .is_empty());
}

#[test]
fn page_layout_classes_can_describe_widgets_elsewhere() {
    let story = "The rail line will reopen in the spring.";
    for layout in [
        "has-vertical-ads",
        "has-share-float-in",
        "non-ad-column-l",
        "layout-footer-gap",
        "[--gap:var(--footer-ad-height)]",
        "ad-layout",
        "main-body-ad-wrapper",
        "content--inline-ads",
        "main-and-footer-wrapper",
    ] {
        let html = format!(
            r#"<div class="{layout}"><main><h1>Rail service resumes</h1>
            <div class="inline-ads"><p>Get your tickets for the concert today.</p></div>
            <p>{story}</p></main></div>"#
        );
        let body = parse(&html, "en").text;
        assert!(body.ends_with(story));
        assert_eq!(
            body,
            parse(&html.replace("class=\"inline-ads\"", "class=\"box\""), "en").text
        );
        let slot = html.replace(
            "class=\"inline-ads\"",
            "class=\"inline-ads\" data-ad-slot='inside'",
        );
        assert_eq!(parse(&slot, "en").text, story, "{layout}");
        assert!(
            parse(&html.replace("<div class", "<div hidden class"), "en")
                .text
                .is_empty()
        );
        assert!(
            parse(&html.replace(layout, &format!("promo {layout}")), "en")
                .text
                .is_empty()
        );
    }
    for label in ["ad-layout", "main-body-ad-wrapper", "slot--inline-ads"] {
        let html = format!(r#"<div class="{label}"><p>{story}</p></div>"#);
        assert_eq!(parse(&html, "en").text, story, "{label}");
        assert!(
            parse(&html.replace("<div ", "<div data-ad-slot='slot' "), "en")
                .text
                .is_empty()
        );
    }
    for widget in ["footer-wrapper", "promo-has-vertical-ads"] {
        let html = format!(r#"<div class="{widget}"><p>{story}</p></div>"#);
        assert!(parse(&html, "en").text.is_empty(), "{widget}");
    }
}

#[test]
fn menu_visibility_flag_repeated_from_body_is_page_layout() {
    let story = "The city has planted a hundred trees along the river.";
    let html = format!(
        r#"<body class="hidden_main_menu">
        <section class="hidden_main_menu with_ad">
          <div class="main_menu"><p>Visit the store for special offers today.</p></div>
          <div class="article_body"><p>{story}</p></div>
        </section></body>"#
    );
    assert_eq!(parse(&html, "en").text, story);
    for menu in [
        html.replace("body class", "body data-class"),
        html.replace("with_ad", "promo"),
        html.replace("<section", "<section hidden"),
        html.replace("section", "nav"),
    ] {
        assert_eq!(parse(&menu, "en").text, "");
    }
}

#[test]
fn aspnet_hidden_field_container_marks_a_page_postback() {
    let html = r#"<form method="POST">
        <div class="aspNetHidden">
            <input type="hidden" name="__EVENTTARGET">
            <input type="hidden" name="__VIEWSTATE">
        </div>
        <div><p>The first train left the new station at sunrise.</p>
        <p hidden>The operator withheld this draft.</p></div>
        </form>"#;
    assert_eq!(
        parse(html, "en").text,
        "The first train left the new station at sunrise."
    );
    for invalid in [
        html.replace("aspNetHidden", "signup"),
        html.replace("__VIEWSTATE", "csrf"),
        html.replace("POST", "GET"),
    ] {
        assert!(parse(&invalid, "en").text.is_empty());
    }
}
