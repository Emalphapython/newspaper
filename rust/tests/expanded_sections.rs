use emalpha_newspaper::parse_with_url;

const URL: &str = "https://press.example/forecast";
const TITLE: &str = "A closer look at four regional forecasts";
const INTRO: &str = "Analysts published their latest economic forecasts on Monday after a new survey of local businesses.";
const A: &str =
    "Regional output increased during the winter after two new factories opened in the capital.";
const B: &str = "The tourism sector recorded a sharp decline despite the opening of the new international airport.";
const C: &str =
    "The bank withdrew its earlier estimate of a five percent increase in industrial production.";
const D: &str = "A decline in farm yields forced the ministry to revise its annual forecast for the second time.";
const END: &str = "Officials will meet again in June after the government releases the final set of national figures.";
const CONTROL: &str = r#"<a id="more" class="action">Continue</a><script>
(function(){
    var pane = document.getElementById("details");
    var link = document.getElementById("more");
    if (!pane) { return; }
    function reveal(){
        pane.style.display = "block";
        if (link) { link.style.display = "none"; }
    }
    if (link) { link.onclick = function(e){ e.preventDefault(); reveal(); }; }
})();
</script>"#;

fn page() -> String {
    let body = [INTRO, "East", A, "West", B, "North", C, "South", D, END].join(" ");
    let record = serde_json::json!({
        "@type": "NewsArticle", "headline": TITLE, "mainEntityOfPage": format!("{URL}/"),
        "isAccessibleForFree": true, "articleBody": body,
    });
    format!(
        r#"<title>{TITLE}</title><meta property="og:type" content="article">
        <meta property="og:title" content="{TITLE}"><meta property="og:url" content="{URL}/">
        <script type="application/ld+json">{record}</script>
        <main><article><header><h1>{TITLE}</h1></header>
        <div><p>{INTRO}</p><div>
        <div class="entry"><h3>East</h3><p>{A}</p></div>
        <div class="entry"><h3>West</h3><p>{B}</p></div>
        <div id="details" style="display:none;">
        <div class="entry"><h3><a name="north"></a>North</h3><figure><img src="/map"></figure><p>{C}</p></div>
        <div class="entry"><h3>South</h3><img src="/farm"><p>{D}</p></div>
        </div>{CONTROL}</div><p>{END}</p></div></article></main>"#
    )
}

