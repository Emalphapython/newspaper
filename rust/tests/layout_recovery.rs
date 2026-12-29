use emalpha_newspaper::parse;

const TITLE: &str = "Coastal railway approves funding for new mountain tunnel";
const LEAD: &str = "The coastal railway has approved funding for a new mountain tunnel after two years of consultations with engineers and local residents.";
const MIDDLE: &str = "The first contract covers a detailed survey of the valley, with a separate tender for the construction work scheduled in September.";
const END: &str = "A second track will open in the spring of 2032, cutting the journey between the two ports by almost forty minutes.";
const BRIEF: &str = "Read the latest updates from our transport desk.";
const OTHER: &str = "The coastal railway opened a different mountain tunnel last year after the council agreed to provide additional funding for the work.";

fn page(before: &str, attrs: &str, body: &str, after: &str) -> String {
    format!(
        "<title>{TITLE}</title><article><h1>{TITLE}</h1>{before}<div {attrs}>{body}</div>{after}</article>"
    )
}

fn report(lead: &str) -> String {
    format!("<p>{lead}</p><p>{MIDDLE}</p><p>{END}</p>")
}

#[test]
fn generic_layout_labels_do_not_discard_the_only_sustained_report() {
    let before = format!("<div><p>{BRIEF}</p></div>");
    let body = report(LEAD);
    let plain = parse(&page(&before, "", &body, ""), "en").text;
    assert!(plain.contains(LEAD) && plain.contains(END));
    for attrs in ["class='related'", "id='share'", "class='story-with-social'"] {
        let result = parse(&page(&before, attrs, &body, ""), "en").text;
        assert_eq!(result, plain, "{attrs}");
    }
}

#[test]
fn a_short_preview_can_precede_the_full_report() {
    let title = "Inversión privada en los puertos de la zona minera";
    let html = format!(
        "<title>{title}</title><article><h1>{title}</h1>
         <div><p>La inversión privada crecerá este año según el informe de la asociación.</p>
         <p>La previsión se publicó esta mañana durante una reunión de empresarios.</p>
         <p>Los detalles se encuentran en las tablas que acompañan el nuevo informe.</p></div>
         <section class='share'>
         <p>El informe prevé que la inversión privada en los puertos de la zona minera aumentará un 14% durante el próximo ejercicio.</p>
         <p>El crecimiento de las obras de construcción se desacelerará del 22,3% al 5,2% tras la entrega del primer muelle.</p>
         <p>La asociación confirmó que la ampliación del segundo muelle comenzará en agosto con fondos del nuevo contrato regional.</p>
         </section></article>"
    );
    let text = parse(&html, "es").text;
    assert!(
        text.contains("14%") && text.contains("22,3% al 5,2%"),
        "{text}"
    );
}

#[test]
fn long_same_topic_recommendations_cannot_take_over_an_existing_report() {
    let body = report(OTHER);
    let opening = format!("<p>{LEAD}</p>");
    let closing = "<p>The final cost of this project will be published when the engineering team completes its survey of the route early next year.</p>";
    for (before, after) in [
        (opening.clone(), closing),
        (format!("{opening}{closing}"), ""),
    ] {
        let text = parse(&page(&before, "class='related'", &body, after), "en").text;
        assert!(text.contains(LEAD) && text.contains("final cost"), "{text}");
        assert!(!text.contains(OTHER), "{text}");
    }
}

#[test]
fn a_panel_with_its_own_story_or_access_restriction_stays_excluded() {
    let body = report(OTHER);
    let before = format!("<p>{BRIEF}</p>");
    for (attrs, content) in [
        (
            "class='related'",
            format!("<h2><a href='/earlier'>Earlier coverage</a></h2>{body}"),
        ),
        ("class='related'", format!("<article>{body}</article>")),
        ("class='related-card'", body.clone()),
        ("class='share promo'", body.clone()),
        ("class='related' hidden", body.clone()),
        ("class='share' data-access='paid'", body.clone()),
    ] {
        let text = parse(&page(&before, attrs, &content, ""), "en").text;
        assert!(!text.contains(OTHER), "{attrs} {text}");
    }
}

#[test]
fn long_unrelated_prose_under_a_generic_label_is_insufficient() {
    let body = report("The regional council agreed to increase library staffing after a detailed review of access to public services across the county.");
    let text = parse(&page("", "class='related'", &body, ""), "en").text;
    assert!(!text.contains("library staffing"), "{text}");
}

