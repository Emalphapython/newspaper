//! Confirm the connection between a selected headline and later prose.
//! Keep the original selection. Only add visible passages in document order.
use super::*;

fn disputed(n: ElementRef, url: &str) -> bool {
    owner_layout::uncertain_source(n, url)
        || owner_layout::comment_markup(n)
        || named(n, "comments")
        || n.attr("data-story-url").is_some_and(|v| v != url)
        || n.attr("data-href").is_some_and(|v| v != url)
        || n.attr("data-author").is_some()
        || n.attr("role") == Some("heading")
}

fn excluded_source(n: ElementRef, url: &str) -> bool {
    n.value().name() == "a" || disputed(n, url)
}

fn fragments(anchor: ElementRef) -> Option<Vec<ElementRef>> {
    let article = |e: ElementRef| e.value().name() == "article" && named(e, "article-body");
    if article(anchor) {
        let parts: Vec<_> = anchor
            .parent()?
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|e| article(*e))
            .take(33)
            .collect();
        return (2..=32).contains(&parts.len()).then_some(parts);
    }
    // Check the winner's immediate children before consulting page metadata.
    let wrapped_list = |n: ElementRef| {
        matches!(n.value().name(), "ul" | "ol")
            && n.child_elements()
                .next()
                .and_then(|li| li.child_elements().next())
                .is_some_and(|e| e.value().name() == "div")
    };
    (anchor.value().name() == "div" && anchor.child_elements().take(64).any(wrapped_list))
        .then(|| vec![anchor])
}

