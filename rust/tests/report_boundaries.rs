use emalpha_newspaper::parse;

const LEAD: &str = "The owners of the largest local mine filed for bankruptcy last year and the municipal authorities announced a sale.";
const VALUE: &str = "The property was valued at over thirty million dollars before the latest auction at the central market on Friday.";
const LATER: &str = "The new owners have promised to rebuild the site and reopen the mine once all remaining safety checks are completed.";

#[test]
fn a_long_policy_dialog_is_not_the_report() {
    let terms = "We will process your account information in the ways described in this document and under the terms of the agreement.";
    let policy = format!(
        "<div class='remodal legal' data-remodal-id='policy'><div>{}</div></div>",
        format!("<p>{terms}</p>").repeat(7)
    );
    let report = format!("<main class='remodal-bg'><div><p>{LEAD}</p><p>{VALUE}</p></div></main>");
    let expected = format!("{LEAD}\n\n{VALUE}");
    for html in [format!("{report}{policy}"), format!("{policy}{report}")] {
        assert_eq!(parse(&html, "en").text, expected);
    }
    assert!(parse(&policy, "en").text.is_empty());
    for layout in ["class='remodal'", "data-remodal-id='story'"] {
        let plain = format!("<div {layout}><p>{LEAD}</p><p>{VALUE}</p></div>");
        assert_eq!(parse(&plain, "en").text, expected);
    }
    let reader = format!("<div class='remodal is-opened' data-remodal-id='story' aria-hidden='false'><article itemprop='articleBody'><h1>Mine auction</h1><p>{LEAD}</p><p>{VALUE}</p></article></div>");
    assert_eq!(parse(&reader, "en").text, expected);
    for open in ["", "data-state='open'", "style='display:block'"] {
        let plain = format!("<div class='remodal' data-remodal-id='story' {open}><h1>Mine auction</h1><p>{LEAD}</p><p>{VALUE}</p></div>");
        assert_eq!(parse(&plain, "en").text, expected);
    }
}

#[test]
fn public_opening_precedes_the_selected_expanded_copy() {
    let lead = "工厂在经过两次拍卖之后终于有了新的买家，成交金额超过两千万元。";
    let value = "这家工厂去年进入破产清算程序，此次拍卖包含土地和用于生产的设备。据当地政府介绍，评估机构对这批资产的估值约为三千万元。";
    let last = "当地政府表示，新买家已经承诺在完成必要的检修之后恢复生产，并为当地居民提供就业机会。今后几年，厂区还将建设一座新的研究中心，并为当地学校提供教育资金。";
    let html = format!("<article><section class='article-content'><div class='display-content'><p>{lead}</p><p>{value}</p></div><div><a class='look-all' href='#'>展开剩余 64%</a></div><div class='hidden-content hide'><p>{last}</p><p>{last}</p></div></section></article>");
    let text = parse(&html, "zh").text;
    assert!(
        text.starts_with(lead) && text.contains(value) && text.ends_with(last),
        "{text}"
    );
    assert_eq!(text.matches(lead).count(), 1);
    assert!(!text.contains("64%"));
    let full_copy = html.replace(
        "hidden-content hide'>",
        &format!("hidden-content hide'><p>{lead}</p><p>{value}</p>"),
    );
    let full_text = parse(&full_copy, "zh").text;
    assert_eq!(full_text.matches(lead).count(), 1);
    assert_eq!(full_text.matches(value).count(), 1);
    assert!(full_text.ends_with(last));
    for flag in [
        "data-restricted='true'",
        "data-subscriber-only='true'",
        "data-is-paid='true'",
        "data-paywalled='true'",
        "class='subscription-required'",
        "class='restricted'",
        "class='article-lock'",
    ] {
        let gated = html.replacen("<p>", &format!("<p {flag}>"), 1);
        assert!(!parse(&gated, "zh").text.contains(lead), "{flag}");
    }
    let free = html.replacen("<p>", "<p data-paywalled='false' data-is-paid='0'>", 1);
    assert!(parse(&free, "zh").text.contains(lead));
    for other in [
        html.replace("look-all", "other-story"),
        html.replace("href='#'", "href='/another'"),
        html.replace("<a class", "<a disabled class"),
        html.replace("<a class", "<a aria-disabled='true' class"),
        html.replace("<a class", "<a data-href='/more' class"),
        html.replace(
            "<a class",
            "<a onclick=\"window.location='/another'\" class",
        ),
        html.replace(
            "class='display-content",
            "data-url='/first' class='display-content",
        )
        .replace(
            "class='hidden-content",
            "data-url='/second' class='hidden-content",
        ),
        html.replace("display-content", "display-content subscriber-only"),
        html.replacen("<p>", "<p class='locked'>", 1),
        html.replacen("<p>", "<p class='members-only'>", 1),
        html.replacen("<p>", "<p class='paywalled-content'>", 1),
        html.replacen("<p>", "<p data-access='subscription-only'>", 1),
        html.replacen(
            "<p>",
            "<p itemprop='isAccessibleForFree' content='false'>",
            1,
        ),
        html.replace("<div><a", "<div hidden><a"),
        html.replace("<div><a", "<div class='subscriber-only'><a"),
        html.replace("<div><a", "<div><h1>Other story</h1><a"),
        html.replace("<div><a", "<div><span role='heading'>Other</span><a"),
        html.replace("<a class", "<a data-target='#other' class")
            .replace("class='hidden-content", "id='tail' class='hidden-content"),
        html.replace("<article>", "<article class='premium'>"),
        html.replace("<a class", "<a aria-controls='other' class")
            .replace("class='hidden-content", "id='tail' class='hidden-content"),
        html.replace(
            "class='display-content",
            "itemid='/one' class='display-content",
        )
        .replace(
            "class='hidden-content",
            "itemid='/two' class='hidden-content",
        ),
        html.replace("<p>", "<h1>Other story</h1><p>"),
    ] {
        assert!(!parse(&other, "zh").text.contains(value));
    }
    let restricted = html.replace("hidden-content hide", "hidden-content subscriber-only");
    let text = parse(&restricted, "zh").text;
    assert!(text.contains(value) && !text.contains(last));
}