#[test]
fn an_unspaced_headline_can_be_confirmed_after_an_introductory_paragraph() {
    let title = "新幹線の延伸計画";
    let html = format!(
        "<title>{title}</title><article><h1>{title}</h1>
         <div class='related'>
         <p>政府は本日の閣議で来年度の予算案を決定し、午後の記者会見で主な事業の費用と今後の予定を明らかにしました。</p>
         <p>新幹線の延伸計画では、現在の終点から北部の港まで新たに二つの駅を建設する方針が示されました。</p>
         <p>地元の自治体は新しい駅の周辺を整備するとともに、駅と病院を結ぶ路線バスを開設する予定です。</p>
         </div></article>"
    );
    let text = parse(&html, "ja").text;
    assert!(
        text.contains("二つの駅") && text.contains("路線バス"),
        "{text}"
    );
}

#[test]
fn page_layout_labels_do_not_hide_a_matching_article() {
    let story = format!(
        "<article><header><h1>{TITLE}</h1></header><div itemprop='articleBody'>{}</div></article>",
        report(LEAD)
    );
    let features = [
        ("div", "sticky-footer__wrapper"),
        ("main", "template-with-related"),
        ("section", "background-share-card"),
        ("section", "social_grid"),
        ("div", "navigation-frame"),
        ("div", "page-newsletter"),
    ];
    for (tag, label) in features {
        let html = format!("<title>{TITLE} | News</title><meta property='og:title' content='{TITLE}'><{tag} class='{label}'>{story}<aside><p>{OTHER}</p></aside></{tag}>");
        let a = parse(&html, "en");
        assert!(
            a.text.contains(LEAD) && a.text.contains(END),
            "{label} {}",
            a.text
        );
        assert!(!a.text.contains(OTHER), "{label} {}", a.text);
    }
}

