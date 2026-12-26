use emalpha_newspaper::parse;
const TITLE: &str = "Bank lowers its rates on Monday";
const A: &str = "The central bank has lowered its benchmark rate by half a point to three percent.";
const B: &str = "The change will take effect in the first quarter and affect all new loans.";
const DISTRACTOR: &str =
    "A much longer article about local baseball leads the rest of this week's news.";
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
