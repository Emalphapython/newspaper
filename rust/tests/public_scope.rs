use emalpha_newspaper::parse;
const BODY: &str = "The minister announced a new plan for building the school and a replacement hospital on the same campus.";
const END: &str = "The budget committee will discuss the proposed improvements on Wednesday before holding a public vote.";
fn preserve(html: &str) {
    let text = parse(html, "en").text;
    assert!(text.contains(BODY) && text.contains(END), "{text}");
}
#[test]
fn hidden_alternate_panel_cannot_displace_a_report() {
    preserve(&format!(
        r#"<article><h1>School funding</h1><p>{BODY}</p><p>{END}</p></article>
      <div class="row" hidden><div class="col-lg-8"><h1>Other news</h1><div class="paywall" data-access="paid"></div></div></div>"#
    ));
}
#[test]
fn guest_teaser_does_not_replace_visible_paragraphs() {
    preserve(&format!(
        r#"<meta property="og:description" content="{BODY}…"><article><section><p>{BODY}…</p><div class="guestNotice"><a href="/user/login/">Login</a></div></section><p>{BODY}</p><p>{END}</p></article>"#
    ));
}
#[test]
fn subtitle_of_a_different_paid_article_cannot_replace_report() {
    preserve(&format!(
        r#"<meta property="og:description" content="Rail lines will reopen."><main>
      <h2 class="story__subtitle">Rail lines will reopen.</h2><article><p>{BODY}</p><p>{END}</p></article>
      <article><span hidden itemprop="hasPart"><meta itemprop="isAccessibleForFree" content="false"><meta itemprop="cssSelector" content=".paywalled-content"></span>
      <div class="paywalled-content">Restricted content is excluded</div></article></main>"#
    ));
}
#[test]
fn subscription_popup_is_not_a_report() {
    let html = format!(
        r#"<main><div class="paywalled-content">Restricted text here.</div></main>
      <div class="news-popup"><p>Subscribe for access to our coverage every day and support local journalism.</p><p>{END}</p></div>"#
    );
    assert!(parse(&html, "en").text.is_empty());
}

#[test]
fn free_article_can_share_the_subscription_layout() {
    let html = format!(
        r#"<script type="application/ld+json">{{"@graph":[{{"@type":"Article","isAccessibleForFree":true}}]}}</script>
        <article><div class="paywalled-content"><p>{BODY}</p><p>{END}</p></div></article>"#
    );
    preserve(&html);
    assert!(!parse(&html.replace("true", "false"), "en")
        .text
        .contains(BODY));
}

#[test]
fn public_excerpt_precedes_unrelated_text_on_a_restricted_story() {
    let html = format!(
        r#"<meta property="og:description" content="The city's budget passed.">
        <script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false,
        "hasPart":{{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".paywalled-content"}}}}</script>
        <div class="article-wrapper"><div class="article-header"><div class="article-excerpt">The city’s budget passed.</div></div>
        <div class="article-content"><div class="paywalled-content"><p>Private details.</p></div></div></div>
        <div class="single-author-profile"><p>The reporter has written for the paper for many years and has covered the region since the election.</p><p>{END}</p></div>"#
    );
    assert_eq!(parse(&html, "en").text, "The city’s budget passed.");
    let public = html.replace(
        "<div class=\"paywalled-content\">",
        &format!("<p>{BODY}</p><p>{END}</p><div class=\"paywalled-content\">"),
    );
    preserve(&public);
}
