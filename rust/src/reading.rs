//! Legacy content editors can split one report into several paragraphs
//! inside a page form. Keep article selection local to the declared column.
use super::{
    heading_tag, id_or_class, named, next_element, normalize, owner_layout, public_previews,
    ElementRef, HashSet, NodeId, SENTENCE_ENDS,
};

pub(super) fn region(e: ElementRef) -> bool {
    e.value().name() == "div"
        && id_or_class(e)
            .flat_map(str::split_ascii_whitespace)
            .any(|v| {
                v.eq_ignore_ascii_case("v_news_content")
                    || v.eq_ignore_ascii_case("arti_txt")
                    || v.eq_ignore_ascii_case("detail-body")
                        && named(e, "para")
                        && e.parent()
                            .and_then(ElementRef::wrap)
                            .is_some_and(|p| named(p, "board-detail"))
            })
}

// Group single-paragraph wrappers, not neighboring panels with their own prose.
pub(super) fn column(editor: ElementRef) -> bool {
    if !region(editor) {
        return false;
    }
    let mut group = editor;
    while let Some(child) = group.child_elements().next() {
        if child.value().name() != "div" || next_element(child).is_some() {
            break;
        }
        group = child;
    }
    let mut lines = HashSet::new();
    for child in group.child_elements() {
        if child.value().name() != "div" {
            continue;
        }
        if let Some(line) = child.child_elements().next() {
            if line.value().name() != "p" || next_element(line).is_some() {
                return false;
            }
            let text = normalize(&line.text().collect::<String>());
            if !text.contains(SENTENCE_ENDS)
                || public_previews::service_prompt(&text)
                || !lines.insert(text)
            {
                return false;
            }
        }
    }
    lines.len() >= 2
        && editor
            .descendent_elements()
            .all(|n| match n.value().name() {
                "div" if n != editor => n.value().attrs().next().is_none(),
                "div" | "p" | "span" | "strong" | "b" | "em" | "i" | "br" | "img" => {
                    !owner_layout::uncertain_source(n, "") && n.attr("data-story-url").is_none()
                }
                _ => false,
            })
}

// A form can contain a separate linked story. Give the verified column
// its own score without reopening the form, other panels or their controls.
pub(super) fn form_column(form: ElementRef, url: &str) -> Option<NodeId> {
    if form.value().attrs().next().is_some()
        || form
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|p| owner_layout::article_conflict(p, url) || named(p, "feed"))
    {
        return None;
    }
    let editor = form.child_elements().next()?;
    if next_element(editor).is_some()
        || !region(editor)
        || owner_layout::uncertain_source(editor, url)
    {
        return None;
    }
    if column(editor) {
        return Some(editor.id());
    }
    let panel = editor.child_elements().next()?;
    let next = next_element(panel)?;
    if panel.value().name() != "div" || panel.value().attrs().next().is_some() {
        return None;
    }
    if panel
        .descendent_elements()
        .any(|n| owner_layout::uncertain_source(n, url))
    {
        return None;
    }
    panel
        .descendent_elements()
        .filter(|n| n.value().name() == "p" && n.text().flat_map(str::chars).nth(59).is_some())
        .nth(1)?;
    // Compare paths conservatively. A fragment, tracking parameter, later
    // page or attachment can lead back to this story.
    let other = |href: &str| {
        let path = href
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('/');
        if !path.starts_with('/') || path.starts_with("//") || path.contains('.') {
            return false;
        }
        url.is_empty()
            || url::Url::parse(url).is_ok_and(|request| {
                let here = request.path().trim_end_matches('/');
                here != path
                    && !path
                        .strip_prefix(here)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
    };
    if next.attr("data-article-id").is_some() || next.attr("itemid").is_some_and(other) {
        return Some(panel.id());
    }
    let link = next.child_elements().next()?;
    if !heading_tag(next.value().name())
        || link.value().name() != "a"
        || link.attr("rel").is_some()
        || next
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .any(|p| p.value().name() != "p" || owner_layout::uncertain_source(p, url))
    {
        return None;
    }
    let separate = link.text().eq(next.text()) && other(link.attr("href")?);
    Some(if separate { panel.id() } else { editor.id() })
}

// Skip a withheld branch on retry. Do not discard its public siblings.
pub(super) fn withheld(e: ElementRef) -> bool {
    let withheld = |node: ElementRef| {
        matches!(
            node.attr("data-status"),
            Some("private" | "draft" | "deleted")
        ) || ["data-private", "data-members-only", "data-draft"]
            .into_iter()
            .any(|key| matches!(node.attr(key), Some("true" | "1")))
    };
    let mut ancestors = e.ancestors().filter_map(ElementRef::wrap);
    if e.value().name() == "form" {
        withheld(e) || ancestors.any(|n| withheld(n) || named(n, "feed"))
    } else {
        withheld(e) && ancestors.any(|p| p.value().name() == "form")
    }
}

// Some content systems use a form for page navigation. Keep suppressing
// the form itself and accept only a labeled reading region inside it.
pub(super) fn form(form: ElementRef) -> bool {
    let mut reading = false;
    for e in form.descendants().filter_map(ElementRef::wrap) {
        match e.value().name() {
            "input" if e.attr("type") != Some("hidden") => return false,
            "select" | "textarea" => return false,
            _ => reading |= region(e),
        }
    }
    reading
}
