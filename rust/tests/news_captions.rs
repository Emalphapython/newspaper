use emalpha_newspaper::parse;
const A:&str="The council opened the new railway after several years of construction and long delays at the site.";
const B: &str =
    "The first train to leave the new station on Wednesday was full of passengers before sunrise.";
const CAP: &str = "Workers inspect packaging before overseas pineapple shipments";
const TITLE: &str = "Council opens railway at sunrise";

#[test]
fn lead_photo_before_section() {
    let html = format!(
        r#"<div class="article-content"><figure><img src="a.jpg"><figcaption>{CAP}</figcaption></figure><h2>Trade in the region</h2><p>{A}</p><p>{B}</p></div>"#
    );
    assert_eq!(parse(&html, "en").text.matches(CAP).count(), 1);
}
#[test]
fn nested_photo_inside_prose() {
    let html = format!(
        r#"<div><p>{A}</p><figure><a href="a.jpg"><img src="a.jpg"></a><figcaption><div>{CAP}</div><div>Credit: Staff</div></figcaption></figure><p>{B}</p></div>"#
    );
    assert_eq!(parse(&html, "en").text.matches(CAP).count(), 1);
}
#[test]
fn post_intro_before_image() {
    let html = format!(
        r#"<title>{TITLE}</title><div class="post--single"><div class="post--info"><div><h2>{TITLE}</h2></div><p>{CAP}.</p></div><div class="post--img"><img src="a.jpg"></div><div class="post--content"><p>{A}</p><p>{B}</p></div></div>"#
    );
    assert!(parse(&html, "en").text.starts_with(CAP));
}
#[test]
fn photographed_article_beats_external_cards() {
    let cards=(0..12).map(|i|format!("<div class='postart'><a href='/other'><h3>Other story {i}</h3></a><p>Foreign report {i}. {A} {B}</p></div>")).collect::<String>();
    let html = format!(
        r#"<title>{TITLE}</title><meta property="og:title" content="{TITLE}"><article class="fulltext"><h1>{TITLE}</h1><p><img alt="{TITLE}">{A}</p><p>{B}</p><p>{CAP}.</p></article><div>{cards}</div>"#
    );
    let text = parse(&html, "en").text;
    assert!(text.contains(CAP));
    assert!(!text.contains("Foreign report"));
}

fn with_external_teasers(story: &str) -> String {
    let cards=(0..12).map(|i|format!("<div class='postart'><a href='/other'><h3>Other story {i}</h3></a><p>Foreign report {i}. {A} {B}...</p></div>")).collect::<String>();
    format!(
        r#"<title>{TITLE}</title><meta property="og:title" content="{TITLE}"><meta property="og:description" content="{A}">{story}<div>{cards}</div>"#
    )
}

#[test]
fn linked_place_name_does_not_break_the_lead() {
    let first = A.replace("railway", "<a href='/city'>railway</a>");
    let page = with_external_teasers(&format!(
        "<div class='markdown'><p>{first}<br><br>{B}<br><br>{A} More details.</p></div>"
    ));
    assert_eq!(
        parse(&page, "en").text,
        format!("{A}\n\n{B}\n\n{A} More details.")
    );
    assert!(!parse(
        &page.replace("<a href='/city'>", "<a hidden href='/city'>"),
        "en"
    )
    .text
    .contains("More details."));
}

#[test]
fn trailing_photos_confirm_the_story() {
    let page = with_external_teasers(&format!(
        r#"<article class="fulltext"><h1>{TITLE}</h1><p>{A}</p><p>{B}</p><p><img alt="{TITLE}"><img alt="{TITLE}"></p></article>"#
    ));
    assert_eq!(parse(&page, "en").text, format!("{A}\n\n{B}"));
    let conflict = page.replacen(&format!("alt=\"{TITLE}\""), "alt='other'", 1);
    assert!(parse(&conflict, "en").text.contains("Foreign report"));
}

