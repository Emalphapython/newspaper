use emalpha_newspaper::parse;
const STORY: &str = "The council has agreed to hold a vote in the coming week on a plan to restore the bridge. The area has been closed to traffic for most of the year.";
const LEAD: &str = "Officials expect the first cars to cross the bridge in the spring after two years of construction.";

#[test]
fn summary_before_body() {
    let html = format!("<div><div class='article-header-summary'><p>{LEAD}</p></div><div id='article-body'><h2>Overview</h2><h3>Upcoming vote</h3><p>{STORY}</p><p>{STORY} Details.</p></div></div>");
    assert!(parse(&html, "en")
        .text
        .starts_with(&format!("{LEAD}\n\nOverview\n\nUpcoming vote\n\n{STORY}")));
}

#[test]
fn alternative_headline() {
    let html = format!("<main><div class='mc-article-header'><div><h1>Bridge plans</h1><div><h2 itemprop='alternativeHeadline'>{LEAD}</h2></div></div></div><article><p>{STORY}</p><p>{STORY} Details.</p></article></main>");
    assert!(parse(&html, "en").text.starts_with(LEAD));
}

#[test]
fn short_identification() {
    let caption = "JOHN SMITH, CEO OF BRIDGE WORKS.";
    let html = format!("<article><p>{STORY}</p><figure><picture><img alt='{caption}'></picture><div style='display:none'></div><figcaption class='story__caption'><div>{caption}</div></figcaption></figure><p>{LEAD}</p></article>");
    assert!(parse(&html, "en").text.contains(caption));
    assert!(!parse(&html.replace("alt='JOHN", "alt='OTHER"), "en")
        .text
        .contains(caption));
}

#[test]
fn caption_before_intro() {
    let caption = "A temporary road was opened to local residents in the summer.";
    let html = format!("<article><header><div><div><div><picture><img alt='{caption}'></picture></div></div><div><span>{caption}</span><small>Credit</small></div><p class='p1-intro'>{LEAD}</p></div></header><div><p>{STORY}</p><p>{STORY} Details.</p></div></article>");
    assert!(parse(&html, "en").text.contains(caption));
    assert!(!parse(&html.replace("alt='A", "alt='Other"), "en")
        .text
        .contains(caption));
}

#[test]
fn consecutive_public_blocks() {
    let html = format!("<article><div class='no-paywall'>
        <div data-block-type='unstyled'><p>{STORY}</p></div>
        <div data-block-type='unstyled'><p>{LEAD}</p></div>
        <div class='wall protected-content'><div data-block-type='unstyled'><p>Restricted. {STORY}</p></div></div>
        </div></article>");
    assert_eq!(parse(&html, "en").text, format!("{STORY}\n\n{LEAD}"));
}

#[test]
fn explicit_free_part_must_identify_the_whole_article_region() {
    let html = format!(
        r#"<article><span hidden itemscope itemprop="hasPart" itemtype="http://schema.org/WebPageElement"><meta itemprop="isAccessibleForFree" content="true"><meta itemprop="cssSelector" content=".no-paywall"></span>
        <meta itemprop="articleBody" content="{LEAD} {STORY}">
        <div class="no-paywall"><div data-block-type="unstyled"><p>{LEAD}</p></div>
        <div class="wall protected-content"><div class="cropped-block"><div data-block-type="unstyled"><p>{STORY}</p></div></div></div></div></article>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{STORY}"));
    for bad in [
        format!("<meta name='access' content='paid'>{html}"),
        format!("<main data-access='paid'>{html}</main>"),
        format!(r#"<script type="application/ld+json">{{"isAccessibleForFree":false}}</script>{html}"#),
        html.replace(&format!("{LEAD} {STORY}"), LEAD),
        html.replace("true","false"),
        html.replace(".no-paywall",".other"),
        html.replace("<article>","<article data-access='paid'>"),
        html.replace("<article>","<article><meta itemprop='isAccessibleForFree' content='false'>"),
        html.replace("class=\"wall","hidden class=\"wall"),
        html.replace("hasPart","other"),
        html.replace("</span>","</span><span itemprop='hasPart'><meta itemprop='isAccessibleForFree' content='false'></span>"),
        html.replace("<div class=\"cropped-block\">","<div class=\"cropped-block\" data-access='premium'>"),
        html.replace("<article>", "<article data-paid='true'>"),
        html.replace("cropped-block", "restricted"),
    ] {
        assert!(!parse(&bad,"en").text.contains(STORY));
    }
}

#[test]
fn public_interview_keeps_line_breaks_and_checks_the_entire_answer() {
    let question = "When will the bridge reopen?";
    let html = format!(
        r#"<article><span itemprop="hasPart" itemtype="https://schema.org/WebPageElement"><meta itemprop="isAccessibleForFree" content="true"><meta itemprop="cssSelector" content=".no-paywall"></span>
        <meta itemprop="articleBody" content="{LEAD} {question} {STORY}">
        <div class="no-paywall"><div data-block-type="unstyled"><p>{LEAD}</p></div>
        <div class="wall protected-content"><div class="cropped-block"><div data-block-type="unstyled"><p><strong>{question}</strong><br>{STORY}</p></div></div></div></div></article>"#
    );
    for doc in [
        html.clone(),
        html.replace("</strong><br>", "<br></strong>"),
        html.replace("<br>The council", "<br><br>The coun<em>cil</em>"),
        html.replace("? The council", "?The council"),
    ] {
        let text = parse(&doc, "en").text;
        assert!(text.contains(question) && text.contains(STORY), "{text}");
    }
    for doc in [
        html.replace("<br>", ""),
        html.replace("<br>The council", "<br>The municipality"),
        html.replace("cropped-block", "premium"),
        html.replace("content=\"true\"", "content=\"false\""),
    ] {
        assert!(!parse(&doc, "en").text.contains(question));
    }
    let other =
        "Westbrook has overturned the decision to build a supermarket in the park next year.";
    for extra in [other.to_string(), format!("<p>{other}</p>")] {
        let doc = html.replace("</p></div></div>", &format!("</p></div>{extra}</div>"));
        let text = parse(&doc, "en").text;
        assert!(text.contains(STORY) && !text.contains(other), "{text}");
    }
}
