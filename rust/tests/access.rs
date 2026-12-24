use emalpha_newspaper::parse;

#[test]
fn access_denials_should_signal_a_retry() {
    for page in [
        "<title>Access Denied</title><h1>Access Denied</h1><p>You don't have permission to access this resource on this server.</p>",
        "<title>Attention Required! | Cloudflare</title><h1>Sorry, you have been blocked</h1><p>The website is using a security service to protect itself from online attacks.</p>",
    ] {
        assert_eq!(parse(page, "en").text, "");
    }
}

#[test]
fn access_denial_references_do_not_hide_articles() {
    let story = "You don't have permission to access this resource on this server.";
    for page in [
        format!("<title>Access Denied</title><article><p>{story}</p></article>"),
        format!("<title>New internet restrictions</title><script src='/cdn-cgi/challenge-platform/test'></script><p>{story}</p>"),
        "<title>Access Denied</title><p>Other news from the area appeared in the paper this morning.</p>".to_owned(),
    ] {
        assert!(!parse(&page, "en").text.is_empty());
    }
}

#[test]
fn consent_prompt_does_not_displace_the_visible_article() {
    let prompt = "<div class='prompt-to-accept'><div class='prompt-to-accept__buttons'><p>Read all the headlines and ten stories every month for an annual subscription.</p><p>You can change your cookie preferences at any time using the settings page.</p></div></div>";
    let lead = "The latest figures show a marked increase in industrial output.";
    for text in ["", lead] {
        let page =
            format!("{prompt}<div class='article-body rich-text news-txt'><p>{text}</p></div>");
        assert_eq!(parse(&page, "en").text, text);
    }
}
