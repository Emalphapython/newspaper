use emalpha_newspaper::parse_with_url;

const URL: &str = "https://example.org/ports/freight";
const TITLE: &str = "Port insurance premiums fall for the first time in four years";
const LEAD: &str = "Port insurance premiums fell for the first time in four years after the ministry approved a reduction of 26 percent on Tuesday.";
const TERMS: &str = "The new rates will apply to all commercial vessels that enter the gulf from the first week of July, the office said.";
const LIMIT: &str = "The decision does not cover the largest fuel carriers, which will continue to pay the previous rate until February.";

fn page(label: &str, extra: &str, start: &str) -> String {
    format!(
        r#"<title>{TITLE}</title><link rel="canonical" href="{URL}">
        <meta property="og:title" content="{TITLE}"><meta property="og:type" content="article">
        <meta property="og:description" content="{LEAD}"><main><article><h1>{TITLE}</h1>{start}<div class="{label}" {extra}>
        <p>{LEAD}</p><p>{TERMS}</p><p>{LIMIT}</p></div></article></main>"#
    )
}

#[test]
fn a_matching_summary_can_introduce_one_plain_report() {
    let summary = format!("<div><p>{LEAD}</p></div>");
    let expected = format!("{LEAD}\n\n{TERMS}\n\n{LIMIT}");
    for label in ["Related", "share", "menu", "Story-Highlights"] {
        let html = page(label, "", &summary);
        assert_eq!(parse_with_url(&html, URL, "en").text, expected, "{label}");
        let repeated = html.replace(
            &format!("<p>{TERMS}</p>"),
            &format!("<p>{}</p>", LEAD.replace("26 percent", "2.6 percent")),
        );
        assert_eq!(parse_with_url(&repeated, URL, "en").text, LEAD);
        for disputed in [
            html.replace(
                "</title>",
                "</title><meta name='isAccessibleForFree' content='false'>",
            ),
            html.replace("og:description", "unused"),
            html.replace(
                &summary,
                &format!("<div><p>{LEAD}</p><p>Withdrawn.</p></div>"),
            ),
            html.replace(&summary, &summary.replace("26 percent", "2.6 percent")),
            html.replace(
                &format!("<p>{TERMS}"),
                &format!("<p data-story-url='/earlier'>{TERMS}"),
            ),
            html.replace("</h1>", "</h1>Previous edition."),
            html.replace("<main>", "<meta name='access' content='private'><main>"),
        ] {
            let text = parse_with_url(&disputed, URL, "en").text;
            assert!(
                !text.contains(TERMS) && !text.contains(LIMIT),
                "{label} {text}"
            );
        }
    }
}

#[test]
fn case_does_not_change_ownership_of_a_public_report() {
    let expected = format!("{LEAD}\n\n{TERMS}\n\n{LIMIT}");
    for label in [
        "related",
        "Related",
        "SHARE",
        "Story-Highlights",
        "Story-NeWsLeTtEr",
        "SOCIAL",
    ] {
        let actual = parse_with_url(&page(label, "", ""), URL, "en");
        assert_eq!(actual.text, expected, "{label}");
    }
}

#[test]
fn generic_labels_need_the_same_evidence_as_compound_labels() {
    let expected = format!("{LEAD}\n\n{TERMS}\n\n{LIMIT}");
    for label in ["footer", "menu", "navigation", "newsletter", "byline"] {
        assert_eq!(
            parse_with_url(&page(label, "", ""), URL, "en").text,
            expected,
            "{label}"
        );
    }
}

