use emalpha_newspaper::parse;

const STORY: &str = "The city opened a new library to the public on Monday.";

#[test]
fn image_credits_do_not_extend_the_story() {
    let html = format!("<article><p class='credit'>{STORY}</p><figure><img><p class='credit'>Photo by the staff of the local newspaper</p></figure></article>");
    assert_eq!(parse(&html, "en").text, STORY);
}

#[test]
fn registration_prompt_does_not_extend_preview() {
    let html = format!("<article><p>{STORY}</p><div class='m-articleRegist'><p>この記事は会員限定です。</p></div></article>");
    assert_eq!(parse(&html, "ja").text, STORY);
}

#[test]
fn comment_policy_is_not_a_closing_paragraph() {
    let policy = "<div><p>Please read our <a href='/privacy.html'>privacy policy</a> and <a href='/terms.html'>terms of service</a> before contributing to the discussion.</p></div>";
    let html = format!("<article><p>{STORY}</p>{policy}<div class='fb-comments'></div></article>");
    assert_eq!(parse(&html, "en").text, STORY);
}

#[test]
fn preserve_short_cutoff_before_registration() {
    let html = format!("<div><div><p>{STORY}</p><p>その判断は…</p></div><div class='m-articleRegist'><p>この記事は会員限定です。</p></div></div>");
    assert_eq!(parse(&html, "ja").text, format!("{STORY}\n\nその判断は…"));
}
