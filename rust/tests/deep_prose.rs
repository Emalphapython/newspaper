use emalpha_newspaper::parse;
const A:&str="The board of directors has chosen its new chairman after a long consultation with all the members.";
const B: &str =
    "The next meeting will take place in the boardroom on the first Monday of the new year.";
#[test]
fn skills_in_nested_list_items() {
    let html=format!("<article><div><p>{A}</p><p>{B}</p><div><div><ul><li><div><div><p>Sustainable agriculture</p></div></div></li><li><div><div><p>Development finance</p></div></div></li><li hidden><p>Unpublished</p></li></ul></div></div><p>{A}</p><p>{B}</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("Sustainable agriculture")
            && text.contains("Development finance")
            && !text.contains("Unpublished"),
        "{text}"
    );
}
#[test]
fn speaker_details_beside_a_figure() {
    let html=format!("<article><div><p>{A}</p><p>{B}</p><div><figure><img src='profile.jpg'></figure><div><div><p>Chief Executive Officer</p><p>The executive will share the outcomes of the company's career development program.</p></div></div></div><p>{A}</p><p>{B}</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("Chief Executive Officer") && text.contains("outcomes"),
        "{text}"
    );
}
#[test]
fn application_instructions_after_vacancy() {
    let html=format!("<ul><li class='job-description'><div><p>{A}</p><p>{B}</p><p>{A}</p><p>{B}</p></div><h2>Method of Application</h2><div>Interested and qualified? Go to <a href='/apply'>Data Recruitment on datatechrecruit.co.za</a> to apply</div><p>Build a CV now.</p></li></ul>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("Data Recruitment on datatechrecruit.co.za"),
        "{text}"
    );
}

#[test]
fn sidebar_lists_and_promotional_profiles_are_not_part_of_the_article() {
    let html=format!("<article><div><p>{A}</p><p>{B}</p><aside><ul><li><div><div><p>Recommended posts</p></div></div></li></ul></aside><div><figure><img src='company.jpg'></figure><div><div><p>Our company was established over twenty years ago with an initial focus on consumer services.</p><p>Sign up today to receive our latest offers and discounts.</p></div></div></div><p>{A}</p><p>{B}</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains(A) && !text.contains("Recommended posts") && !text.contains("Sign up"),
        "{text}"
    );
}

#[test]
fn solitary_label_beside_an_image_is_not_a_speaker_profile() {
    let html = format!("<article><div><p>{A}</p><p>{B}</p><div><figure><img src='image.jpg'></figure><div><div><p>Publicité</p><div> </div></div></div></div><p>{A}</p><p>{B}</p></div></article>");
    let text = parse(&html, "fr").text;
    assert!(text.contains(A) && !text.contains("Publicité"), "{text}");
}
