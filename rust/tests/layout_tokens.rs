use emalpha_newspaper::parse;

#[test]
fn wordpress_taxonomy_is_distinct_from_reader_comments() {
    let story = "The local council discussed the proposal at its regular meeting.";
    for (tag, classes, body) in [
        (
            "section",
            "content-area category-comment",
            format!("<main class='site-main'><article><p>{story}</p></article></main>"),
        ),
        (
            "div",
            "type-post status-publish hentry tag-market-comment",
            format!("<p>{story}</p>"),
        ),
        (
            "div",
            "type-post status-publish hentry category-comment_politics",
            format!("<p>{story}</p>"),
        ),
    ] {
        let page = format!("<{tag} class='{classes}'>{body}<div class=comment-content><p>I wrote this comment yesterday.</p></div></{tag}>");
        assert_eq!(parse(&page, "en").text, story);
        for changed in [
            page.replace("class='", "class='comments "),
            page.replace("class='", "hidden class='"),
            page.replace("class='", "class='promo "),
        ] {
            assert!(parse(&changed, "en").text.is_empty());
        }
    }
    for class in [
        "category-comment",
        "tag-market-comment",
        "hentry category-comment",
        "hentry status-publish comment-content",
        "hentry status-publish category-comment-ad",
        "hentry status-publish category-promo-comment",
    ] {
        assert!(
            parse(&format!("<div class='{class}'><p>{story}</p></div>"), "en")
                .text
                .is_empty()
        );
    }
}

#[test]
fn layout_variables_do_not_name_the_block() {
    let story = "The station will reopen to the public in May.";
    for layout in [
        "lg:pt-[calc(var(--spacing)+var(--header-promo-height,0px))]",
        "pb-[var(--overlay-navigation-height,0)]",
        "[--col-caption-xl:7/-7]",
    ] {
        let page =
            format!("<div class='{layout}'><main><article><p>{story}</p></article></main></div>");
        assert_eq!(parse(&page, "en").text, story, "{layout}");
        for token in ["caption", "promo", "navigation", "footer", "comment"] {
            assert!(
                parse(&page.replace(layout, &format!("{layout} {token}")), "en")
                    .text
                    .is_empty()
            );
        }
    }
}

#[test]
fn navigation_modifiers_do_not_identify_the_menu_itself() {
    let story = "The library has opened a children's wing in the city centre.";
    for (class, inner) in [
        (
            "page with-navigation",
            format!("<article><p>{story}</p></article>"),
        ),
        ("et_pb_row et_pb_row--with-menu", format!("<p>{story}</p>")),
    ] {
        let page = format!("<div class='{class}'>{inner}<div class=menu><p>Stay in touch with our team.</p></div></div>");
        assert_eq!(parse(&page, "en").text, story);
        assert!(
            parse(&page.replace(class, &format!("newsletter {class}")), "en")
                .text
                .is_empty()
        );
    }
    for class in [
        "container group/header-newsletter",
        "with-navigation",
        "promo--with-menu",
        "newsletter--with-menu",
    ] {
        assert!(
            parse(&format!("<div class='{class}'><p>{story}</p></div>"), "en")
                .text
                .is_empty()
        );
    }
}
