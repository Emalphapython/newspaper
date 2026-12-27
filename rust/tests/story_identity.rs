use emalpha_newspaper::{parse, parse_with_url};
const TITLE: &str = "Bank lowers its rates on Monday";
const A: &str = "The central bank has lowered its benchmark rate by half a point to three percent.";
const B: &str = "The change will take effect in the first quarter and affect all new loans.";
const DISTRACTOR: &str =
    "A much longer article about local baseball leads the rest of this week's news.";

#[test]
fn a_deck_and_photo_credit_do_not_displace_the_corroborated_nested_report() {
    let intro = "The new interest rate was announced after the central bank met in the capital.";
    let photo = "A photograph of the central bank's headquarters on the morning of the meeting.";
    let end = "Existing mortgages will keep their original rates until they are renewed next year.";
    let html = format!(
        r#"<title>{TITLE}</title><meta property="og:type" content="article"><meta property="og:title" content="{TITLE}">
        <meta property="og:url" content="https://example.org/bank">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"{TITLE}","articleBody":"{A} {B} {end}"}}</script>
        <main><article class="article-body"><div><h1>{TITLE}</h1><p>{intro}</p><figure><figcaption><p>{photo}</p></figcaption></figure></div>
        <article class="report"><p>{A}</p><p>{B}</p><h2>Existing mortgages</h2><p>{end}</p></article>
        </article><article><h2>Related</h2><p>{DISTRACTOR}</p></article></main>"#
    );
    let extract = |page: &str| parse_with_url(page, "https://example.org/bank", "en");
    let parsed = extract(&html);
    for fact in [A, B, end] {
        assert!(parsed.text.contains(fact), "{}", parsed.text);
    }
    assert!(!parsed.text.contains(DISTRACTOR));
    let footer = html.replace(
        "</article>\n        </article>",
        "</article><div><p>More topics</p></div></article>",
    );
    assert_ne!(html, footer);
    assert!(extract(&footer).text.contains(end));
    let cards = html
        .replace("<h2>Existing", "<aside><a href='/markets'><h3>Markets</h3></a></aside><h2>Existing")
        .replacen("</article>", "</article><div><p>Get the latest market alerts and the closing report. <a href='/signup'>Sign up here</a></p></div>", 1);
    assert!(extract(&cards).text.contains(end));
    for other in [
        html.replace("class=\"report\"", "data-page-url='/another'"),
        html.replace("class=\"report\"", "hidden"),
        html.replace("class=\"report\"", "data-status='draft'"),
        html.replace("class=\"report\">", "><h1>Another story</h1>"),
        html.replace(
            "class=\"report\">",
            "><h2><a href='/other'>Related news</a></h2>",
        ),
        html.replace(
            "\"headline\":",
            "\"url\":\"https://example.org/wrong\",\"headline\":",
        ),
        html.replace(
            "\"headline\":",
            "\"mainEntityOfPage\":{\"url\":\"https://example.org/other\"},\"headline\":",
        ),
        html.replace(
            &format!("<p>{B}</p>"),
            &format!("<p data-status='draft'>{B}</p>"),
        ),
        html.replace(
            &format!("<p>{B}</p>"),
            &format!("<p><span data-status='draft'>{B}</span></p>"),
        ),
        format!(
            r#"{html}<script type="application/ld+json">{{"@type":"NewsArticle","isDeleted":true}}</script>"#
        ),
        html.replace(&format!("{A} {B} {end}"), DISTRACTOR),
        html.replace(&format!("<p>{A}</p>"), &format!("<p>{DISTRACTOR}</p>")),
    ] {
        let text = extract(&other).text;
        assert!(!text.contains(end) && !text.contains(DISTRACTOR), "{text}");
    }
    let primary = "For the first time, inflation was below target during every month of the year.";
    let expanded = html.replace("<figure>", &format!("<p>{primary}</p><figure>"));
    assert!(extract(&expanded).text.contains(primary));
    for extra in [
        "<p>A court later blocked the plan.</p><p>Construction remains on hold.</p><p>The city will appeal on Monday.</p>",
        "<p>A court later blocked the plan. The <a href='/order'>judge</a> said the decision would remain in force for all projects.</p>",
    ] {
        for expanded in [
            html.replace("<figure>", &format!("{extra}<figure>")),
            html.replacen("</article>", &format!("</article>{extra}"), 1),
        ] {
            assert!(extract(&expanded).text.contains("A court later blocked the plan."));
        }
    }
    let short = html
        .replace(A, "Brief.")
        .replace(B, "Summary.")
        .replace(end, "More.");
    assert!(extract(&short).text.contains(intro));
}

