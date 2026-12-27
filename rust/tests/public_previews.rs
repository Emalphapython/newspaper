use emalpha_newspaper::{parse, parse_with_url};

const LEAD: &str =
    "The new project will help residents in the community make payments at the local branch.";
const PITCH: &str = "Members of our club have access to a range of features including courses, special events and early access.";

#[test]
fn named_subheading_belongs_to_the_visible_preview() {
    let url = "https://news.example/banking";
    let title = "Bank announces branch expansion plan";
    let detail = "The bank expects to open 36 branches in small towns by the end of the year.";
    let page = format!(
        r#"<meta property="og:title" content="{title}"><meta property="og:url" content="{url}/">
        <link rel="canonical" href="{url}/">
        <body class="story premium"><main><header>
        <h1 itemprop="name">{title}</h1><h2 itemprop="name">{detail}</h2>
        </header><div><div><div><p id="first-element">{LEAD}</p>
        <div class="paywall" style="visibility:hidden"><p>{PITCH}</p></div>
        </div></div></div></main></body>"#
    );
    let result = |s: &str| parse_with_url(s, url, "en").text;
    assert_eq!(result(&page), format!("{detail}\n\n{LEAD}"));
    // Search metadata sometimes includes an extra company description.
    // Only a confirmed article opening may break the tie when the visible
    // and social headlines differ in whitespace.
    let alternate = "Bank, the rural lender, announces branch expansion plan";
    let with_opening = format!(
        r#"<title>{alternate} | Finance</title>
        <meta property="og:type" content="article">
        <meta property="og:description" content="{LEAD}">{page}"#
    );
    let variant = with_opening.replace(
        &format!("content=\"{title}\""),
        &format!("content=\"{}\"", title.replace(' ', "\u{3000}")),
    );
    let parsed = parse_with_url(&variant, url, "en");
    assert_eq!(parsed.title, title);
    assert_eq!(parsed.text, format!("{detail}\n\n{LEAD}"));
    for unrelated in [
        variant.replace("<header>", "<header data-story-url='/sports'>"),
        variant.replace("<h2 ", "<h2 data-article-url='/sports' "),
        variant.replace("<h2 ", "<h2 data-accessible='false' "),
        variant.replace("<h2 ", "<h2 style='content-visibility:hidden' "),
        variant.replace(
            &format!(">{title}</h1>"),
            &format!("><a href='/sports'>{title}</a></h1>"),
        ),
    ] {
        assert_ne!(unrelated, variant);
        assert!(!result(&unrelated).contains(detail), "{unrelated}");
    }
    for conflicting in [
        variant.replacen(LEAD, "Other topic", 1),
        variant.replace("content=\"article\"", "content=\"website\""),
        variant.replace("Bank\u{3000}announces", "Bank\u{3000}denies"),
    ] {
        assert_eq!(parse_with_url(&conflicting, url, "en").title, alternate);
        assert!(!result(&conflicting).contains(detail));
    }
    // Template whitespace is not a different story. Preserve exact
    // word boundaries, punctuation and case in ownership checks.
    for equivalent in [
        format!("{title} "),
        format!("\t{title}\n"),
        title.replace(' ', "\u{a0} \u{3000}"),
    ] {
        let changed = page.replacen(title, &equivalent, 1);
        assert_eq!(result(&changed), format!("{detail}\n\n{LEAD}"), "{changed}");
        assert!(!result(&changed.replace("<h2 ", "<h2 data-private='true' ")).contains(detail));
    }
    for different in [
        title.replace("branch expansion", "branchexpansion"),
        title.replace("branch expansion", "branch, expansion"),
        title.to_lowercase(),
    ] {
        assert!(!result(&page.replacen(title, &different, 1)).contains(detail));
    }
    let shallow = page
        .replace("<div><div><div>", "<div>")
        .replace("</div></div></div>", "</div>");
    assert_eq!(result(&shallow), format!("{detail}\n\n{LEAD}"));
    assert_eq!(
        result(&shallow.replace("<h2 ", "<h2 role='complementary' ")),
        LEAD
    );
    for other in [
        page.replace("<header>", "<header hidden>"),
        page.replace("<h2 ", "<h2 data-paid='true' "),
        page.replace("<h2 ", "<h2 class='related' "),
        page.replace("<h2 ", "<h2 role='complementary' "),
        page.replace("<h2 ", "<h2 data-ad-slot='x' "),
        page.replace("<h2 ", "<h2 class='sponsored' "),
        page.replace("<h2 ", "<h2 aria-hidden='true' "),
        page.replace("<h2 ", "<h2 style='display:none' "),
        page.replace("<h2 ", "<h2 data-access='premium' "),
        page.replace("<h2 ", "<h2 class='locked' "),
        page.replace("<h2 ", "<h2><a href='/other'>Other news</a></h2><h2 "),
        page.replace(
            "href=\"https://news.example/banking/",
            "href=\"https://news.example/other/",
        ),
        page.replace("<main>", "<main><h1>Other story</h1>"),
        page.replace("story premium", "story premium subscription-required"),
        page.replace(
            "</header>",
            "</header><div class='story-divider'><a href='/next'>Next article</a></div>",
        ),
        page.replace(
            "</header>",
            "</header><section class='related'>Related stories</section>",
        ),
        page.replace("<header>", "<article><header>")
            .replace("</header>", "</header></article><article>")
            .replace("</main>", "</article></main>"),
        page.replace("id=\"first-element\"", "class='excerpt'"),
        page.replace("<h1 itemprop=\"name\">", "<h1 itemprop=\"name\">Revised "),
    ] {
        let text = result(&other);
        assert!(
            !text.contains(detail) && !text.contains(PITCH),
            "{other} {text}"
        );
    }
}

