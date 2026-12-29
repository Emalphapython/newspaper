use emalpha_newspaper::parse;

#[test]
fn viewport_height_reserving_space_for_an_ad_is_not_an_ad_slot() {
    let first =
        "El Consejo Regional aprobó la ordenanza que crea la comisión territorial de la región.";
    let last = "La comisión deberá presentar su informe antes del próximo año y publicarlo en el portal del Gobierno.";
    let full = format!("{first}\n\n{last}");
    for height in [
        "min-h-[calc(100dvh-var(--ad-anchor-h,0px))]",
        "md:min-h-[calc(100vh-var(--footer-height))]",
    ] {
        let page = format!(
            r#"<div class="flex {height} flex-col"><main><div role="tabpanel" data-state="active">
            <div class="story"><h1>Acuerdo regional</h1><p>{first}</p>
            <div class="ad-slot"><p>Contáctenos para anunciarse en esta página.</p></div>
            <p>{last}</p></div></div></main></div>"#
        );
        let slot = page.replace(
            "<div class=\"ad-slot\"",
            "<div data-ad-slot='inside' class=\"ad-slot\"",
        );
        assert_eq!(parse(&slot, "es").text, full);
        let visible = parse(&page, "es").text;
        assert!(visible.starts_with(first) && visible.ends_with(last));
        let secondary = parse(&page.replace(height, &format!("ad-slot {height}")), "es").text;
        if height.contains("footer") {
            assert!(secondary.is_empty());
        } else {
            assert_eq!(secondary, visible);
        }
        for bad in [
            page.replace(height, &format!("promo {height}")),
            page.replacen("<div ", "<div data-ad-slot='top' ", 1),
            page.replace(height, &format!("{height} related")),
            page.replace("class=\"flex ", "hidden class=\"flex "),
            page.replace("class=\"story\"", "class=\"story\" data-paid=\"true\""),
            page.replace("class=\"story\"", "class=\"story\" hidden"),
        ] {
            assert!(!parse(&bad, "es").text.contains(first), "{bad}");
        }
    }
}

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
