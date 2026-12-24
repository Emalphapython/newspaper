use emalpha_newspaper::parse;

const A: &str = "The council has outlined the rules for the new transit system and will take questions from the public.";
const B: &str = "The mayor said that the proposal would be open for further discussion after the vote on Monday.";
const C: &str = "The department will publish a detailed report on the new bus routes in the first week of the month.";

#[test]
fn detached_openers() {
    for html in [
        format!("<main><div class='PortalsOpenerContentPage-content'><div class='MuiTypography-h4'>„{A}“</div></div><section><p>{B}</p><p>{C}</p></section></main>"),
        format!("<article><div class='free-layout-area'><div><h2>Question</h2><div class='wysiwyg'><p>{A}</p></div><h2>Answer</h2><div class='wysiwyg'><p>{B}<br/>{C}</p></div></div></div></article>"),
        format!("<article><section class='article__standfirst'><div class='intro-block'><h1 class='headline'><div class='subhead-bar'><div class='subhead'>{A}</div></div><div class='headline'>Transit vote</div></h1><p class='intro'>{B}</p></div></section></article>"),
    ] {
        let text = parse(&html, "en").text;
        assert!(text.contains(A) && text.contains(B), "{text}");
        assert_eq!(text.matches(A).count(), 1);
        assert!(text.find(A) < text.find(B), "{text}");
        let hidden = html.replace(A, &format!("<span hidden>{A}</span>"));
        assert!(!parse(&hidden, "en").text.contains(A));
    }
}
#[test]
fn split_reports() {
    for html in [
        format!("<article><div class='news-description-content'><p>{A}</p><div class='table-wrapper'><table><tr><td><p>{B}</p></td></tr><tr><td><p>{C}</p></td></tr></table></div></div></article>"),
        format!("<article><div class='article-body mt-6'><p>{A}</p></div><div class='ad-slot'></div><div class='article-body'><p>{B}</p><p>{C}</p></div></article>"),
        format!("<div class='news-columns'><section id='news-body'><div class='body-1'><p>{A}</p></div><div class='body-3'><p>{B}</p><p>{C}</p></div></section></div>"),
        format!("<div class='content_builder'><div class='content_wrapper'><span class='fs-large'><p>{A}</p></span></div><div class='content_wrapper'><span class='fs-large'><p>{B}</p><p>{C}</p></span></div></div>"),
    ] {
        let text = parse(&html, "en").text;
        assert!(text.contains(A) && text.contains(B) && text.contains(C), "{text}");
        assert_eq!(text.matches(A).count(), 1);
        assert!(text.find(A) < text.find(B), "{text}");
    }
}

#[test]
fn opener_must_be_unique_and_precede_its_own_story() {
    let offer = "<div class='PortalsOpenerContentPage-content'><div class='MuiTypography-h4'>Unrelated offer</div></div>";
    let quote = offer.replace("Unrelated offer", &format!("„{A}“"));
    let story = format!("<section><p>{B}</p><p>{C}</p></section>");
    let actual = [
        format!("{story}{offer}"),
        format!("{offer}{offer}{story}"),
        format!("<article>{offer}</article><article>{story}</article>"),
        format!("{story}{quote}"),
        format!("<article>{quote}</article><article>{story}</article>"),
        format!("{quote}{quote}{story}"),
    ]
    .map(|inner| parse(&format!("<main>{inner}</main>"), "en").text);
    assert_eq!(actual, std::array::from_fn(|_| format!("{B}\n\n{C}")));
}