#[test]
fn a_labeled_article_still_filters_nested_widgets_and_hidden_text() {
    let html = format!("<title>{TITLE}</title><article class='related'><h1>{TITLE}</h1><p>{LEAD}</p><div hidden><p>{OTHER}</p></div><section class='related'><h2>Earlier projects</h2><p>{OTHER}</p></section><p>{END}</p></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD) && text.contains(END), "{text}");
    assert!(!text.contains(OTHER), "{text}");
}

#[test]
fn no_release_for_recommendations_with_an_independent_or_linked_heading() {
    let report = report(OTHER);
    for heading in [
        "<h1>Other local construction</h1>".to_string(),
        format!("<h1><a href='/other'>{TITLE}</a></h1>"),
        format!("<h1>{TITLE}</h1><h1>Other construction</h1>"),
        format!("<h1 hidden>{TITLE}</h1>"),
    ] {
        let html = format!("<title>{TITLE}</title><article><p>{LEAD}</p></article><div class='related'><article>{heading}{report}</article></div>");
        let text = parse(&html, "en").text;
        assert!(
            text.contains(LEAD) && !text.contains(OTHER),
            "{heading} {text}"
        );
    }
}

#[test]
fn neither_access_state_nor_separate_ownership_can_be_overridden_by_a_matching_title() {
    for attrs in [
        "data-access='private'",
        "data-paid='true'",
        "role='navigation'",
        "aria-hidden='true'",
        "data-comment-id='345'",
        "hidden",
    ] {
        let html = format!("<title>{TITLE}</title><div class='share' {attrs}><article><h1>{TITLE}</h1>{}</article></div>", report(OTHER));
        let text = parse(&html, "en").text;
        assert!(!text.contains(OTHER), "{attrs} {text}");
    }
}

#[test]
fn inline_links_and_subheadings_do_not_turn_the_whole_column_into_a_widget() {
    let body = format!("<p>{LEAD}</p><h2>How it will be built</h2><p>{MIDDLE} <a href='/contract'>Tender details</a>.</p><p>{END}</p>");
    let html = page(
        "<p>Staff report</p>",
        "class='column-with-share layout-2' itemprop='articleBody'",
        &body,
        "",
    );
    let text = parse(&html, "en").text;
    assert!(
        text.contains(LEAD) && text.contains(MIDDLE) && text.contains(END),
        "{text}"
    );
}

#[test]
fn a_footer_label_can_describe_a_full_page_but_not_a_directory_of_collapsed_panels() {
    let head=format!("<title>{TITLE} | News</title><meta property='og:title' content='{TITLE}'><meta property='og:type' content='article'>");
    let page = |body: &str| {
        format!("{head}<div class='page sticky-footer'><nav><button aria-expanded='false' aria-controls='links'>Sections</button></nav><main><h1>{TITLE}</h1>{body}</main></div>")
    };
    let text = parse(&page(&report(LEAD)), "en").text;
    assert!(text.contains(LEAD) && text.contains(END), "{text}");
    let panels=(0..4).map(|i|format!("<div role='button' aria-expanded='false'>Region {i}</div><section><h3>Area {i}</h3>{}</section>",report(OTHER))).collect::<String>();
    let text = parse(&page(&panels), "en").text;
    assert!(!text.contains(OTHER), "{text}");
}

#[test]
fn a_heading_and_an_independent_article_declaration_can_identify_prose_outside_an_article_element()
{
    let title = "توسعة شبكة القطارات لربط الميناء بالمنطقة الصناعية";
    let body="<p>أعلنت وزارة النقل اليوم عن توسعة شبكة القطارات لربط الميناء بالمنطقة الصناعية بعد سنوات من الدراسة.</p><p>وأكدت الوزارة أن المشروع سيكلف نحو خمسين مليون دولار، وسيشمل إنشاء جسرين ومحطتين لنقل البضائع.</p><p>وستبدأ الرحلات المنتظمة في شهر سبتمبر بعد الانتهاء من الاختبارات الفنية للقطارات الجديدة.</p>";
    let page=format!("<meta property='og:title' content='{title}'><meta property='og:type' content='article'><div><div><h3>{title}</h3></div><div class='photo'></div><div class='entry-footer'><div>{body}</div></div></div>");
    let text = parse(&page, "ar").text;
    assert!(
        text.contains("خمسين مليون") && text.contains("سبتمبر"),
        "{text}"
    );
    // A numeric timestamp in a separate credit box is not an earlier report.
    let dated = page.replace(
        "<div class='photo'></div>",
        "<div class='post-body'><div class='date'>الإثنين 28 ديسمبر 2026 | 15:34</div></div>",
    );
    assert_eq!(parse(&dated, "ar").text, text);
    for wrong in [
        page.replace("<h3>", "<h3>Other "),
        page.replace("content='article'", "content='website'"),
        page.replace(
            "class='entry-footer'",
            "class='entry-footer' role='contentinfo'",
        ),
        page.replace(
            "<div class='photo'></div>",
            &format!("<article><p>{LEAD}</p></article>"),
        ),
    ] {
        let text = parse(&wrong, "ar").text;
        assert!(!text.contains("خمسين مليون"), "{text}");
    }
}

#[test]
fn keep_the_only_public_report_even_beside_an_invisible_earlier_draft() {
    for body in [
        format!("<section itemprop='articleBody'>{}</section>", report(LEAD)),
        format!(
            "<p>{LEAD}</p><div aria-hidden='true'><p>{OTHER}</p></div><p>{MIDDLE}</p><p>{END}</p>"
        ),
        format!("<div><p>{LEAD}</p><p>{MIDDLE}</p></div><p>{END}</p>"),
    ] {
        let html = page(
            "<div class='byline'><span itemprop='author'>Reporter</span></div>",
            "class='related-column'",
            &body,
            "",
        );
        let text = parse(&html, "en").text;
        assert!(
            text.contains(LEAD) && text.contains(END) && !text.contains(OTHER),
            "{text}"
        );
    }
}

#[test]
fn preserve_an_unlinked_closing_qualification_inside_the_body() {
    let qualification="The second track is conditional on approval from both governments. No construction financing has been committed.";
    let html=format!("<title>{TITLE}</title><article><h1>{TITLE}</h1><div class='article-body'><p>{LEAD}</p><p>{MIDDLE}</p><section class='social'><p>{qualification}</p></section></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains(LEAD) && text.contains(qualification),
        "{text}"
    );
    for other in [
        html.replace(
            "<section class='social'>",
            "<section class='social'><a href='/old'>Elsewhere</a>",
        ),
        html.replace("class='social'", "class='social' data-url='/elsewhere'"),
        html.replace("class='social'", "class='social' hidden"),
    ] {
        let text = parse(&other, "en").text;
        assert!(
            text.contains(LEAD) && !text.contains(qualification),
            "{text}"
        );
    }
}

#[test]
fn an_independently_addressed_sibling_cannot_displace_the_matching_article() {
    let html = format!("<title>{TITLE}</title><main><article><h1>{TITLE}</h1><p>{LEAD}</p></article><article class='related-coverage' data-url='/another-region'><h1>Floods delay reopening</h1><div class='story-body'>{}</div></article></main>",report(OTHER));
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD) && !text.contains(OTHER), "{text}");
}