#[test]
fn spaced_social_headline_cannot_displace_a_different_proven_owner() {
    let title = "Bank, the rural lender, announces branch expansion plan";
    let detail = "By July the lender will have opened its first six new offices in the south.";
    let closing = "The plan will add a hundred permanent jobs in the region over three years.";
    let head = format!(
        r#"<title>{title} | Finance</title>
        <meta property="og:title" content="Bank  announces  branch  expansion  plan">
        <meta property="og:type" content="article">
        <meta property="og:description" content="{LEAD}">
        <h1>Bank announces branch expansion plan</h1><p>{LEAD}</p>"#
    );
    let page = format!(
        r#"{head}<article-view title="{title}" :is-teaser-reading="true">
        <template v-slot:article-text="slotProps"><p>{detail}</p><p>{closing}</p></template></article-view>"#
    );
    let parsed = parse_with_url(&page, "https://news.example/banking", "en");
    assert_eq!(parsed.title, title);
    assert_eq!(parsed.text, format!("{LEAD}\n\n{detail}\n\n{closing}"));
}

#[test]
fn a_complementary_heading_can_contain_the_facts_of_a_report() {
    let facts = "The repairs were approved by a vote of four to three. The estimated cost is now twelve million dollars.";
    let html = format!(
        r#"<meta property="og:description" content="{facts}"><article>
        <h1>Bridge repairs approved</h1><h2 role="complementary">{facts}</h2></article>"#
    );
    assert_eq!(parse(&html, "en").text, facts);
}

#[test]
fn restricted_page_metadata_is_not_an_article_or_a_reason_to_stop_retries() {
    let url = "https://news.example/banking";
    let title = "Bank announces branch expansion plan";
    let html = format!(
        r#"<meta property="og:title" content="{title}"><meta property="og:url" content="{url}">
        <meta property="og:description" content="{LEAD}"><meta name="description" content="{LEAD}">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"{title}",
        "mainEntityOfPage":{{"@id":"{url}"}},"isAccessibleForFree":false,"description":"{LEAD}"}}</script>
        <article><h1>{title}</h1><div class="paywall" hidden><p>{PITCH}</p></div></article>"#
    );
    let article = parse_with_url(&html, url, "en");
    assert!(article.text.is_empty());
    assert_eq!(
        emalpha_newspaper::diagnose(&html, &article).status,
        "blocked"
    );
}

#[test]
fn prefer_visible_preview_to_matching_subscription_offer() {
    let page = format!(
        r#"<main><h1>Banking news</h1><article data-paid="true"><div class="news-paywall-preview"><p>{LEAD}</p></div><div class="news-paywall-wrap"><p>{PITCH}</p><p>{PITCH}</p></div></article></main>"#
    );
    assert_eq!(parse(&page, "en").text, LEAD);
    for attr in ["hidden", "aria-hidden='true'", "style='display:none'"] {
        assert!(!parse(
            &page.replace(
                "class=\"news-paywall-preview",
                &format!("{attr} class=\"news-paywall-preview")
            ),
            "en"
        )
        .text
        .contains(LEAD));
    }
}

