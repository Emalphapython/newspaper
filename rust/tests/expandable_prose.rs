use emalpha_newspaper::parse;
#[test]
fn expand_control_targets_story_not_unrelated_panel() {
    let a = "The city has opened its first public library in the centre of the new district.";
    let b = "The project will serve thousands of students in the area every year.";
    let html = format!(
        r#"<article><p>{a}</p><div onclick="var el=document.getElementById('story');var open=el.style.display==='none';el.style.display=open?'block':'none';">Read full story</div><div id="story" style="display:none"><h2>New library</h2><p>{b}</p><p>{a}</p></div></article>"#
    );
    let v = parse(&html, "en").text;
    assert!(v.contains(b), "{v}");
    assert!(!parse(&html.replace("Id('story')", "Id('other')"), "en")
        .text
        .contains(b));
}
#[test]
fn prefer_completed_sentence_to_clipped_preview() {
    let prefix="The report shows that the economy has been expanding at a slower pace than expected for several years.";
    let full = format!("{prefix} This is one of the lowest rates in Latin America.");
    let html=format!("<article><p>{prefix} This is one of the lowest rates in Lat?...</p><div><div>{full} <a href='/source'>Read more</a></div></div></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains(&full) && !text.contains("Lat?..."), "{text}");
}

#[test]
fn email_signup_inside_story() {
    let a = "The city has opened its first public library in the centre of the new district.";
    let b = "The project will serve thousands of students in the area every year.";
    let html=format!("<article><p>{a}</p><div data-btn='Subscribe now'><div>Get a summary of the latest stories delivered to your inbox every day.</div><div><input type='email'><button>Subscribe now</button></div></div><p>{b}</p></article>");
    assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}"));
}