#[test]
fn a_valid_lead_cannot_make_an_unpublished_continuation_public() {
    for flag in [
        "data-private='true'",
        "data-restricted='true'",
        "data-comment-id='31'",
        "inert",
        "style='opacity:0'",
        "data-status='unpublished'",
        "class='locked'",
    ] {
        let private = format!("<div {flag}><p>{OTHER}</p></div>");
        for html in [
            format!("<title>{TITLE}</title><div class='related'><article><h1>{TITLE}</h1>{}{private}</article></div>",report(LEAD)),
            page("", "class='share'", &format!("{}{private}",report(LEAD)), ""),
        ] {
            let text=parse(&html,"en").text;
            assert!(!text.contains(OTHER),"{flag} {text}");
        }
    }
}

#[test]
fn a_real_story_in_a_sibling_column_or_header_keeps_its_identity() {
    for opening in [
        format!("<h1>{TITLE}</h1><div class='article-body'><p>{LEAD}</p></div>"),
        format!("<h1>{TITLE}</h1><div><p>{LEAD}</p></div>"),
        format!("<section><h1>{TITLE}</h1><p>{LEAD}</p></section>"),
    ] {
        let html = format!(
            "<title>{TITLE}</title><article>{opening}<div class='related'>{}</div></article>",
            report(OTHER)
        );
        let text = parse(&html, "en").text;
        assert!(text.contains(LEAD) && !text.contains(OTHER), "{text}");
    }
}

#[test]
fn a_stale_hidden_sibling_may_not_suppress_the_only_visible_article() {
    let html=format!("<title>{TITLE}</title><main><article hidden><h1>{TITLE}</h1></article><article class='page-with-related' data-url='/current'><h1>{TITLE} today</h1>{}</article></main>",report(LEAD));
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD) && text.contains(END), "{text}");
}

#[test]
fn indentation_and_an_image_do_not_count_as_prior_reporting() {
    let layout = format!("<meta property='og:type' content='article'><meta property='og:title' content='{TITLE}'><div><header><h2>{TITLE}</h2></header><div>{}<img alt='Bridge'><script>{}</script></div><section class='with-footer'><div>{}</div></section></div>", " ".repeat(800),"x".repeat(800),report(LEAD));
    let text = parse(&layout, "en").text;
    assert!(text.contains(LEAD) && text.contains(END), "{text}");
}

#[test]
fn a_visible_report_may_rephrase_its_headline_without_spaces() {
    let title = "桜浜鉄道が運賃の値上げを延期";
    let article=format!("<title>{title}</title><article><h1>{title}</h1><div class='social-rail'><p>桜浜鉄道は来年四月を予定していた通勤定期の改定を秋まで見送ると発表した。</p><p>新しい料金を適用する日程は各自治体との協議を経て決定する。</p><p>半年分の定期券はこれまでと同じ価格で購入できる。</p></div></article>");
    let text = parse(&article, "ja").text;
    assert!(text.contains("秋まで") && text.contains("定期券"), "{text}");
}

#[test]
fn a_declared_ad_slot_claims_neither_side_of_the_report() {
    let slot = format!("<div data-ad-slot='middle'><p>{OTHER}</p></div>");
    let content = format!("<div><p>{LEAD}</p>{slot}<p>{MIDDLE}</p><p>{END}</p></div>");
    let html = page("", "class='content-with-footer'", &content, "");
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD) && text.contains(END), "{text}");
    assert!(!text.contains(OTHER), "{text}");
}

#[test]
fn an_earlier_report_cannot_be_outscored_by_a_longer_same_topic_panel() {
    let before = format!("<div><p>{LEAD}</p></div>");
    let content=report(OTHER).repeat(3).replace("</p><p>", " Extra background material from the previous year and data on the second planned service.</p><p>");
    let html = page(&before, "class='related'", &content, "");
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD) && !text.contains(OTHER), "{text}");
}

