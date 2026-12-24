use emalpha_newspaper::parse;

const OPEN: &str =
    "The published figures show that wages have increased in most regions of the country.";
const CLOSE: &str =
    "Employers should check the estimates in their province before making a decision.";
const FACT: &str = "The survey found that the increase was largest in the northern provinces.";

fn story(block: &str) -> String {
    let html = format!(
        "<article><div class='entry-content'><p>{OPEN}</p>
         <p>New data from the survey were published by the government in November.</p>
         {block}<p>{CLOSE}</p></div></article>"
    );
    parse(&html, "en").text
}

#[test]
fn article_question_and_answer_stay_together() {
    let question = "Which regions have seen the largest increases?";
    let text = story(&format!(
        "<div class='rank-math-block' id='rank-math-faq'><div class='rank-math-list'>
         <div class='rank-math-list-item'><h3 class='rank-math-question'>{question}</h3>
         <div class='rank-math-answer'><p>{FACT}</p></div></div></div></div>"
    ));
    assert!(
        text.contains(&format!("{question}\n\n{FACT}\n\n{CLOSE}")),
        "{text}"
    );
}

#[test]
fn labelled_paragraphs_in_a_nested_section() {
    let text = story(&format!(
        "<section><div><h3>Regions</h3><div>
         <p class='wp-block-paragraph'><strong>North</strong><br>{FACT}</p>
         <p class='wp-block-paragraph'><strong>South</strong><br>The increase was lowest in the south of the country.</p>
         </div></div></section>"
    ));
    assert!(
        text.contains(&format!("North\n\n{FACT}\n\nSouth")),
        "{text}"
    );
}

#[test]
fn editorial_aside_keeps_its_explanation() {
    let text = story(&format!(
        "<aside class='keret keret--default'><b class='keret__title'>Explanation</b><p>{FACT}</p></aside>
         <aside><p>More stories have been added for you to read.</p></aside>"
    ));
    assert!(
        text.contains(FACT) && !text.contains("More stories"),
        "{text}"
    );
}

#[test]
fn prose_at_an_ad_insertion_point() {
    let html = format!(
        "<article><div class='article-content'><div class='col'><div class='text-long'>
         <p>{OPEN}</p><p class='ads-detail-center'><a href='/survey'>Survey</a> {FACT}</p>
         <p class='ads-detail-center'><a href='/ad'>An advertisement from one of our partners with new offers for the holidays.</a></p>
         <p>{CLOSE}</p></div></div></div></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{OPEN}\n\nSurvey {FACT}\n\n{CLOSE}")
    );
}
