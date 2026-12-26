use emalpha_newspaper::parse;
const FIRST:&str="The government has published a new report on the state of the national economy and the prospects for the country in the coming year.";
const SECOND:&str="The investment in the region increased as more businesses opened offices and factories in the cities along the border with the neighboring country, according to the report.";
#[test]
fn repeated_section_titles_and_inline_topics() {
    let html=format!("<article><div class='entry-content'><p>{FIRST}</p><h1>Garlands</h1>\n<p>{SECOND}</p><h1>Lights</h1>\n<p>Sales in the new markets have been increasing since the beginning of the year.</p></div></article>");
    let body = parse(&html, "en").text;
    assert!(
        body.contains(&format!("Garlands\n\n{SECOND}\n\nLights")),
        "{body}"
    );
    let html=format!("<article><div class='clearfix'><p>{FIRST}</p><h3>Domestic producers supplied 91% of <a class='inner-link-tag' href='/parts'>all parts</a></h3><p>{SECOND}</p></div></article>");
    assert!(parse(&html, "en").text.contains(&format!(
        "Domestic producers supplied 91% of all parts\n\n{SECOND}"
    )));
}
#[test]
fn card_title_belongs_to_selected_article() {
    let html=format!("<main><div class='brief__card'><p class='brief__cardTitle'>The vote was unanimous</p><div class='brief__article'><p>{FIRST}</p><p>{SECOND}</p></div></div></main>");
    assert!(parse(&html, "en")
        .text
        .contains(&format!("The vote was unanimous\n\n{FIRST}")));
    for attr in [
        "hidden",
        "class='sponsored'",
        "data-ad-slot='123'",
        "class='paid-content'",
    ] {
        let bad = html.replace(
            "The vote was unanimous",
            &format!("<span {attr}>The vote was unanimous</span>"),
        );
        assert!(!parse(&bad, "en").text.contains("unanimous"));
    }
}
#[test]
fn separated_plain_paragraphs() {
    let html=format!("<article><div class='entry-content'><div>{FIRST}</div><div> </div><div>{SECOND}</div></div></article>");
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{SECOND}"));
}
#[test]
fn opening_split_by_newsletter() {
    let html=format!("<article><div class='article-body'><div><p>{FIRST}</p></div><aside>Subscribe here</aside><div><p>{SECOND}</p></div><h2>The next steps</h2><p>The committee will meet again to consider the implications of the new legislation for the local government and the region.</p></div></article>");
    let body = parse(&html, "en").text;
    assert!(
        body.contains(&format!("{FIRST}\n\n{SECOND}\n\nThe next steps")),
        "{body}"
    );
}
#[test]
fn budget_label_before_selected_description() {
    let html=format!("<article><div class='article-body'><p>{FIRST}</p><div class='tier-row'><div class='tier-price'>3000元档<br><small>推荐</small></div><div class='tier-body'>{SECOND}</div></div></div></article>");
    let body = parse(&html, "en").text;
    assert!(
        body.contains(&format!("3000元档 推荐\n\n{SECOND}")),
        "{body}"
    );
}

#[test]
fn hidden_copy_of_selected_paragraph_cannot_supply_a_heading() {
    let html=format!("<div><p class='brief__cardTitle'>Wrong title</p><div hidden class='brief__article'><p>{FIRST}</p></div></div><article><p>{FIRST}</p><p>{SECOND}</p></article>");
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{SECOND}"));
}

#[test]
fn newsletter_and_ad_separate_the_opening_from_the_selected_section() {
    let html=format!("<article><div class='article-body'><div><p>{FIRST}</p></div><aside>Subscribe</aside><div><p>{SECOND}</p></div></div><div class='hidden'>Ad</div><aside>Related links</aside><div class='article-body'><h2>The next steps</h2><p>The committee will meet again to consider the implications of the new legislation for the local government and the region.</p><p>The new plan would increase employment for workers in the region over the next five years.</p></div></article>");
    let body = parse(&html, "en").text;
    assert!(
        body.contains(&format!("{FIRST}\n\n{SECOND}\n\nThe next steps")),
        "{body}"
    );
}

const INTRO: &str =
    "The committee announced the fourth change in leadership since the election nine months ago.";

#[test]
fn confirmed_deck_for_a_list_and_lead_art_for_a_report() {
    for html in [
        format!("<meta property='og:image:alt' content='{INTRO}'><div class='b-lead-art'><figure><figcaption><span>{INTRO}</span></figcaption></figure></div><article><p>{FIRST}</p><p>{SECOND}</p></article>"),
        format!("<meta name='description' content='{INTRO}'><div><div><div><h1>News</h1><h2 id='story_bajadaNoticia'>{INTRO}</h2></div></div><div id='story_textoNoticia'><ul><li>{FIRST}</li><li>{SECOND}</li></ul></div></div>"),
    ] {
        assert_eq!(parse(&html,"en").text, format!("{INTRO}\n\n{FIRST}\n\n{SECOND}"));
        for bad in ["data-ad-slot='123'", "hidden", "class='paid-content'"] {
            let invalid = html.replace(&format!(">{INTRO}<"),&format!("><span {bad}>{INTRO}</span><"));
            assert!(!parse(&invalid,"en").text.contains(INTRO));
        }
    }
}

#[test]
fn linked_sentence_inside_a_briefing_and_manual_intro() {
    let html=format!("<article><div class='ArticleRender_article__a'><h2>Road closures</h2><p>{FIRST}</p><p><a data-component='Link' href='/local'>{}</a>.</p><h2>Business outlook</h2><p>{SECOND}</p></div></article>", INTRO.trim_end_matches('.'));
    assert!(parse(&html, "en")
        .text
        .contains(&format!("{FIRST}\n\n{INTRO}\n\nBusiness outlook")));
    let html=format!("<article><div><p data-manual='teaserText'>{INTRO}</p></div><div class='article-content'><p data-manual='paragraph'>{FIRST}</p><p>{SECOND}</p></div></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{INTRO}\n\n{FIRST}\n\n{SECOND}")
    );
}

#[test]
fn abstract_precedes_its_selected_section_only() {
    let html=format!("<div><div><div class='c-article-abstract'><p>{INTRO}</p></div></div><div class='c-article-section'><p>{FIRST}</p><p>{SECOND}</p></div></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{INTRO}\n\n{FIRST}\n\n{SECOND}")
    );
    for attr in ["hidden", "data-ad-slot='123'", "class='paid-content'"] {
        let bad = html.replace(INTRO, &format!("<span {attr}>{INTRO}</span>"));
        assert!(!parse(&bad, "en").text.contains(INTRO));
    }
}

#[test]
fn list_summary_requires_matching_description() {
    let html=format!("<meta name='description' content='By Reuters{FIRST}'><div class='field--name-body field--type-text-with-summary'><div><div><p>By Reuters</p><p>{FIRST}</p></div></div><div><div><ul><li>{SECOND}</li><li>{INTRO}</li></ul></div></div></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{FIRST}\n\n{SECOND}\n\n{INTRO}")
    );
    let unrelated = html.replace(
        &format!("content='By Reuters{FIRST}'"),
        "content='Another report'",
    );
    assert!(!parse(&unrelated, "en").text.contains(FIRST));
}