#[test]
fn skip_detached_disclosure_card_for_locked_story() {
    let page = format!(
        r#"<main><h1>Banking news</h1><meta itemprop="isAccessibleForFree" content="false"><article><div class="paywalled-content no-paywall" itemprop="articleBody"><p>Private</p></div></article><div><h4 id="disclosure-title_box">{PITCH}</h4><p>{PITCH}</p><a href="/offers">Offer</a></div></main>"#
    );
    assert_eq!(parse(&page, "en").text, "");
    assert!(parse(&page.replace("false", "true"), "en")
        .text
        .contains(PITCH));
}
#[test]
fn metadata_confirmed_summary_in_caption_layout() {
    let page = format!(
        r#"<script type="application/ld+json">{{"isAccessibleForFree":false,"hasPart":{{"cssSelector":".paywall"}}}}</script><meta property="og:description" content="{LEAD}"><div class="c-detail head-and-caption"><div class="c-detail-head"><h1>Banking news</h1></div><div class="c-detail-body"><div class="summary"><p>{LEAD}</p></div><div hidden>Private story</div></div></div>"#
    );
    assert_eq!(parse(&page, "en").text, LEAD);
    assert_eq!(
        parse(&page.replacen(LEAD, "Another article", 1), "en").text,
        ""
    );
    assert_eq!(
        parse(&page.replace("<div class", "<div hidden class"), "en").text,
        ""
    );
}

#[test]
fn disclosure_link_cannot_discard_its_parent_story() {
    let page = r#"<main><h1>Markets Today</h1><meta itemprop="isAccessibleForFree" content="true"><article><p>The investment committee published its review of activity across the markets.</p><p>The institute expects this trend to continue throughout the coming year.</p><div class="paywalled-content" hidden></div><h4 id="disclosure-title_box">Disclosure</h4><a href="/disclosure">Legal</a></article></main>"#;
    let expected = "The investment committee published its review of activity across the markets.\n\nThe institute expects this trend to continue throughout the coming year.";
    assert_eq!(parse(page, "en").text, expected);
    assert_eq!(parse(&page.replace("true", "false"), "en").text, expected);
}

#[test]
fn disclosure_cannot_discard_a_nested_article() {
    let page = format!(
        r#"<main><meta itemprop="isAccessibleForFree" content="false"><div class="paywalled-content" hidden></div><div><h4 id="disclosure-title_box">Disclosure</h4><article><p>{LEAD}</p><p>{PITCH}</p></article><a href="/disclosure">Legal</a></div></main>"#
    );
    let text = parse(&page, "en").text;
    assert!(text.contains(LEAD) && text.contains(PITCH), "{text}");
}

#[test]
fn document_subscription_flag_does_not_discard_public_lead() {
    let page=format!("<html data-paywall='true'><body><article><p>{LEAD}</p><div data-paid='true'><p>{PITCH}</p></div></article></body></html>");
    assert_eq!(parse(&page, "en").text, LEAD);
}

#[test]
fn free_newsletter_must_own_the_visible_template() {
    let page = format!("<main><article class='hentry category-free-newsletter'><h1>Public budget</h1><div class='entry-content paid-content'><p>{LEAD}</p><p>{PITCH}</p></div></article></main>");
    assert_eq!(parse(&page, "en").text, format!("{LEAD}\n\n{PITCH}"));
    for blocked in [
        page.replace("category-free-newsletter", "category-newsletter"),
        page.replace("<article", "<article data-access='premium'"),
        page.replace("<div", "<div hidden"),
        page.replace("<div", "<div data-ad-slot='sponsor'"),
        page.replace("<div", "<div data-paid='true'"),
        page.replace("<div", "<div data-access='restricted'"),
        page.replace("<div", "<section><div")
            .replace("</div>", "</div></section>"),
    ] {
        assert!(!parse(&blocked, "en").text.contains(LEAD), "{blocked}");
    }
}

#[test]
fn newsletter_only_licenses_its_own_unmarked_editorial_blocks() {
    let offer = "<hr><p class='wp-block-paragraph'>Subscribe today for <a href='/subscriptions/'>unlimited access</a> at $25 a month.</p><hr>";
    let page = format!("<main><article class='hentry category-free-newsletter'><div class='entry-content paid-content'><p>{LEAD}</p>{offer}<p>{PITCH}</p></div></article></main>");
    assert_eq!(parse(&page, "en").text, format!("{LEAD}\n\n{PITCH}"));
    for attr in [
        "inert",
        "data-paid",
        "data-paid=' true '",
        "data-paywall-wrapper='true'",
        "aria-hidden='true'",
    ] {
        assert!(
            !parse(&page.replace("<div ", &format!("<div {attr} ")), "en")
                .text
                .contains(LEAD),
            "{attr}"
        );
    }
    for class in ["premium-content", "paywall", "subscriber-only", "sponsored"] {
        assert!(
            !parse(
                &page.replace("entry-content", &format!("{class} entry-content")),
                "en"
            )
            .text
            .contains(LEAD),
            "{class}"
        );
    }
    for wrapper in ["aside", "section class='recommendations'"] {
        let wrapped = page.replace("<article", &format!("<{wrapper}><article"));
        assert!(!parse(&wrapped, "en").text.contains(LEAD));
    }
}