fn page(lead: &str) -> String {
    format!(
        r#"<meta property="og:type" content="article"><meta property="og:title" content="{TITLE}"><main>{lead}<section><h1>A very long and entirely different story about baseball</h1><article>{}</article></section></main>"#,
        format!("<p>{DISTRACTOR}</p>").repeat(12)
    )
}
#[test]
fn metadata_picks_the_story_even_if_its_headline_is_outside_the_article() {
    let lead = format!(
        "<div><header><h1>{TITLE}</h1></header><article><p>{A}</p><p>{B}</p></article></div>"
    );
    let story = parse(&page(&lead), "en");
    assert_eq!(story.text, format!("{A}\n\n{B}"));
    assert_eq!(story.title, TITLE);
}
#[test]
fn disclosure_after_story_does_not_outscore_headline_and_body() {
    let lead = format!(
        "<article><header><h1>{TITLE}</h1></header><div><p>{A}</p><p>{B}</p></div></article>"
    );
    let html = page(&lead)
        .replace("<article><p>A much", "<div><p>A much")
        .replace("</article></section>", "</div></section>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}
#[test]
fn uncorroborated_teasers_and_hidden_headlines_do_not_override_scores() {
    for h in [
        format!("<h1 hidden>{TITLE}</h1>"),
        "<h1>Another story from earlier today</h1>".into(),
    ] {
        let teaser = format!("<article>{h}<p>{A}</p><p>{B}</p></article>");
        assert!(parse(&page(&teaser), "en").text.contains(DISTRACTOR));
    }
}
#[test]
fn one_heading_does_not_make_a_related_card_the_body() {
    let lead = format!("<div><h1>{TITLE}</h1><div class='article-body'>{}</div><article><h2>Sports</h2><p>{A}</p><p>{B}</p></article></div>",format!("<p>{DISTRACTOR}</p>").repeat(6));
    let html = page(&lead).split("<section>").next().unwrap().to_owned();
    assert!(parse(&html, "en").text.contains(DISTRACTOR));
}
#[test]
fn legal_notice_after_the_only_story_is_excluded() {
    let lead = format!("<article><h1>{TITLE}</h1><p>{A}</p><p>{B}</p></article>");
    let html = page(&lead)
        .replace(
            "<section><h1>A very long and entirely different story about baseball</h1><article>",
            "<section><div class='legal-content'>",
        )
        .replace("</article></section>", "</div></section>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

fn next_report() -> String {
    format!(
        "<article>{}</article>",
        format!("<p>{DISTRACTOR}</p>").repeat(10)
    )
}

#[test]
fn a_longer_unlabelled_story_must_not_take_the_page_headline() {
    let target =
        format!("<article><header><h1>{TITLE}</h1></header><p>{A}</p><p>{B}</p></article>");
    let other = next_report();
    for panels in [
        format!("{target}{other}"),
        format!("{other}{target}"),
        format!("<article><h1>{TITLE}</h1><p>{A}</p><p>{B}</p>{other}</article>"),
    ] {
        let story = parse(
            &format!("<title>{TITLE} | Journal</title><main>{panels}</main>"),
            "en",
        );
        assert_eq!(story.text, format!("{A}\n\n{B}"));
        assert_eq!(story.title, TITLE);
    }
}

const STORY_URL: &str = "https://daily.example/loans";

fn competing_posts(suffix: &str, address: &str, stamped: bool, reverse: bool) -> String {
    let time = if stamped {
        "<time datetime='2026-11-30'>Today</time>"
    } else {
        ""
    };
    let head = format!(
        "<title>{TITLE}{suffix}</title><meta property='og:title' content='{TITLE}{suffix}'>
         <meta property='og:site_name' content='Daily Journal'>
         <meta property='og:url' content='{address}'><link rel='canonical' href='{address}'>"
    );
    let target =
        format!("<article><header><h1>{TITLE}</h1>{time}</header><p>{A}</p><p>{B}</p></article>");
    let sport = next_report().replace(
        "<article>",
        &format!("<article><h2><a href='/sports'>Team secures new contract</a></h2>{time}"),
    );
    let more = format!("<article><h2><a href='/weather'>Rain ahead</a></h2>{time}<p>Rain is forecast.</p></article>");
    if reverse {
        format!("{head}<main>{sport}{target}{more}</main>")
    } else {
        format!("{head}<main>{target}{more}{sport}</main>")
    }
}

#[test]
fn timestamps_on_separate_posts_are_not_live_updates() {
    for reverse in [false, true] {
        let html = competing_posts("", STORY_URL, true, reverse);
        assert_eq!(
            parse_with_url(&html, STORY_URL, "en").text,
            format!("{A}\n\n{B}")
        );
    }
}

#[test]
fn a_publishers_internal_id_does_not_cancel_an_exact_headline() {
    for timed in [false, true] {
        let page = competing_posts("", STORY_URL, timed, false);
        for attr in ["data-article-id", "data-story-id", "data-post-id"] {
            let html = page.replacen("<article>", &format!("<article {attr}='123'>"), 1);
            assert_eq!(
                parse_with_url(&html, STORY_URL, "en").text,
                format!("{A}\n\n{B}"),
                "{attr}, timed={timed}"
            );
            for conflict in [
                "data-page-url='/sports'",
                "data-private='true'",
                "data-reply-id='44'",
                "class='related'",
            ] {
                let foreign = html.replacen("<article ", &format!("<article {conflict} "), 1);
                assert!(
                    parse_with_url(&foreign, STORY_URL, "en")
                        .text
                        .contains(DISTRACTOR),
                    "{attr} {conflict}"
                );
            }
        }
    }
}

#[test]
fn conflicting_date_does_not_transfer_the_headline_to_a_sibling() {
    let page = competing_posts(" - Daily Journal", STORY_URL, true, false).replacen(
        "datetime='2026-11-30'",
        "datetime='2024-01-12'",
        1,
    );
    let html = format!(
        "<meta property='article:published_time' content='2026-11-30'>
         <meta property='og:description' content='{A}'>{page}"
    );
    let story = parse_with_url(&html, STORY_URL, "en");
    assert_eq!(story.title, TITLE);
    assert_eq!(story.text, format!("{A}\n\n{B}"));
}

#[test]
fn publisher_brand_and_permalink_slash_preserve_the_article_owner() {
    let slash = format!("{STORY_URL}/");
    for (suffix, address, request, timed) in [
        (" - Daily Journal", STORY_URL, STORY_URL, false),
        ("", slash.as_str(), STORY_URL, false),
        (" - Daily Journal", slash.as_str(), STORY_URL, true),
        (" - Daily Journal", STORY_URL, slash.as_str(), true),
    ] {
        for reverse in [false, true] {
            let html = competing_posts(suffix, address, timed, reverse);
            let article = parse_with_url(&html, request, "en");
            assert_eq!(article.text, format!("{A}\n\n{B}"), "{address} {suffix}");
            assert_eq!(article.title, TITLE);
        }
    }
}

#[test]
fn a_brand_cannot_hide_a_conflicting_headline_or_a_different_address() {
    let html = competing_posts(" - Daily Journal", STORY_URL, true, false);
    for page in [
        html.replace("content='Daily Journal'", "content='Another Journal'"),
        html.replace(" - Daily Journal", " - policy outlook"),
        html.replace("href='https://daily.example/loans'", "href='/markets'"),
        html.replace(STORY_URL, "https://other.example/loans/"),
        html.replace(STORY_URL, "https://daily.example/loans/?issue=2"),
        html.replace(
            "<article><header>",
            "<article data-page-url='/other'><header>",
        ),
        html.replace("<article><header>", "<article class='related'><header>"),
        html.replace("<h1>", "<h1><a href='/other'>")
            .replace("</h1>", "</a></h1>"),
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("<main>", &format!("<main><h1>{TITLE}</h1>")),
    ] {
        assert!(
            parse_with_url(&page, STORY_URL, "en")
                .text
                .contains(DISTRACTOR),
            "{page}"
        );
    }
    let query = format!("{STORY_URL}?next=home");
    let page = competing_posts(" - Daily Journal", &format!("{query}/"), true, false);
    assert!(parse_with_url(&page, &query, "en")
        .text
        .contains(DISTRACTOR));
}

#[test]
fn the_headline_must_introduce_this_body() {
    let page = competing_posts(" - Daily Journal", STORY_URL, true, true);
    let foreign = "<h2><a href='/other'>Other coverage</a></h2>";
    for html in [
        page.replace("</header>", &format!("</header>{foreign}")),
        page.replace(&format!("<h1>{TITLE}</h1>"), "").replace(
            &format!("<p>{B}</p>"),
            &format!("<p>{B}</p><h1>{TITLE}</h1>"),
        ),
        page.replace("<h1>", "<figcaption><h1>")
            .replace("</h1>", "</h1></figcaption>"),
        page.replace("<h1>", "<section class='author-bio'><h1>")
            .replace("</h1>", "</h1></section>"),
        page.replace(&format!("<p>{B}</p>"), &format!("<p><img src='a'>{B}</p>")),
        page.replace("href='/sports'", "href='/loans'"),
        format!("<meta property='og:description' content=\"{DISTRACTOR}\">{page}"),
    ] {
        assert!(
            parse_with_url(&html, STORY_URL, "en")
                .text
                .contains(DISTRACTOR),
            "{html}"
        );
    }
}

#[test]
fn a_permalink_on_the_headline_or_sidebar_does_not_change_the_owner() {
    let page = competing_posts(" - Daily Journal", STORY_URL, true, false);
    for html in [
        page.replace("<h1>", "<h1><a href='/loans'>").replace("</h1>", "</a></h1>"),
        format!("{page}<aside><article><h2><a href='{STORY_URL}'>{TITLE}</a></h2><p>{A}</p></article></aside>"),
    ] {
        assert_eq!(parse_with_url(&html, STORY_URL, "en").text,format!("{A}\n\n{B}"));
    }
}

#[test]
fn page_identity_is_independent_of_language_and_paragraph_count() {
    let title = "Banco central anuncia nova taxa de juros";
    let a =
        "O banco central decidiu reduzir a taxa de juros para três por cento nesta segunda-feira.";
    let b = "A mudança deve entrar em vigor no primeiro trimestre e valer para todos os novos empréstimos.";
    let other = "<p>O time de futebol venceu o campeonato nacional e foi recebido pela torcida na capital.</p>".repeat(15);
    let html = format!("<title>{title}</title><article>{other}</article><article><h1>{title}</h1><p>{a}</p><p>{b}</p></article>");
    assert_eq!(parse(&html, "pt").text, format!("{a}\n\n{b}"));

    let title = "日本銀行が追加利下げを正式発表";
    let a = "日本銀行は金融政策決定会合で政策金利を一段と引き下げることを決め、月曜日に公表した。";
    let b = "新しい金利は来年四月から適用されるため、家計や中小企業の借入費用が下がる見通しだ。";
    let other = "<p>東京で開催された野球大会では昨年優勝したチームが準決勝で敗れ、大勢のファンを驚かせた。</p>".repeat(8);
    let html = format!("<title>{title}</title><article><h1>{title}</h1><p>{a}</p><p>{b}</p></article><article>{other}</article>");
    assert_eq!(parse(&html, "ja").text, format!("{a}\n\n{b}"));
}

#[test]
fn a_standalone_page_heading_needs_evidence_from_the_following_article() {
    let target = format!("<article><p>{A}</p><p>{B}</p></article>");
    let other = next_report();
    let page = format!("<title>{TITLE}</title><h1>{TITLE}</h1>{target}{other}");
    let matched = format!("<meta property='og:description' content='{A}'>{page}");
    assert_eq!(parse(&matched, "en").text, format!("{A}\n\n{B}"));
    for ambiguous in [
        page,
        matched.replace("content='The central", "content='A different central"),
        matched.replace("</h1>", "</h1><section>Other news</section>"),
        matched.replace("<article>", "<article><h2>Another story</h2>"),
    ] {
        assert!(parse(&ambiguous, "en").text.contains(DISTRACTOR));
    }
}

#[test]
fn a_conflicting_article_address_or_social_title_cannot_promote_a_teaser() {
    let url = "https://example.org/daily";
    let other = next_report();
    let page = format!(
        "<title>{TITLE}</title><article><h1>{TITLE}</h1><p>{A}</p><p>{B}</p></article>{other}"
    );
    for html in [
        page.replacen("<article>", "<article itemid='https://example.org/other'>", 1),
        format!("<link rel='canonical' href='https://example.org/other'>{page}"),
        format!("<meta property='og:title' content='{TITLE}'><meta name='og:title' content='Other story'>{page}"),
        format!("<meta property='og:title' content='{TITLE}'><meta property='og:title' content='Other story'>{page}"),
    ] {
        let result = emalpha_newspaper::parse_with_url(&html, url, "en");
        assert!(result.text.contains(DISTRACTOR), "{html}");
    }
}

#[test]
fn weak_or_conflicting_identity_preserves_the_full_story() {
    let other = next_report();
    for (meta, heading, body, peer) in [
        (
            "",
            format!("<h1 hidden>{TITLE}</h1>"),
            format!("<p>{A}</p><p>{B}</p>"),
            other.clone(),
        ),
        (
            "",
            format!("<h1><a href='/other'>{TITLE}</a></h1>"),
            format!("<p>{A}</p><p>{B}</p>"),
            other.clone(),
        ),
        (
            "",
            format!("<h1>{TITLE}</h1>"),
            format!("<p>{A}</p>"),
            other.clone(),
        ),
        (
            "",
            format!("<h1>{TITLE}</h1>"),
            format!("<p>{A}</p><p>{A}</p>"),
            other.clone(),
        ),
        (
            "<meta property='og:title' content='Another announcement today'>",
            format!("<h1>{TITLE}</h1>"),
            format!("<p>{A}</p><p>{B}</p>"),
            other.clone(),
        ),
        (
            "",
            format!("<h1>{TITLE}</h1>"),
            format!("<p>{A}</p><p>{B}</p>"),
            other.replace("<article>", &format!("<article><h1>{TITLE}</h1>")),
        ),
        (
            "",
            format!("<h1>{TITLE}</h1>"),
            format!("<p>{A}</p><p>{B}</p>"),
            other.replace("<article>", &format!("<article><p>{A}</p><p>{B}</p>")),
        ),
    ] {
        let html = format!("<title>{TITLE}</title>{meta}<article>{heading}{body}</article>{peer}");
        assert!(parse(&html, "en").text.contains(DISTRACTOR), "{html}");
    }
}