#[test]
fn neighboring_stories_may_share_dates_and_general_terms() {
    let title = "Central bank revises euro exchange rate forecast for 2027";
    let body=report("A central agency said this week that the new road will connect several southern municipalities and the coastal region by the end of 2027.");
    let html=format!("<title>{title}</title><article><h1>{title}</h1><div class='related'>{body}</div></article>");
    let text = parse(&html, "en").text;
    assert!(!text.contains(END), "{text}");
}

#[test]
fn ambiguous_labels_on_a_nested_restricted_body_are_still_restricted() {
    let html=page("", "class='share'", &format!("{}<div class='related' itemprop='articleBody' data-restricted='true'><p>{OTHER}</p></div>",report(LEAD)),"");
    let text = parse(&html, "en").text;
    assert!(!text.contains(OTHER), "{text}");
}

#[test]
fn an_editorial_credit_can_also_report_a_fact() {
    let credit="By Noor Karim in Midport, where landslides have closed the southern tunnel until further notice.";
    let page = |s: &str| {
        format!("<title>{TITLE}</title><article><h1>{TITLE}</h1><div><p class='byline'>{s}</p><p>{LEAD}</p><p>{END}</p></div></article>")
    };
    let text = parse(&page(credit), "en").text;
    assert!(text.contains("landslides") && text.contains(END), "{text}");
    let text = parse(&page("<a href='/staff'>Staff profile</a>"), "en").text;
    assert!(
        !text.contains("Staff profile") && text.contains(END),
        "{text}"
    );
}

#[test]
fn a_matching_subject_is_not_enough_if_the_related_story_describes_a_different_decision() {
    let old = report("The coastal railway rejected funding for a new mountain tunnel on this route last year and chose an alternative plan.");
    for label in ["related", "share", "story-with-social"] {
        let text = parse(&page("", &format!("class='{label}'"), &old, ""), "en").text;
        assert!(!text.contains("rejected funding"), "{text}");
    }
}

#[test]
fn a_shared_wrapper_can_contain_prose_even_when_the_topic_is_not_repeated_verbatim() {
    let title = "Le port prépare la reprise des liaisons maritimes";
    let story="<p>Le port de la région prépare ses installations pour le retour des voyageurs dès lundi matin, ont annoncé les autorités.</p><p>La liaison maritime restera suspendue le dimanche pour permettre aux équipes de vérifier les équipements de navigation.</p>";
    let html=format!("<title>{title}</title><article><h1>{title}</h1><div class='social'><section itemprop='articleBody'>{story}</section></div></article>");
    let text = parse(&html, "fr").text;
    assert!(
        text.contains("lundi matin") && text.contains("suspendue"),
        "{text}"
    );
}

#[test]
fn one_unmarked_paragraph_is_not_proof_that_the_next_panel_belongs_to_it() {
    let lead =
        "The planning decision will be published once the environmental report has been completed.";
    let before = format!("<div><p>{lead}</p></div>");
    let rival = report("A coastal railway museum reopened its doors with an exhibition on the history of local passenger transport.");
    let text = parse(&page(&before, "class='related'", &rival, ""), "en").text;
    assert!(text.contains(lead) && !text.contains("museum"), "{text}");
}

#[test]
fn cross_references_late_in_another_story_do_not_confirm_a_heading() {
    let mut panel = report("The transport committee has approved new traffic lights and agreed to open a public consultation about speed limits.");
    panel.push_str(&format!(
        "<p>Previously on this subject, our earlier coverage of the hearing. {TITLE}</p>"
    ));
    let text = parse(&page("", "class='related'", &panel, ""), "en").text;
    assert!(!text.contains("traffic lights"), "{text}");
}

#[test]
fn recurring_reports_can_have_the_same_subject_and_a_different_figure() {
    let title = "Market update for 29 April";
    let story = report("The financial market update for 28 April recorded lower prices for domestic equities throughout the trading session.");
    let html = format!("<title>{title}</title><article><h1>{title}</h1><div class='related'>{story}</div></article>");
    let text = parse(&html, "en").text;
    assert!(!text.contains("28 April"), "{text}");
}

