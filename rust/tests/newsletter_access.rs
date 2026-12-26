use emalpha_newspaper::parse;

const PUBLIC: &str =
    "The new project will help residents in the community make payments at the local branch.";
const PRIVATE: &str = "The directors of the bank said they would consider a second location across the river next year.";

#[test]
fn free_newsletter_preserves_public_siblings_of_restricted_blocks() {
    for tag in ["p", "div", "section"] {
        let inner = if tag == "p" {
            PRIVATE.into()
        } else {
            format!("<p>{PRIVATE}</p>")
        };
        for marker in [
            "data-access='premium'",
            "data-access=' RESTRICTED '",
            "inert",
            "data-paid",
            "data-paywall-wrapper='true'",
            "class='subscriber-only'",
        ] {
            let page = format!("<main><article class='hentry category-free-newsletter'><div class='entry-content paid-content'><p>{PUBLIC}</p><{tag} {marker}>{inner}</{tag}></div></article></main>");
            assert_eq!(parse(&page, "en").text, PUBLIC, "{tag} {marker}");
            assert!(
                parse(&page.replace(&format!("<p>{PUBLIC}</p>"), ""), "en")
                    .text
                    .is_empty(),
                "{tag} {marker}"
            );
        }
    }
}

#[test]
fn explicit_access_labels_protect_inner_sections_of_ordinary_stories() {
    for tag in ["div", "section", "p"] {
        let inner = if tag == "p" {
            PRIVATE.into()
        } else {
            format!("<p>{PRIVATE}</p>")
        };
        let page = format!(
            "<article><p>{PUBLIC}</p><{tag} data-access=' Premium '>{inner}</{tag}></article>"
        );
        assert_eq!(parse(&page, "en").text, PUBLIC, "{tag}");
        for class in ["subscriber-only", "subscription-only"] {
            let restricted = page.replace(
                "data-access=' Premium '",
                &format!("class='section {class}'"),
            );
            assert_eq!(parse(&restricted, "en").text, PUBLIC, "{tag} {class}");
        }
        assert!(parse(&page.replace(" Premium ", "free"), "en")
            .text
            .contains(PRIVATE));
    }
}