#[test]
fn controls_and_other_articles_cannot_claim_a_matching_headline() {
    for label in [
        "Related",
        "SHARE",
        "Story-Highlights",
        "footer",
        "menu",
        "byline",
        "navigation",
        "newsletter",
    ] {
        for extra in [
            "data-article-url='/weather'",
            "hidden",
            "role='navigation'",
            "data-access='private'",
            "data-paid='true'",
        ] {
            let text = parse_with_url(&page(label, extra, ""), URL, "en").text;
            assert!(!text.contains(TERMS), "{label} {extra}: {text}");
        }
        let start = "<p>Officials denied the report of a reduction after the ministry found that the figures sent to the two insurers were incorrect.</p><p>The order was cancelled on Tuesday and the price of the insurance will stay the same throughout the year.</p>";
        let text = parse_with_url(&page(label, "", start), URL, "en").text;
        assert!(
            text.contains("cancelled") && !text.contains(TERMS),
            "{label}: {text}"
        );
    }
}

#[test]
fn the_first_published_correction_outranks_an_older_update() {
    let title = "Harbor tram service update";
    let previous = "Harbor tram service update. All trams will remain suspended until tomorrow, a spokesman said this morning.";
    let plan = "The city has arranged for a fleet of buses to run between the stations until the line reopens.";
    for label in [
        "Related",
        "related",
        "Share",
        "footer",
        "Menu",
        "Story-Highlights",
    ] {
        for news in [
            "Service resumed.",
            "The strike ended.",
            "Correction. Trams are running again.",
        ] {
            let html = format!(
                r#"<title>{title}</title><main><article><h1>{title}</h1>
                <p>{news}</p><div class="{label}"><p>{previous}</p><p>{plan}</p></div>
                </article></main>"#
            );
            let text = parse_with_url(&html, URL, "en").text;
            assert_eq!(text, news, "{label}");
        }
    }
}

#[test]
fn a_link_or_wrapper_does_not_make_a_correction_less_authoritative() {
    let title = "Port traffic update";
    let lead = "Officials lifted the closure.";
    let stale = "Port traffic update. All commercial traffic will be stopped for repairs until Friday morning, the port authority said on Tuesday.";
    let estimate =
        "The state estimates that the repairs will cost taxpayers about a million dollars.";
    for before in [
        "<div><p>Officials lifted the closure.</p></div>",
        "<p>Officials <a href='/statement'>lifted</a> the closure.</p>",
        "<section class='article-body'><p>Officials lifted the closure.</p></section>",
    ] {
        let html = format!(
            r#"<title>{title}</title><meta property="og:description" content="{lead}">
            <main><article><h1>{title}</h1>{before}
            <div class="Related"><p>{stale}</p><p>{estimate}</p></div></article></main>"#
        );
        assert_eq!(parse_with_url(&html, URL, "en").text, lead, "{before}");
    }
}