#[test]
fn a_shared_header_above_a_different_story_does_not_grant_it_ownership() {
    let rival = "The city council delayed approval of new flood defences after failing to agree on the annual budget last night.";
    let panel = (1..9)
        .map(|i| {
            format!("<p>{rival} Meeting record {i} provides additional detail for residents.</p>")
        })
        .collect::<String>();
    for tag in ["article", "div"] {
        let html = format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:type' content='article'><main><article><div class='related'><h1>{TITLE}</h1><{tag}><h2>Flood funding in doubt</h2>{panel}</{tag}></div><div class='article-body'>{}</div></article></main>",report(LEAD));
        let text = parse(&html, "en").text;
        assert!(
            text.contains(LEAD) && text.contains(END) && !text.contains(rival),
            "{tag} {text}"
        );
    }
}

#[test]
fn a_complete_short_report_and_a_longer_story_may_name_the_same_institution() {
    let title = "Central bank raises lending rate after split vote";
    let prior = "<p>The central bank raised the lending rate by 25 basis points.</p><p>Three officials dissented and called for no change today.</p><p>The increase adds $25 a month to a typical home loan payment.</p>";
    let rival = "The central bank said on Monday it had revoked the license of a payment company following an audit.";
    let panel = (1..8)
        .map(|i| format!("<p>{rival} The audit document described a breach of rule {i}.</p>"))
        .collect::<String>();
    let html = format!("<title>{title}</title><main><h1>{title}</h1><div>{prior}</div><div class='related'><div>{panel}</div></div></main>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("25 basis points") && !text.contains("revoked"),
        "{text}"
    );
}

#[test]
fn the_updated_story_can_follow_its_own_earlier_headline() {
    let url = "https://example.org/tunnel";
    let html = format!("<title>{TITLE}</title><meta property='og:url' content='{url}'><main><article><h1>{TITLE}</h1><p>{LEAD}</p></article><article class='with-related' data-url='{url}'><h1>{TITLE} — live updates</h1><div itemprop='articleBody'>{}</div></article></main>",report(LEAD));
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD) && text.contains(END), "{text}");
}

#[test]
fn a_longer_headline_can_also_change_meaning_with_a_single_verb() {
    let title = "County council approves bridge repairs before winter storms";
    let old = report("Last year the county council rejected bridge repairs before winter storms when state funding was withheld.");
    for prior in ["", "<p>Sign up for our newsletter.</p>"] {
        let html=format!("<title>{title}</title><article><h1>{title}</h1>{prior}<div class='related'>{old}</div></article>");
        let text = parse(&html, "en").text;
        assert!(!text.contains("rejected bridge"), "{text}");
    }
}

#[test]
fn article_titles_can_share_a_bank_name_in_an_unspaced_language() {
    let title = "日本銀行が政策金利の引き上げを決定";
    let other = "<p>日本銀行は新しい紙幣の偽造事件について注意を呼びかけた。</p><p>警察は事件の経緯について調べている。</p>";
    let html=format!("<title>{title}</title><article><h1>{title}</h1><div class='related'>{other}</div></article>");
    let text = parse(&html, "ja").text;
    assert!(!text.contains("偽造事件"), "{text}");
}

#[test]
fn reporting_in_linked_paragraphs_is_still_reporting() {
    let title = "日本銀行が住宅ローン金利を引き下げ";
    let opening = "<div><p>中央銀行は初めて住宅を購入する人のローン金利を<a href='/rates'>0.25ポイント引き下げた。</a></p><p>改定は来月の初日から適用される。</p></div>";
    let other =
        "<p>日本銀行と警察は新たな紙幣の偽造事件の調査を開始し、利用者に注意を呼びかけた。</p>"
            .repeat(6);
    let html=format!("<title>{title}</title><main><h1>{title}</h1>{opening}<div class='related'>{other}</div></main>");
    let text = parse(&html, "ja").text;
    assert!(
        text.contains("0.25") && !text.contains("偽造事件"),
        "{text}"
    );
}

#[test]
fn a_biography_never_becomes_the_lead_of_a_separately_marked_story() {
    let bio = "<p class='byline'>By Jamie Morgan, a specialist writer on the arts and former editor of the annual guide to the galleries of northern England.</p><p>Morgan covered new exhibitions across the region for more than a decade before joining the staff of the monthly review in London.</p><p>Recent publications include a series of portraits of local artists and a detailed history of the landscape tradition in northern art.</p>";
    let html=format!("<title>{TITLE}</title><article><h1>{TITLE}</h1><div itemprop='author' itemscope itemtype='https://schema.org/Person'>{bio}</div><div itemprop='articleBody'>{}</div></article>", report(LEAD));
    let text = parse(&html, "en").text;
    assert!(
        text.contains(LEAD) && text.contains(END) && !text.contains("Jamie Morgan"),
        "{text}"
    );
}

