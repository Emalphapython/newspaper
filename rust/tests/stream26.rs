use emalpha_newspaper::parse;

const DECK: &str = "La compagnie annonce un contrat de trois ans avec les opérateurs du réseau.";
const CAPTION: &str = "La compagnie présente ses nouvelles installations dans le sud de la France.";

#[test]
fn streamed_public_subtitle_above_a_paid_body() {
    let page = format!(
        r##"<title>Énergie : nouveau contrat</title><meta property="og:image:alt" content="{CAPTION}">
<script type="application/ld+json">{{"@type":"NewsArticle","headline":"Énergie\u00a0: nouveau contrat","description":"{DECK}","isAccessibleForFree":false,"speakable":{{"cssSelector":["#article-title","#article-subtitle"]}}}}</script>
<main><div><h1 id="article-title">Énergie : nouveau contrat</h1></div>
<div class="text-info"><p>{CAPTION}</p><p class="font-bold">Montage Journal</p></div>
<!--$?--><template id="B:1"></template><!--/$--></main>
<div hidden id="S:2"><div id="ob-article-body"><span id="article-subtitle">{DECK}</span><div class="paywall"><p>Private article content for subscribers only.</p></div></div></div><script>$RC("B:1","S:2")</script>"##
    );
    assert_eq!(parse(&page, "fr").text, DECK);
    for bad in [
        page.replace(r#"\u00a0:"#, " !"),
        page.replace("<span", "<span hidden"),
        page.replace("<span", "<span inert"),
        page.replace("<span", "<span class='sponsored'"),
        page.replace("<span", "<span data-premium='true'"),
        page.replace(
            "id=\"ob-article-body\"",
            "class=\"paywall\" id=\"ob-article-body\"",
        ),
        page.replacen(DECK, "Other subtitle", 1),
        page.replacen(CAPTION, "Other photo", 1),
        page.replace("font-bold", "body-copy"),
    ] {
        assert_eq!(
            parse(&bad, "fr").text,
            format!("{CAPTION}\n\nMontage Journal")
        );
    }
}