#[test]
fn conflicting_or_unpublished_sources_keep_retry_available() {
    let plain = page("Related", "", "");
    let paragraphs = format!("<p>{LEAD}</p><p>{TERMS}</p><p>{LIMIT}</p>");
    for context in [
        format!("<style>.Related p {{ display: none }}</style>{plain}"),
        plain.replace(&paragraphs, &format!("<del>{paragraphs}</del>")),
        plain.replace(
            &paragraphs,
            &format!(r#"<div data-article-url="/another">{paragraphs}</div>"#),
        ),
        plain.replace(
            &paragraphs,
            &format!(r#"<link itemprop="url" href="/another">{paragraphs}"#),
        ),
        plain.replace(
            &paragraphs,
            &format!(r#"<div itemprop="isRelatedTo">{paragraphs}</div>"#),
        ),
    ] {
        let result = parse_with_url(&context, URL, "en");
        assert!(result.text.is_empty(), "{}", result.text);
    }
}

#[test]
fn a_prior_edition_can_repeat_the_current_headline() {
    let news = "The order has been withdrawn, the ministry confirmed on Wednesday following a meeting with commercial insurers.";
    let effect = "As a result, insurance premiums will stay unchanged throughout the second half of the year.";
    for owner in ["", "data-article-url='/earlier'", "data-post-url='/older'"] {
        let html = format!(
            r#"<title>{TITLE}</title><main>
            <div class="SHARE"><article {owner}><h1>{TITLE}</h1>
                <p>{LEAD}</p><p>{TERMS}</p><p>{LIMIT}</p></article></div>
            <article itemscope itemtype="https://schema.org/NewsArticle" itemid="{URL}">
            <h1>{TITLE}</h1><div class="article-body"><p>{news}</p><p>{effect}</p></div>
            </article></main>"#
        );
        let text = parse_with_url(&html, URL, "en").text;
        assert_eq!(text, format!("{news}\n\n{effect}"));
    }
}

#[test]
fn an_unmarked_column_can_contain_the_current_decision() {
    let update = "The regulators cancelled the reduction after the insurers submitted revised cost estimates for this year.";
    let next =
        "The existing rates will remain in place until the committee has studied the revised data.";
    let pair = format!("<div>{update}</div><div>{next}</div>");
    let wrapped = format!("<div>{pair}</div>");
    let expected = format!("{update}\n\n{next}");
    for label in ["SHARE", "navigation", "Related", "Story-Highlights"] {
        let base = page(label, "", "").replace(
            &format!(r#"content="{LEAD}""#),
            &format!(r#"content="{update}""#),
        );
        for column in [&pair, &wrapped] {
            for html in [
                base.replace("</h1>", &format!("</h1>{column}")),
                base.replace("</article>", &format!("{column}</article>")),
            ] {
                assert_eq!(parse_with_url(&html, URL, "en").text, expected, "{html}");
            }
        }
    }

    let html = page("Related", "", "")
        .replacen(LEAD, update, 1)
        .replace("</article>", &format!("{pair}</article>"));
    for disputed in [
        html.replace("og:description", "unused"),
        html.replace(URL, "https://example.org/another"),
        html.replace(&format!("<div>{next}"), &format!("<div hidden>{next}")),
        html.replace(
            &format!("<div>{next}"),
            &format!("<div data-story-url='/earlier'>{next}"),
        ),
        html.replace(&format!("<div>{next}"), &format!("Withdrawn: <div>{next}")),
    ] {
        assert!(
            !parse_with_url(&disputed, URL, "en").text.contains(next),
            "{disputed}"
        );
    }
}

#[test]
fn a_short_correction_can_reverse_a_rate_decision() {
    for (language, title, correction, previous, reason) in [
        ("ko", "한국은행 기준금리 결정", "정정합니다. 동결입니다", "금융통화위원회는 오늘 회의를 열고 기준금리를 연 3.25%에서 3.50%로 인상하기로 했습니다.", "위원회는 최근 소비자 물가 상승세가 이어지는 가운데 가계 부채가 늘어나고 있어 이같이 결정했다고 밝혔습니다."),
        ("zh", "央行今天公布最新利率决定", "更正：维持不变", "委员会在今天的会议上决定将基准利率从3.25%上调至3.50%。", "委员会表示，由于近期消费者物价持续上涨，家庭债务不断增加，因此作出了上述决定。"),
    ] {
        for suffix in ["", "。"] {
            for tag in ["p", "div"] {
                let html = format!("<title>{title}</title><main><article><h1>{title}</h1><section><{tag}>{correction}{suffix}</{tag}></section><div class='Related'><p>{title}。{previous}</p><p>{reason}</p></div></article></main>");
                let text = parse_with_url(&html, URL, language).text;
                assert!(text.contains(correction) && !text.contains("3.50"), "{language} {tag} {suffix}: {text}");
            }
        }
    }
}

#[test]
fn an_attribution_in_a_wrapper_does_not_displace_a_declared_story() {
    let title = "Board revises bond coupon";
    let latest = "Board revises bond coupon to 2% after the annual meeting on Monday, replacing an earlier estimate of 9%.";
    let first = "The revised coupon will take effect in January and will apply to all the outstanding bonds.";
    let last = "The final rate is 2% and the board has withdrawn the preliminary figure reported last week.";
    for note in ["By Jane Smith", "25 Dec 2025", "The estimate was 9%."] {
        let html = format!("<title>{title}</title><article><h1>{title}</h1><div><div>{note}</div></div><div class='related'><div itemprop='articleBody'><p>{latest}</p><p>{first}</p><p>{last}</p></div></div></article>");
        assert_eq!(
            parse_with_url(&html, URL, "en").text,
            format!("{latest}\n\n{first}\n\n{last}"),
            "{note}"
        );
    }
}

#[test]
fn another_edition_or_an_unscored_qualification_must_not_be_lost() {
    let title = "Bond coupon update";
    let newer = "The current rate is 2%.";
    let draft = "The proposed coupon was 9%.";
    let first = format!("<title>{title}</title><article><h1>{title}</h1>");
    let panel = "<div class='related'><p>The background to the negotiations is in the last report.</p></div>";
    for page in [
        format!("{first}<div>{draft}</div>{panel}</article><article><h2>Correction</h2><p>{newer}</p></article>"),
        format!("{first}<div>Withdrawn</div><div>{draft}</div>{panel}<p>{newer}</p></article>"),
        format!("{first}Withdrawn: <div>{draft}</div>{panel}<p>{newer}</p></article>"),
    ] {
        let text = parse_with_url(&page, URL, "en").text;
        assert!(text.contains(newer) && !text.contains(draft),"{text}");
    }
    for hidden in [
        "opacity:0",
        "content-visibility:hidden",
        "font-size:0",
        "display:none",
    ] {
        let html = format!("<style>@media screen {{article > div:first-of-type {{{hidden}}}}}</style>{first}<div>{draft}</div>{panel}</article>");
        assert!(
            !parse_with_url(&html, URL, "en").text.contains(draft),
            "{hidden}"
        );
    }
}

#[test]
fn a_confirmed_opening_cannot_vouch_for_a_separately_addressed_story() {
    let stale = "Port insurance premiums will stay at their current level this year because insurers have appealed the order.";
    for label in ["share", "Related", "menu", "Story-Highlights"] {
        let html = page(label, "", "").replace(
            &format!("<p>{TERMS}</p><p>{LIMIT}</p>"),
            &format!("<div data-article-url='/earlier'><p>{stale}</p><p>{LIMIT}</p></div>"),
        );
        assert_eq!(parse_with_url(&html, URL, "en").text, LEAD, "{label}");
        for disputed in [
            html.replacen("<p>", "<p hidden>", 1),
            html.replace("<main>", "<main><del>")
                .replace("</main>", "</del></main>"),
            html.replace(
                "<div data-article-url=",
                &format!("<div data-story-url='{URL}' data-article-url="),
            ),
            html.replace(
                "<div data-article-url=",
                "<div data-post-url='/different' data-article-url=",
            ),
            html.replace("<main>", "<meta name='premium' content='true'><main>"),
            html.replace("og:description", "unused"),
            html.replace("<article>", "<article data-story-url='/other'>"),
            html.replace(
                "article\">",
                "article\"><meta name='access' content='private'>",
            ),
            html.replace("<main>", "<style>p {display:none}</style><main>"),
        ] {
            assert_eq!(
                parse_with_url(&disputed, URL, "en").text,
                "",
                "{label}: {disputed}"
            );
        }
    }
}

#[test]
fn a_nested_article_with_its_own_address_is_not_the_opening_story() {
    let title = "Le statut des examens de mars";
    let lead = "Les étudiants ont appris que tous les examens reportés auront finalement lieu dans le hall principal cet après-midi.";
    let prior = "Le proviseur a annoncé que les examens sont reportés sans préciser les dates des nouvelles épreuves.";
    let html = format!(
        r#"<title>{title}</title><meta property="og:url" content="{URL}"><meta property="og:type" content="article"><meta property="og:title" content="{title}"><meta property="og:description" content="{lead}"><main><article><h1>{title}</h1><section id="Related"><p>{lead}</p><article data-story-url="/earlier"><p>{prior}</p></article></section></article></main>"#
    );
    assert_eq!(parse_with_url(&html, URL, "fr").text, lead);
    for addr in ["/ports/freight/", "?view=old", "#copy"] {
        let same = html.replace("/earlier", addr);
        assert!(parse_with_url(&same, URL, "fr").text.is_empty());
    }
}

#[test]
fn an_article_body_name_does_not_mean_a_second_article() {
    let rows = format!("<p>{LEAD}</p><p>{TERMS}</p><p>{LIMIT}</p>");
    // The page title alone identifies this story. No summary is needed.
    for label in ["article-body", "article-content", "Article_Body"] {
        for items in ["", "itemprop='articleBody'"] {
            let html=format!("<title>{TITLE}</title><article><h1>{TITLE}</h1><div class='content-with-social'><section class='{label}' {items}>{rows}</section></div></article>");
            assert_eq!(
                parse_with_url(&html, URL, "en").text,
                format!("{LEAD}\n\n{TERMS}\n\n{LIMIT}"),
                "{label} {items}"
            );
        }
    }
}

#[test]
fn a_credit_is_evidence_only_for_what_it_actually_says() {
    for note in [
        "<p class='photo-credit'>Harbor Photos</p>",
        "<p class='byline'>By Sara Finch</p>",
        "<div class='author'>Ana Silva</div>",
        "<div class='date'>Wednesday, December 26, 2026</div>",
        "<div class='date'>2026-12-26</div>",
    ] {
        let text = parse_with_url(&page("share", "", note), URL, "en").text;
        assert!(
            text.contains(LEAD) && text.contains(TERMS) && text.contains(LIMIT),
            "{note} {text}"
        );
    }
    for label in ["byline", "date", "photo-credit"] {
        let note =
            format!("<p class='{label}'>Correction. The proposed reduction was cancelled.</p>");
        assert!(
            !parse_with_url(&page("share", "", &note), URL, "en")
                .text
                .contains(TERMS),
            "{label}"
        );
    }
}

#[test]
fn a_layout_change_cannot_introduce_another_rate() {
    let body = page("Related", "", "").replace("<article>", "<article data-article-id='100'>");
    for input in [
        body.replace("26 percent","2<span style='font-size:0'>6</span> percent"),
        body.replace("</div></article>", "<div data-article-id='101'><p>The final increase will be 26 percent, the company said on Tuesday.</p></div></div></article>").replace(LEAD, "The final increase in insurance premiums was cancelled after the audit and the policy will be reviewed."),
        body.replace("</div></article>", "<div style='height:0;overflow:hidden;'><p>The final increase will be 26 percent, the company said on Tuesday.</p></div></div></article>").replace(LEAD, "The final increase in insurance premiums was cancelled after the audit and the policy will be reviewed."),
    ] {
        let text = parse_with_url(&input,URL,"en").text;
        assert!(!text.contains("26 percent"),"{text}");
    }
}

#[test]
fn do_not_turn_a_hidden_digit_or_a_neighbouring_amount_into_a_new_fact() {
    let title = "Board approves new terms for rail employees";
    let lead = "Board approves new terms for rail employees after a vote on Friday that ended a long-running dispute.";
    let detail = "The contract includes a payment of 1% and a promise to keep all passenger services until next January.";
    let end = "The agreement ends a strike and services are now due to resume at noon on Monday, according to a statement.";
    let base = format!("<title>{title}</title><article data-article-id='110'><h1>{title}</h1><div class='Related'><p>{lead}</p><p>{detail}</p><p>{end}</p></div></article>");
    assert_eq!(
        parse_with_url(&base, URL, "en").text,
        format!("{lead}\n\n{detail}\n\n{end}")
    );
    for variant in [
        base.replace("1%","1<span style='font-size:0'>0</span>%"),
        base.replace("</div></article>", "<div data-article-id='202'><p>Instead of the previous rate, the new offer will raise salaries by 10% this year.</p></div></div></article>"),
        base.replace("</div></article>", "<div style='height:0;overflow:hidden;'><p>Instead of the previous rate, the new offer will raise salaries by 10% this year.</p></div></div></article>"),
    ] {
        assert!(!parse_with_url(&variant,URL,"en").text.contains("10%"));
    }
}

#[test]
fn a_style_name_alone_cannot_hide_a_corroborated_correction() {
    let title = "City hospital visiting hours";
    let update = "Decision reversed. Visits resume today.";
    let previous="The city hospital said that visits have been cancelled on all floors until the end of the month.";
    let second="The hospital planned to increase staffing this weekend and review the decision in the spring.";
    let template = format!(
        r#"<title>{title}</title><link rel="canonical" href="{URL}"><meta property="og:title" content="{title}"><meta property="og:type" content="article"><meta property="og:description" content="{update}"><main><article><h1>{title}</h1><div class="intro">{update}</div><div class="share"><p>{previous}</p><p>{second}</p></div></article></main>"#
    );
    for name in ["intro", "standfirst", "text-box", "update-line"] {
        let page = template.replace("class=\"intro\"", &format!("class='{name}'"));
        assert_eq!(parse_with_url(&page, URL, "en").text, update);
    }
    for blocked in [
        "hidden",
        "data-access='private'",
        "style='display:none'",
        "data-story-url='/old'",
        "class='archived'",
    ] {
        let page = template.replace("class=\"intro\"", blocked);
        assert!(
            !parse_with_url(&page, URL, "en").text.contains(update),
            "{blocked}"
        );
    }
}

#[test]
fn a_marked_stub_cannot_end_the_retry_or_override_a_declared_body() {
    let title = "City hospital visiting hours";
    let current =
        "The city hospital has reopened the north wing to visitors with immediate effect.";
    let second = "The hospital confirmed that it has withdrawn an earlier notice to the contrary.";
    let old = "The city hospital said that visits have been cancelled on all floors until the end of the month.";
    let html = |line: &str, attrs: &str| {
        format!(
            r#"<title>{title}</title><link rel="canonical" href="{URL}"><meta property="og:title" content="{title}"><meta property="og:type" content="article"><meta property="og:description" content="{line}"><main><article><h1>{title}</h1><div class="story-highlights" {attrs}><p>{current}</p><p>{second}</p></div><div class="intro">{line}</div></article></main>"#
        )
    };
    for stub in [
        "Read more.",
        "12:40 p.m.",
        "Full story below.",
        "Share this article.",
        "New.",
        "Read the full article.",
        "This is a developing story.",
    ] {
        let text = parse_with_url(&html(stub, ""), URL, "en").text;
        assert!(!text.contains(stub), "{text}");
    }
    let claim = html(old, "itemprop='articleBody'");
    let text = parse_with_url(&claim, URL, "en").text;
    assert_eq!(text, format!("{current}\n\n{second}"));
}

#[test]
fn a_parallel_column_cannot_replace_a_competing_figure() {
    let stale = "The borrowing rate was 7.25%.";
    let title = "Board corrects borrowing rate";
    let correction =
        "Board corrects borrowing rate to 4.25 percent after the original report was withdrawn.";
    let later =
        "The new terms will apply to customers from the first week of July, according to the bank.";
    let html = format!(
        r#"<title>{title}</title><link rel="canonical" href="{URL}"><meta property="og:title" content="{title}"><meta property="og:type" content="article"><meta property="og:description" content="{stale}"><main><article><h1>{title}</h1><div class="share"><p>{correction}</p><p>{later}</p></div><div>{stale}</div><div>It would have applied to every new loan.</div></article></main>"#
    );
    for rate in [
        "4.25 percent",
        "4.25 percent instead of 7.25 percent",
        "4 per cent",
        "4.25",
    ] {
        let page = html.replace("4.25 percent", rate);
        assert!(
            !parse_with_url(&page, URL, "en").text.contains("7.25%"),
            "{rate}"
        );
    }
}
