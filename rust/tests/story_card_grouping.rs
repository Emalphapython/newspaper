use emalpha_newspaper::parse;

const A: &str =
    "The city council decided to expand the housing program after reviewing the numbers.";
const B: &str =
    "The first of the new houses will be ready by the end of the year for local families.";

fn text(s: &str) -> String {
    format!("<div class='arr--text-element' data-test-id='text'><p>{s}</p></div>")
}

#[test]
fn photo_grid_keeps_all_slides_with_text_class() {
    let slide = |s: &str| format!("<div><div>{}</div></div>", text(s));
    let html = format!(
        "<div class='arr-story-grid arr--photo-story-template-wrapper'>{}{}</div>",
        slide(A),
        slide(B)
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

#[test]
fn single_story_card_beats_follow_prompt() {
    let html = format!(
        "<div>
            <div class='arr--story-page-card-wrapper'>
                <div class='arr--element-container'>{}{}</div>
            </div>
            <div><div class='account-modal'>
                <h2>Sign in to read full story</h2>
                <p>To access our exclusive magazine content, sign in to your account today.</p>
            </div></div>
        </div>
        <div><div>Follow our news, insights and conversations that matter, on your favourite platforms.</div></div>",
        text(A),
        text(B)
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}