#[test]
fn editor_photo_caption_attaches_to_selected_prose_only() {
    let photo = format!("<p><span class='fr-img-caption'><span class='fr-img-wrap'><img src='a.jpg'><span class='fr-inner'>{CAP}</span></span></span></p>");
    let html = format!("<article><p>{A}</p>{photo}<p>{B}</p></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains(&format!("{CAP}\n\n{B}")), "{text}");
    assert_eq!(text.matches(CAP).count(), 1);
    let unrelated = format!("<article><p>{A}</p><p>{B}</p></article><section class='related'><figure><img src='a.jpg'><figcaption>{CAP}</figcaption></figure><p>{B}</p></section>");
    assert!(!parse(&unrelated, "en").text.contains(CAP));
}

#[test]
fn structured_captions_are_not_inserted_twice() {
    for caption in [
        format!("{CAP}<br>Staff Photographer of the Month"),
        format!("<svg><title>Camera Icon</title></svg>{CAP}"),
    ] {
        let html=format!("<article><p>{A}</p><figure><img src='a.jpg'><figcaption>{caption}</figcaption></figure><p>{B}</p></article>");
        let text = parse(&html, "en").text;
        assert_eq!(text.matches(CAP).count(), 1, "{text}");
        assert!(!text.contains("Camera Icon"));
    }
}

#[test]
fn photo_recovery_requires_visible_editorial_media() {
    for (figure, link, caption, expected) in [
        ("", "href='photo.jpg'", "", 1),
        ("", "rel='sponsored'", "", 0),
        ("", "hidden", "", 0),
        ("", "class='premium'", "", 0),
        ("class='sponsored-post'", "", "", 0),
        ("data-sponsored='true'", "", "", 0),
        ("class='unpublished'", "", "", 0),
        ("role='complementary'", "", "", 0),
        ("", "", "class='hidden'", 0),
    ] {
        let html = format!("<article><p>{A}</p><figure {figure}><a {link}><img src='a.jpg'></a><figcaption {caption}>{CAP}</figcaption></figure><p>{B}</p></article>");
        let text = parse(&html, "en").text;
        assert!(text.contains(A) && text.contains(B));
        assert_eq!(text.matches(CAP).count(), expected, "{html}");
    }
}

#[test]
fn photo_visibility_is_based_on_the_image_path() {
    for (media, expected) in [
        ("<img src='a.jpg'><a hidden href='gallery'>View</a>", 1),
        ("<img hidden src='small.jpg'><img src='large.jpg'>", 1),
        ("<div><a rel='sponsored'><img src='ad.jpg'></a></div>", 0),
    ] {
        let html = format!("<article><p>{A}</p><figure>{media}<figcaption>{CAP}<br>Credit</figcaption></figure><p>{B}</p></article>");
        let text = parse(&html, "en").text;
        assert_eq!(text.matches(CAP).count(), expected, "{html}");
        assert_eq!(text.matches("Credit").count(), expected, "{html}");
    }
}

#[test]
fn decorative_gallery_images_can_have_visible_captions() {
    for (attrs, count) in [
        ("aria-hidden='true' role='presentation'", 1),
        ("aria-hidden='true' role='presentation' hidden", 0),
        (
            "aria-hidden='true' role='presentation' style='display:none'",
            0,
        ),
        (
            "aria-hidden='true' role='presentation' class='sponsored'",
            0,
        ),
        ("aria-hidden='true'", 0),
    ] {
        let page = format!("<article><p>{A}</p><figure><button aria-label='Open gallery'><img alt='' src='photo.jpg' {attrs}></button><figcaption>{CAP}</figcaption></figure><p>{B}</p></article>");
        assert_eq!(
            parse(&page, "en").text.matches(CAP).count(),
            count,
            "{attrs}"
        );
    }
}

#[test]
fn sponsored_image_caption_div_is_not_reporting() {
    let page = format!("<article><p>{A}</p><figure><a href='/ad' rel='sponsored'><img src='a.jpg'></a><div class='ImageCaption'>{CAP}</div></figure><p>{B}</p></article>");
    let text = parse(&page, "en").text;
    assert!(text.contains(A) && text.contains(B));
    assert!(!text.contains(CAP));
}
