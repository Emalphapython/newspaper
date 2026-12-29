//! Confirm the connection between a selected headline and later prose.
//! Keep the original selection. Only add visible passages in document order.
use super::*;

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
    let excluded = |n: ElementRef| {
        owner_layout::uncertain_source(n, url)
            || owner_layout::comment_markup(n)
            || named(n, "comments")
            || n.attr("data-story-url").is_some_and(|v| v != url)
            || n.attr("data-href").is_some_and(|v| v != url)
            || n.attr("data-author").is_some()
            || n.attr("role") == Some("heading")
            || n.value().name() == "a"
    };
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