fn text(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn public_sections_follow_the_selected_entries_before_the_conclusion() {
    let expected = [INTRO, "East", A, "West", B, "North", C, "South", D, END].join("\n\n");
    assert_eq!(text(&page()), expected);
}

fn rejected(html: &str) {
    let result = text(html);
    assert!(
        result.contains(B) && !result.contains(C) && !result.contains(D),
        "{result}"
    );
}

#[test]
fn the_enabled_control_must_directly_open_the_unique_panel() {
    let html = page();
    for (find, change) in [
        ("(\"details\")", "(\"elsewhere\")"),
        ("(\"more\")", "(\"other\")"),
        ("pane.style", "link.style"),
        ("link.onclick", "pane.onclick"),
        ("reveal();", "subscribe();"),
        ("pane.style", "if (paid) pane.style"),
        ("(function()", "// (function()"),
        ("<script>", "<script type='text/plain'>"),
        ("<main>", "<span id='details'></span><main>"),
        ("<main>", "<span id='more'></span><main>"),
        ("id=\"more\"", "id='more' hidden"),
        ("id=\"more\"", "id='more' aria-disabled='true'"),
        ("id=\"more\"", "id='more' href='/login'"),
        ("display:none;", "display:none;visibility:hidden"),
    ] {
        assert!(html.contains(find));
        rejected(&html.replace(find, change));
    }
    rejected(&html.replace(CONTROL, ""));
}

#[test]
fn a_partial_or_conflicting_report_does_not_authorize_a_continuation() {
    let html = page();
    for changed in [
        html.replacen(A, "", 1),
        html.replacen(C, "", 1),
        html.replacen("North", "East", 1),
        html.replacen("South", "Another report. South", 1),
        html.replacen(TITLE, "A different regional forecast", 3),
        html.replacen("forecast/", "other/", 1),
        html.replace("true", "false"),
        html.replace("isAccessibleForFree", "unrelated"),
        html.replace("mainEntityOfPage", "unrelated"),
        html.replace("<main>", "<meta name='access' content='private'><main>"),
        html.replace(
            "<main>",
            "<script type='application/ld+json'>{\"@type\":\"Article\"}</script><main>",
        ),
    ] {
        rejected(&changed);
    }
}

#[test]
fn exclude_other_owners_duplicates_ads_and_hidden_descendants() {
    let html = page();
    for attr in [
        "hidden",
        "aria-hidden='true'",
        "class='advertisement'",
        "role='article'",
        "itemprop='comment'",
        "data-ad-slot='leaderboard'",
        "data-article-id='other'",
        "data-story-url='/different'",
        "data-access='paid'",
        "data-publication-status='draft'",
    ] {
        rejected(&html.replace(&format!("<p>{C}"), &format!("<p {attr}>{C}")));
        rejected(&html.replace("id=\"details\"", &format!("id='details' {attr}")));
    }
    rejected(&html.replace(&format!("<p>{C}"), &format!("<p style='display:none'>{C}")));
    rejected(&html.replace("North</h3>", "<a href='/other'>North</a></h3>"));
    rejected(&html.replace("<img src=\"/farm\">", "<article><p>Other</p></article>"));
    let duplicate = html.replace(C, A);
    let result = text(&duplicate);
    assert_eq!(result.matches(A).count(), 1);
    assert!(!result.contains(D));
}

#[test]
fn a_selected_paragraph_must_not_be_repeated_in_another_entry() {
    let html = page().replace(C, END);
    let result = text(&html);
    assert_eq!(result.matches(END).count(), 1);
    assert!(!result.contains(D));
}

#[test]
fn the_article_identifier_and_later_control_state_must_agree() {
    let html = page();
    rejected(&html.replace(
        "\"headline\":",
        "\"@id\":\"https://press.example/other#article\",\"headline\":",
    ));
    rejected(&html.replace("})();", "link.hidden = true;})();"));
    rejected(&html.replace("})();", "function reveal(){subscribe();}})();"));
}

#[test]
fn identifiers_wording_and_text_node_separators_are_independent() {
    let html = page()
        .replace("entry", "region-panel")
        .replace("details", "more-reports")
        .replace("Continue", "Afficher la suite")
        .replace("pane ", "listing ")
        .replace("!pane)", "!listing)")
        .replace("pane.style", "listing.style")
        .replace("reveal", "displayAll")
        .replace("var ", "const ")
        .replace("airport. North", "airport.North")
        .replace(
            "<p>The bank withdrew",
            "<p>The <a href='/report'>bank</a> withdrew",
        );
    let expected = [INTRO, "East", A, "West", B, "North", C, "South", D, END].join("\n\n");
    assert_eq!(text(&html), expected);
}

#[test]
fn a_later_override_makes_the_control_ambiguous() {
    for mutation in [
        "pane.remove();",
        "pane.style.visibility='hidden';",
        "reveal = function(){return false;};",
    ] {
        rejected(&page().replace("})();", &format!("{mutation}}})();")));
    }
    rejected(&format!(
        "{}<script>document.getElementById('more').onclick = requireSubscription;</script>",
        page()
    ));
}

#[test]
fn every_amount_in_a_recovered_section_must_be_complete() {
    let amount = "The agriculture ministry revised the projected annual shortfall to 15";
    let suffix = " million tonnes, compared with 12 million tonnes last year.";
    let html = page().replace(D, &format!("{amount}{suffix}")).replace(
        &format!("{amount}{suffix}</p>"),
        &format!("{amount}</p>{suffix}"),
    );
    let body = text(&html);
    assert!(
        body.contains(B) && !body.contains(C) && !body.contains(amount),
        "{body}"
    );
    for attr in ["data-article-url='/different'", "popover"] {
        rejected(&page().replace(&format!("<p>{C}"), &format!("<p {attr}>{C}")));
    }
}

#[test]
fn wrapped_and_short_multilingual_paragraphs_are_valid_entries() {
    let html = page().replace(&format!("<p>{C}</p>"), &format!("<p><span>{C}</span></p>"));
    assert!(text(&html).contains(C));
    let swapped = page().replace(C, "央行将利率下调至3%。");
    assert!(text(&swapped).contains("央行将利率下调至3%。"));
}

#[test]
fn contradictory_page_and_panel_declarations_prevent_expansion() {
    for meta in [
        "<meta name='Access' content='private'>",
        "<meta name='access' content='subscribers only'>",
        "<script type='application/ld+json; charset=utf-8'>{\"@type\":\"NewsArticle\",\"headline\":\"A different story\"}</script>",
        "<style>#details{display:none!important}</style>",
    ] {
        rejected(&page().replace("<main>", &format!("{meta}<main>")));
    }
}

#[test]
fn a_word_in_the_introduction_can_recur_as_a_heading() {
    let html = page().replace("Analysts published", "East regional analysts published");
    let body = text(&html);
    assert!(body.contains(C) && body.contains(D), "{body}");
}
