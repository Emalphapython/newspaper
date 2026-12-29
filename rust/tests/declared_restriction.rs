use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/labor";
const HEAD: &str = "Employment falls as regional firms trim payrolls";
const LEAD: &str = "The regional employment office says 2,900 jobs disappeared in two years. In 2026 almost a quarter of employers reported difficulty covering wages.";
const END: &str = "The department corrected its estimate on Friday. The revised total was 2,300 jobs, down from the preliminary estimate of 2,900.";
const EXTRA: &str = "Individual district estimates and employer interviews follow in the detailed account, which is available in the separate edition.";

fn page() -> String {
    format!(
        r#"<title>{HEAD}</title>
        <link rel="canonical" href="{URL}">
        <meta property="og:title" content="{HEAD}"><meta property="og:url" content="{URL}">
        <script type="application/ld+json">{{"@context":"https://schema.org","@type":"NewsArticle",
          "mainEntityOfPage":{{"@id":"{URL}"}},"headline":"{HEAD}","isAccessibleForFree":false,
          "hasPart":{{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".edition-2"}}
        }}</script>
        <article><section><header><h1>{HEAD}</h1></header>
        <div><p>{LEAD}</p></div>
        <div class="column edition-2"><div>&lt;p&gt;{EXTRA} {EXTRA} {EXTRA}&lt;/p&gt;</div>
        <div><p>Subscribe to receive the complete report in the newspaper and by email every weekday.</p></div></div>
        </section></article>"#
    )
}
fn text(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn scoped_declaration_keeps_the_public_lead_instead_of_a_clipped_block() {
    let html = page();
    for page in [
        html.clone(),
        html.replace("edition-2", "column_B"),
        html.replace("edition-2", "related-publicity"),
    ] {
        assert_eq!(text(&page), LEAD);
    }
}
#[test]
fn a_public_correction_after_the_excluded_section_is_still_reporting() {
    let html = page().replace("</section>", &format!("<div><p>{END}</p></div></section>"));
    assert_eq!(text(&html), format!("{LEAD}\n\n{END}"));
}
#[test]
fn an_empty_public_column_leaves_a_retry() {
    assert_eq!(text(&page().replace(LEAD, "")), "");
}
#[test]
fn a_label_alone_cannot_exclude_a_story() {
    let html = page()
        .replace(LEAD, "")
        .replace("&lt;p&gt;", "")
        .replace("&lt;/p&gt;", "");
    for public in [
        html.replace("isAccessibleForFree\":false", "isAccessibleForFree\":true"),
        html.replace(".edition-2\"", ".other\""),
        html.replace(
            &format!("\"@id\":\"{URL}\""),
            "\"@id\":\"https://news.example/other\"",
        ),
        html.replace(
            "cssSelector\":\".edition-2",
            "cssSelector\":\".edition-2 > div",
        ),
    ] {
        assert!(text(&public).contains(EXTRA), "{}", text(&public));
    }
}

#[test]
fn another_story_cannot_replace_the_selected_public_part() {
    let other = format!(r#"<article data-story-url="/sports"><p>{EXTRA} {EXTRA}</p></article>"#);
    let html = page();
    for pair in [
        format!("{html}{other}"),
        html.replace("</section>", &format!("{other}</section>")),
        html.replace("</article>", &format!("{other}</article>")),
    ] {
        assert_eq!(text(&pair), LEAD);
        assert_eq!(text(&pair.replace(LEAD, "")), "");
    }
}

#[test]
fn no_partial_sentence_can_reverse_an_action_or_join_figures() {
    for changed in [
        "The board did <span class='edition-2'>not </span>accept the offer to restore full staff levels proposed by the union on Friday.",
        "The regional office expected 1<span class='edition-2'> or </span>2 percent growth this year before the crisis hit.",
    ] {
        let html = page().replace(LEAD, &format!("{changed}</p><p>{END}"));
        assert_eq!(text(&html), END);
    }
}

#[test]
fn metadata_inside_a_restricted_block_is_still_metadata() {
    let html=page().replace("column edition-2\">", "column edition-2\"><time itemprop='datePublished' datetime='2024-09-06T12:45:00+00:00'></time>");
    let article = parse_with_url(&html, URL, "en");
    assert_eq!(article.text, LEAD);
    assert_eq!(
        article.publish_date.as_deref(),
        Some("2024-09-06T12:45:00+00:00")
    );
}

#[test]
fn closed_ancestor_does_not_make_the_lead_public() {
    let html = page()
        .replace("<article>", "<main class='edition-2'><article>")
        .replace("</article>", "</article></main>");
    assert!(text(&html).is_empty());
}

#[test]
fn an_empty_declared_widget_cannot_hide_a_separate_body() {
    // Some layouts give the headline and the prose separate article nodes.
    let base = page();
    let (head, _) = base.split_once("<article>").unwrap();
    for placeholder in ["", "<div></div>", "<span> </span>"] {
        let html = format!(
            r#"{head}<article><h1>{HEAD}</h1>
        <div class="edition-2">{placeholder}</div></article>
        <section><article><p>{LEAD}</p><p>{END}</p>
        <div class="edition-2"><div hidden>Additional detail outside the preview</div></div>
        </article></section>"#
        );
        assert_eq!(text(&html), format!("{LEAD}\n\n{END}"));
    }
}

#[test]
fn a_timestamp_and_translation_credit_alone_leave_a_retry() {
    for (stamp, credit) in [
        (
            "Veröffentlicht am 03.03.2026 um 07:05",
            "Report Service - Übersetzt von Anja Braun",
        ),
        (
            "Published on 2026-03-03 at 07:05",
            "Report Service – Translated by Sam Finch",
        ),
        (
            "Publié le 03/03/2026 à 07:05",
            "Report Service - Traduit par Louis Cartier",
        ),
    ] {
        let bare = page().replace(LEAD, &format!("{stamp}</p><p>{credit}"));
        assert!(text(&bare).is_empty(), "{}", text(&bare));
        for extra in [END, "Rates rose 3%."] {
            let actual = bare.replace(credit, &format!("{credit}</p><p>{extra}"));
            assert!(text(&actual).contains(extra), "{}", text(&actual));
        }
        let more = bare.replace(
            credit,
            &format!("{credit}. The budget failed at the final vote."),
        );
        assert!(text(&more).contains("failed at the final vote"));
    }
}

#[test]
fn local_identifiers_do_not_change_the_owner() {
    for key in ["data-story-id", "data-post-id", "data-article-id"] {
        let html = page().replace(
            &format!("<div><p>{LEAD}"),
            &format!("<div {key}='321'><p>{LEAD}"),
        );
        assert_eq!(text(&html), LEAD, "{key}");
    }
}
#[test]
fn a_translation_credit_attached_to_a_report_is_not_just_a_credit() {
    let stamp = "Published on 2026-03-03 at 07:05";
    for fact in [
        "The exchange suspended trading pending a report from regulators",
        "Rates fell",
        "Union votes against offer",
    ] {
        let lines = format!("{stamp}</p><p>{fact} - Translated by Sam Finch");
        assert!(text(&page().replace(LEAD, &lines)).contains(fact));
        let public = format!("<article><h1>Market update</h1><p>{lines}</p></article>");
        assert!(text(&public).contains(fact));
    }
}
#[test]
fn unheaded_body_after_a_scoped_prompt_is_public() {
    let base = page();
    let (head, _) = base.split_once("<article>").unwrap();
    for widget in [
        "<script>let x = true;</script>",
        "<div hidden>Unavailable</div>",
        "<button>Subscribe</button>",
        "<a href='/subscribe'>Subscribe</a>",
        "Subscribe",
    ] {
        let html = format!(
            r#"{head}<article><h1>{HEAD}</h1><div class="edition-2">{widget}</div></article>
        <section><article><p>{LEAD}</p><p>{END}</p>
        <div class="edition-2"><p>{EXTRA} {EXTRA} {EXTRA}</p></div>
        </article></section>"#
        );
        assert_eq!(text(&html), format!("{LEAD}\n\n{END}"), "{widget}");
    }
}

#[test]
fn same_page_references_and_subheadings_do_not_start_another_report() {
    let base = page();
    let (head, _) = base.split_once("<article>").unwrap();
    for extra in ["<h2>Updated figures</h2>", "<h3>Latest</h3>", ""] {
        for address in ["/labor", "./labor", URL] {
            let html = format!(
                r#"{head}<article><h1>{HEAD}</h1><div class="edition-2">Join now</div></article>
            <section><article itemprop="articleBody" data-article-url="{address}">{extra}<p>{LEAD}</p><p>{END}</p></article></section>"#
            );
            let result = text(&html);
            assert!(
                result.contains(LEAD) && result.contains(END),
                "{html} => {result}"
            );
            let other = html.replace(
                &format!("data-article-url=\"{address}\""),
                "data-article-url=\"/another\"",
            );
            assert!(!text(&other).contains(LEAD));
        }
    }
}

#[test]
fn a_separate_market_table_cannot_replace_a_restricted_story() {
    let credit = "Published on 2026-03-03 at 07:05</p><p>Report Service - Translated by Sam Finch";
    let rows = ["4.26", "3.84", "3.52", "3.50", "3.23"]
        .iter()
        .map(|pct| format!("<tr><td><a href='/quote/{pct}'>Company</a></td><td>+{pct}%</td></tr>"))
        .collect::<String>();
    let board = format!("<div><table><caption><h3>Highest increases in the financial index</h3></caption><tbody>{rows}</tbody></table></div>");
    let html = page().replace(LEAD, credit);
    let html = format!("<main><div>{html}</div><div>{board}</div></main>");
    assert!(text(&html).is_empty(), "{}", text(&html));
    let report = html.replace(credit, LEAD);
    assert!(text(&report).contains(LEAD), "{}", text(&report));
}