// An editor may wrap each opening paragraph in an article, or nest list
// and table entries below the scoring depth. Require the *entire* visible
// sequence, including the winner, to agree with one canonical report.
// Only passages retained by the normal visibility pass can be selected.
pub(super) fn confirmed_sections(
    rows: &mut [Passage],
    winner: NodeId,
    page: &layout_recovery::Page<'_>,
    heading: ElementRef,
) -> Option<HashSet<NodeId>> {
    let anchor = page.doc.tree.get(winner).and_then(ElementRef::wrap)?;
    let parts = fragments(anchor)?;
    let title = visible_heading(heading, &HashSet::new());
    if page.url.is_empty()
        || rows.len() > 1024
        || anchor
            .ancestors()
            .chain(heading.ancestors())
            .chain(heading.descendants())
            .filter_map(ElementRef::wrap)
            .any(|e| excluded_source(e, page.url))
        || !page.permits_recovery()
        || !page.agrees("og:title", true, |s| s == title)
        || !page.agrees("og:type", true, |s| s == "article")
        || !page.agrees("og:url", true, |s| {
            embedded::permalink(page.url, Some(s)) == s
        })
    {
        return None;
    }
    let embedded::ArticleRecord::Single(Some(raw)) =
        embedded::matching_report(page.doc, &title, page.url)
    else {
        return None;
    };
    // The publisher may supply HTML or plain text with double-escaped
    // quotation marks. Only normalize the copy used for comparison.
    let fragment = Html::parse_fragment(&raw);
    let body =
        normalize(&fragment.root_element().text().collect::<String>()).replace(r#"\""#, "\"");
    let mut rest = body.as_str();
    let mut visible = HashMap::new();
    for (i, p) in rows.iter().enumerate().filter(|(_, p)| p.paragraph) {
        if visible.insert(p.id, i).is_some() {
            return None;
        }
    }
    let mut accepted = HashSet::new();
    let mut cells = Vec::new();
    for part in parts {
        for node in part.descendent_elements() {
            let tag = node.value().name();
            // Existing prose can cite sources. Do not admit a linked card
            // or a new owner inside an otherwise matching section.
            if disputed(node, page.url)
                || node != part && matches!(tag, "article" | "h1")
                || tag == "a" && (part != anchor || part.value().name() != "article")
            {
                return None;
            }
            if tag != "p" && !heading_tag(tag) {
                continue;
            }
            let i = *visible.get(&node.id())?;
            let p = &rows[i];
            rest = rest.trim_start().strip_prefix(&p.text)?;
            accepted.insert(p.id);
            let parent = node.parent().and_then(ElementRef::wrap)?;
            if parent == part {
                continue;
            }
            if part.value().name() != "div" {
                return None;
            }
            if matches!(parent.value().name(), "td" | "th") {
                let row = parent.parent().and_then(ElementRef::wrap)?;
                if row.value().name() != "tr" {
                    return None;
                }
                cells.push((i, row.id()));
            } else if !node
                .ancestors()
                .take(4)
                .take_while(|n| n.id() != winner)
                .any(|n| n.value().as_element().is_some_and(|e| e.name() == "li"))
            {
                return None;
            }
        }
    }
    if !rest.is_empty() {
        return None;
    }
    for (i, group) in cells {
        rows[i].prose_group = Some(group);
    }
    Some(accepted)
}

// Two matching groups can divide the score of a single article. Start
// at the winner so ordinary pages need no extra document-wide search.
pub(super) fn sections(
    rows: &[Passage],
    winner: NodeId,
    page: &layout_recovery::Page<'_>,
) -> Option<HashSet<NodeId>> {
    let group = page.doc.tree.get(winner).and_then(ElementRef::wrap)?;
    if !(4..=128).contains(&rows.len()) || !matches!(group.value().name(), "div" | "section") {
        return None;
    }
    let article = group.parent().and_then(ElementRef::wrap)?;
    if article.value().name() != "article" {
        return None;
    }
    let mut parts = article.child_elements();
    let heading = parts.next()?;
    let left = parts.next()?;
    let mut right = parts.next()?;
    if right.value().name() == "aside"
        || right.value().name() == "div"
            && (named(right, "advertisement") || visibility_attrs(right).declared_promotion)
            && right
                .child_elements()
                .all(|n| n.value().name() == "span" && n.child_elements().next().is_none())
    {
        right = parts.next()?;
    }
    if heading.value().name() != "h1"
        || parts.next().is_some()
        || left.value().name() != right.value().name()
        || left.attr("class") != right.attr("class")
        || ![left, right].contains(&group)
        || [article, left, right].into_iter().any(|e| {
            e.children()
                .any(|n| n.value().as_text().is_some_and(|s| !s.trim().is_empty()))
        })
    {
        return None;
    }

    // Match every direct paragraph to its visible passage, in document order.
    let mut visible = rows.iter().filter(|p| p.score > 0);
    let mut seen = HashSet::new();
    let mut extra = HashSet::new();
    for part in [left, right] {
        // Two otherwise unmarked columns can share any neutral CSS name.
        // Never infer ownership from a class alone.
        if part.value().attrs().any(|(key, _)| key != "class") || excluded_source(part, page.url) {
            return None;
        }
        let mut unlinked = false;
        let mut count = 0;
        for node in part.child_elements() {
            let row = visible.next()?;
            if node.value().name() != "p"
                || row.id != node.id()
                || row.article != Some(article.id())
                || row.body.is_some()
                || !row.text.ends_with(SENTENCE_ENDS)
                || row.text.ends_with("...")
                || row.text.chars().nth(19).is_none()
                || non_story::standalone(&row.text)
                || !seen.insert(row.text.as_str())
                // A reference can link the only figure. Allow plain inline
                // formatting, but no other ownership, access or ad markup.
                || node.descendants().filter_map(ElementRef::wrap).any(|n| {
                    let tag = n.value().name();
                    !matches!(tag, "p" | "a" | "strong" | "em" | "b" | "i" | "span" | "sup" | "sub")
                        || n.value().attrs().any(|(key, _)| tag != "a" || key != "href")
                })
            {
                return None;
            }
            if part.id() != winner {
                extra.insert(row.id);
            }
            unlinked |= row.unlinked;
            count += 1;
        }
        if count < 2 || !unlinked {
            return None;
        }
    }
    if visible.next().is_some() {
        return None;
    }

    // Require the page title and a unique visible H1. A publisher suffix
    // is harmless, but a conflicting social declaration is not.
    let root = page.doc.root_element();
    let url = page.url;
    let segments = HashSet::new();
    let name = visible_heading(heading, &segments);
    name.chars().nth(11)?;
    let title = root
        .child_elements()
        .find(|e| e.value().name() == "head")?
        .child_elements()
        .find(|e| e.value().name() == "title")?;
    let label = normalize(&title.text().collect::<String>());
    if !page.matches_heading(&name, &label)
        || root.descendent_elements().any(|n| match n.value().name() {
            "h1" => n != heading,
            "title" => n != title,
            _ => false,
        })
        || heading
            .ancestors()
            .chain(heading.descendants())
            .filter_map(ElementRef::wrap)
            .any(|e| excluded_source(e, url) || hidden(e, true, &segments, false, false))
        || embedded::conflicting_url(root, url)
        || !page.permits_recovery()
    {
        return None;
    }
    if !page.agrees("og:title", false, |s| s == name)
        || !page.agrees("og:type", false, |s| s == "article")
    {
        return None;
    }
    Some(extra)
}

pub(super) fn continuation(
    rows: &[Passage],
    doc: &Html,
    owner: NodeId,
    headline: &str,
    url: &str,
) -> Option<HashSet<NodeId>> {
    let element = |id| doc.tree.get(id).and_then(ElementRef::wrap);
    let lead = element(owner)?;
    let mut others = rows
        .iter()
        .filter(|p| p.paragraph && p.score > 0 && p.article != Some(owner))
        .filter_map(|p| p.article);
    let next = others.next()?;
    let part = element(next)?;
    if url.is_empty() || part.value().name() != "article" || others.any(|id| id != next) {
        return None;
    }

    let start = rows.iter().position(|p| p.article == Some(next))?;
    let prose: Vec<_> = rows[start..]
        .iter()
        .filter(|p| p.article == Some(next) && p.paragraph && p.unlinked && p.score > 0)
        .collect();
    if prose.len() < 3
        || part
            .descendants()
            .take_while(|n| n.id() != prose[0].id)
            .any(|n| n.value().as_text().is_some_and(|s| !s.trim().is_empty()))
    {
        return None;
    }
    let excluded = |n: ElementRef| excluded_source(n, url);
    if std::iter::once(part)
        .chain(part.ancestors().filter_map(ElementRef::wrap))
        .take_while(|n| *n != lead)
        .any(excluded)
    {
        return None;
    }
    // Adjacent paragraphs often have the same long chain of wrappers.
    let mut checked = HashSet::from([part.id()]);
    for p in &prose {
        let node = element(p.id)?;
        if node.descendent_elements().any(excluded)
            || node
                .ancestors()
                .take_while(|n| checked.insert(n.id()))
                .filter_map(ElementRef::wrap)
                .any(excluded)
        {
            return None;
        }
    }

    let nested = part.ancestors().any(|n| n.id() == owner);
    match embedded::matching_report(doc, headline, url) {
        // The publisher can use a second article element for the body.
        // Decode entities for comparison only. Do not copy from metadata.
        embedded::ArticleRecord::Single(Some(raw))
            if nested && (part.attr("property") == Some("articleBody") || article_body(part)) =>
        {
            let fragment = Html::parse_fragment(&raw);
            let body = normalize(&fragment.root_element().text().collect::<String>());
            let mut remaining = body.as_str();
            for p in &prose {
                remaining = remaining.split_once(p.text.as_str())?.1;
            }
        }
        // Where there is no declared body, require independent evidence
        // of the same column, subject, and speaker across a quotation.
        embedded::ArticleRecord::Single(None) if !nested => {
            let before = rows[..start]
                .iter()
                .rev()
                .find(|p| p.article == Some(owner) && p.paragraph && p.score > 0)?;
            if !resumes_quote(lead, part, headline, &before.text, &prose) {
                return None;
            }
        }
        _ => return None,
    }
    Some(prose.into_iter().map(|p| p.id).collect())
}

fn resumes_quote(
    lead: ElementRef,
    part: ElementRef,
    title: &str,
    intro: &str,
    rows: &[&Passage],
) -> bool {
    fn column(n: ElementRef<'_>) -> Option<ElementRef<'_>> {
        n.parent().and_then(ElementRef::wrap)
    }
    let (Some(first), Some(next)) = (column(lead), column(part)) else {
        return false;
    };
    let same_style = |a: ElementRef, b: ElementRef| {
        a.attr("class")
            .is_some_and(|s| !s.trim().is_empty() && b.attr("class") == Some(s))
    };
    fn main(e: ElementRef<'_>) -> Option<ElementRef<'_>> {
        e.ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "main" || n.attr("role") == Some("main"))
    }
    let Some(region) = main(first) else {
        return false;
    };
    if !same_style(lead, part)
        || !same_style(first, next)
        || main(next) != Some(region)
        || !rows[0].text.starts_with(['“', '„', '«', '「', '"'])
    {
        return false;
    }
    // Only a boundary between the lead and the end of the continuation
    // matters. A headline in an adjacent sidebar does not split the story.
    let mut between = region
        .traverse()
        .skip_while(|edge| !matches!(edge, Edge::Close(n) if n.id() == lead.id()))
        .take_while(|edge| !matches!(edge, Edge::Close(n) if n.id() == part.id()))
        .filter_map(|edge| match edge {
            Edge::Open(n) => ElementRef::wrap(n),
            Edge::Close(_) => None,
        });
    if between.any(|e| {
        let tag = e.value().name();
        e != part && (matches!(tag, "article" | "h1") || heading_tag(tag))
    }) {
        return false;
    }
    // Demand a shared topic in the opening quote, two names from the
    // headline near the start, and a name from the attribution near the end.
    // Without capitalization this heuristic declines to join separate columns.
    fn words(s: &str) -> impl Iterator<Item = &str> {
        s.split(|c: char| !c.is_alphabetic())
            .filter(|w| w.chars().nth(5).is_some())
    }
    let context: HashSet<_> = words(title).chain(words(intro)).collect();
    if !words(&rows[0].text).any(|word| context.contains(word)) {
        return false;
    }
    fn names(s: &str) -> impl Iterator<Item = &str> {
        s.split(|c: char| !c.is_alphabetic())
            .filter(|s| s.starts_with(char::is_uppercase) && s.chars().nth(3).is_some())
    }
    let subject: HashSet<_> = names(title).collect();
    let overlap: HashSet<_> = rows
        .iter()
        .take(3)
        .flat_map(|p| names(&p.text))
        .filter(|w| subject.contains(w))
        .collect();
    let speaker: HashSet<_> = names(intro).filter(|w| !subject.contains(w)).collect();
    overlap.len() >= 2
        && rows
            .iter()
            .rev()
            .take(2)
            .flat_map(|p| names(&p.text))
            .any(|w| speaker.contains(w))
}