#[test]
fn a_subheading_repeating_the_page_title_does_not_start_a_second_article() {
    let html=format!("<title>{TITLE}</title><meta property='og:type' content='article'><main><article><h1>{TITLE}</h1><div itemprop='articleBody'>{}</div></article><section><h2>{TITLE}</h2><div class='related'><div>{}</div></div></section></main>",report(LEAD), report(OTHER).repeat(3));
    let text = parse(&html, "en").text;
    assert!(text.contains(LEAD) && !text.contains(OTHER), "{text}");
}

#[test]
fn earlier_facts_survive_a_different_decision_by_the_same_council() {
    let title = "County council approves bridge repairs before winter storms";
    let approval = "<p>On Tuesday the council voted 6 to 1 to approve the new bridge repairs before winter and set a budget of $4 million.</p><p>The contract will be awarded in April after public hearings.</p>";
    let other = report("Last year the county council rejected bridge repairs before winter storms when state funding was withheld.").repeat(2);
    let html = format!("<title>{title}</title><article><h1>{title}</h1><div>{approval}</div><section class='related'>{other}</section></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("$4 million") && !text.contains("rejected bridge"),
        "{text}"
    );
}

#[test]
fn short_words_with_combining_marks_can_confirm_the_body() {
    let title = "नगर में बस किराये का नया फैसला";
    let html=format!("<title>{title}</title><article><h1>{title}</h1><div class='related'><section itemprop='articleBody'><p>नगर के परिवहन बोर्ड ने आज न्यूनतम बस किराया घटाकर दस रुपये करने का फैसला किया है।</p><p>यह बदलाव अगले महीने से सभी दिन की बसों पर लागू किया जाएगा।</p></section></div></article>");
    let body = parse(&html, "hi").text;
    assert!(
        body.contains("दस रुपये") && body.contains("अगले महीने"),
        "{body}"
    );
}

#[test]
fn a_card_marking_its_own_body_does_not_outweigh_existing_reporting() {
    let title = "Municipal bond issue receives final approval";
    let article="<p>The municipal bond issue closed today with buyers for the final 350 notes.</p><p>Proceeds will fund five new schools in the coastal districts.</p>";
    let other = (1..8).map(|i|format!("<p>The municipal bond office declined to comment on charges against its adviser in case {i}, pending judicial review.</p>")).collect::<String>();
    let html=format!("<title>{title}</title><main><h1>{title}</h1><div>{article}</div><div class='related'><div class='story-body'>{other}</div></div></main>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("350 notes") && !text.contains("adviser"),
        "{text}"
    );
}

#[test]
fn a_comparison_to_yesterday_does_not_make_todays_report_yesterdays_story() {
    let title = "Energy market update for 28 April";
    let current = report("The energy market update for 29 April reports prices up ten percent from the previous session on 28 April.");
    let html=format!("<title>{title}</title><article><h1>{title}</h1><section class='related'>{current}</section></article>");
    let text = parse(&html, "en").text;
    assert!(!text.contains("29 April"), "{text}");
}

#[test]
fn emphasis_cannot_reinstate_a_superseded_rate() {
    let title = "Bank corrects deposit rates for June";
    let correction = "The bank will pay only 2.5% on all six-month deposits from June 1, the bank said in its final notice.";
    let detail = "The correction applies to all accounts opened at any branch of the bank.";
    let old = "The bank will pay 5.2% on all six-month deposits beginning June 1, according to its announcement on Friday.";
    for panel in [
        format!("<p><strong>{old}</strong></p>"),
        format!("<blockquote><p>{old}</p></blockquote>"),
    ] {
        for label in ["Related", "SHARE", "menu", "footer", "newsletter", "Byline"] {
            let html = format!(
                "<title>{title}</title><article><h1>{title}</h1><p>{correction}</p>\
                 <div class='{label}'>{panel}</div></article>"
            );
            assert_eq!(parse(&html, "en").text, correction, "{label}");
            if matches!(label, "Related" | "footer") {
                let longer = html.replace("<div", &format!("<p>{detail}</p><div"));
                assert_eq!(
                    parse(&longer, "en").text,
                    format!("{correction}\n\n{detail}")
                );
            }
        }
    }
}
