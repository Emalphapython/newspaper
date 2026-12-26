use emalpha_newspaper::parse;
const TITLE: &str = "Production increased in the local factories";
const LEAD:&str="The local industry sold more vehicles in November after a difficult period marked by rising inflation.";
const MORE:&str="Sales increased by nine percent compared with the same month one year ago, reaching six thousand vehicles.";
fn page(content: &str) -> String {
    format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:description' content='{LEAD}'>{content}<div>{}</div>", "<p>Sign up to receive daily news about regional developments in trade and government from around the world.</p>".repeat(12))
}
#[test]
fn named_video_abstract() {
    let html=page(&format!("<div><div><h1 data-testid='video-title'>{TITLE}</h1></div><p data-testid='video-abstract'>{LEAD}</p></div>"));
    assert_eq!(parse(&html, "en").text, LEAD);
    for other in [
        html.replace("<p data-", "<p hidden data-"),
        html.replace(&format!("{TITLE}</h1>"), "Other</h1>"),
    ] {
        assert_ne!(parse(&other, "en").text, LEAD);
    }
}
#[test]
fn sustained_story_with_matching_opening() {
    let html=page(&format!("<h1>{TITLE}</h1><div class='articleView'><p>{LEAD}</p><p>{MORE}</p><p>The director expects a recovery next year after signing a new contract.</p></div>"));
    assert!(parse(&html, "en").text.contains(MORE));
    assert!(!parse(
        &html.replace("class='articleView'", "hidden class='articleView'"),
        "en"
    )
    .text
    .contains(MORE));
}
#[test]
fn plain_streamed_paragraphs() {
    let size = format!(
        "{:x}",
        LEAD.len() + MORE.len() + 2 * "&lt;p&gt;&lt;/p&gt;".len()
    );
    let html = page(&format!(
        r#"<script>self.__next_f.push([1,"12:T{size},\u0026lt;p\u0026gt;{LEAD}\u0026lt;/p\u0026gt;\u0026lt;p\u0026gt;{MORE}\u0026lt;/p\u0026gt;"])</script><script>self.__next_f.push([1,"a:{{\"newsData\":{{\"n_head\":\"{TITLE}\",\"n_details\":\"$12\"}}}}"])</script>"#
    ));
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{MORE}"));
    assert!(!parse(&html.replace("n_head", "other"), "en")
        .text
        .contains(MORE));
    assert!(!parse(
        &format!("{html}<script>{{\"isPremium\":true}}</script>"),
        "en"
    )
    .text
    .contains(MORE));
}
#[test]
fn a_subscription_package_is_not_a_story() {
    let html = format!(
        r#"<script>{{"isAccessibleForFree":false}}</script><div class="BreachWallWrapper"><p>{LEAD}</p><p>{MORE}</p></div>"#
    );
    assert!(parse(&html, "en").text.is_empty());
}