#[test]
fn completed_continuation_belongs_with_the_opening_in_its_slot() {
    let html = format!(
        r#"<body><!--$?--><template id="B:1"></template>
        <div hidden id="S:1"><article><section><div class="client-article-body"><p>{LEAD}</p><p>{VALUE}</p></div><template id="P:2"></template></section></article></div>
        <div hidden id="S:2"><div class="client-article-body client-article-body-continuation">{}</div></div>
        <script>$RS("S:2","P:2")</script><script>$RC("B:1","S:1")</script>"#,
        format!("<p>{LATER}</p>").repeat(5)
    );
    let text = parse(&html, "en").text;
    assert!(
        text.starts_with(LEAD) && text.contains(VALUE) && text.ends_with(LATER),
        "{text}"
    );
    let linked = html.replace("valued", "<a href='/source'>valued</a>");
    assert!(parse(&linked, "en").text.contains(VALUE));
    let copy = html.replace(
        "-continuation\">",
        &format!("-continuation\"><p>{LEAD}</p><p>{VALUE}</p>"),
    );
    assert_eq!(parse(&copy, "en").text.matches(LEAD).count(), 1);
    let larger_lead = html.replace(
        &format!("<p>{LEAD}</p>"),
        &format!("<p>{LEAD}</p>").repeat(8),
    );
    let text = parse(&larger_lead, "en").text;
    assert!(text.contains(LEAD) && text.ends_with(LATER));
    for restricted in [
        larger_lead.replace("<article>", "<article class='subscription-only'>"),
        larger_lead.replace("<article>", "<article data-paid='true'>"),
        larger_lead.replace("id=\"P:2\"", "id='P:2' data-paid='true'"),
        larger_lead.replace("id=\"P:2\"", "id='P:2' class='subscription-only'"),
        larger_lead.replace("id=\"P:2\"", "id='P:2' class='paid-content'"),
        larger_lead.replace(
            "-continuation\">",
            "-continuation second-article-body-continuation\">",
        ),
    ] {
        assert!(!parse(&restricted, "en").text.contains(LATER));
    }
    for invalid in [
        html.replace(r#"$RS("S:2","P:2")"#, ""),
        html.replace("id=\"P:2\"", "id='P:3'"),
        html.replace("id=\"S:2\"", "aria-hidden=true id='S:2'"),
        html.replace("<body>", "<body class='paywall'>"),
    ] {
        assert!(!parse(&invalid, "en").text.contains(LATER));
    }
    for other in [
        html.replace(
            "client-article-body-continuation",
            "other-body-continuation",
        ),
        html.replace("-continuation\">", "-continuation\"><h1>Other story</h1>"),
        html.replace(
            "class=\"client-article-body\"",
            "data-article-id='1' class=\"client-article-body\"",
        )
        .replace("-continuation\">", "-continuation\" data-article-id='2'>"),
        html.replacen("<p>", "<p data-access='paid'>", 1),
    ] {
        let text = parse(&other, "en").text;
        assert!(!(text.contains(LEAD) && text.contains(LATER)));
    }
    let unrelated = format!(
        r#"<article><section><div class="other-article-body"><p>{LEAD}</p><p>{VALUE}</p></div>
        <div id="S:3"><div class="other-article-body other-article-body-continuation">{}</div></div>
        <template id="P:4"></template></section></article>"#,
        format!("<p>{LATER}</p>").repeat(5)
    );
    let text = parse(&unrelated, "en").text;
    assert!(!(text.contains(LEAD) && text.contains(LATER)));
}
