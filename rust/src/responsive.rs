//! A publisher can repeat the opening for two viewport sizes before the
//! remaining paragraphs. Score one copy with the continuation, using only
//! prose which has already passed the ordinary visibility checks.
use super::{
    next_element, restricted_region, unrelated_detail, visibility_attrs, ElementRef, Html, NodeId,
    Passage,
};

fn column(e: ElementRef<'_>) -> bool {
    let rejected = |n| restricted_region(n) || unrelated_detail(n) || visibility_attrs(n).withheld;
    e.value().name() == "div"
        && e.child_elements()
            .all(|c| matches!(c.value().name(), "p" | "img"))
        && !e
            .descendants()
            .skip(1)
            .filter_map(ElementRef::wrap)
            .any(|n| {
                !matches!(
                    n.value().name(),
                    "p" | "br" | "img" | "b" | "em" | "span" | "strong" | "i"
                ) || rejected(n)
            })
        && !e
            .ancestors()
            .chain(std::iter::once(*e))
            .filter_map(ElementRef::wrap)
            .any(rejected)
}

struct Sections {
    duplicate: NodeId,
    lead: NodeId,
    body: NodeId,
    overlap: usize,
}

fn pair(rows: &[Passage], doc: &Html) -> Option<Sections> {
    let mut blocks = rows
        .chunk_by(|a, b| a.groups.first() == b.groups.first())
        .filter_map(|group| {
            let p = group.first()?;
            if !p.paragraph || p.body.is_some() || p.article.is_none() {
                return None;
            }
            let e = ElementRef::wrap(doc.tree.get(*p.groups.first()?)?)?;
            let bp = e
                .value()
                .classes()
                .find_map(|s| s.strip_suffix(":hidden"))?;
            Some((e, bp, group))
        });
    let (a, first, left) = blocks.next()?;
    let (b, second, right) = blocks.next()?;
    if blocks.next().is_some()
        || a.parent() != b.parent()
        || !(first.strip_prefix("max-") == Some(second)
            || second.strip_prefix("max-") == Some(first))
    {
        return None;
    }
    let tail = next_element(b)?;
    for key in ["data-article-id", "itemid", "data-page-url", "data-url"] {
        if a.attr(key) != b.attr(key) || b.attr(key) != tail.attr(key) {
            return None;
        }
    }
    if ![a, b, tail].into_iter().all(column) {
        return None;
    }
    let owner = left[0].article;
    let prose = |p: &Passage| p.paragraph && p.unlinked && p.body.is_none() && p.article == owner;
    let rest: Vec<_> = rows
        .iter()
        .filter(|p| p.groups.first() == Some(&tail.id()))
        .collect();
    if !left.iter().chain(right).all(prose)
        || !rest.iter().all(|p| prose(p))
        || !left
            .iter()
            .map(|p| &p.text)
            .eq(right.iter().map(|p| &p.text))
        || !left.iter().any(|p| p.text != left[0].text)
        || left.iter().filter(|p| p.score > 0).nth(1).is_none()
        || rest.iter().filter(|p| p.score > 0).nth(1).is_none()
    {
        return None;
    }
    // A summary can separate the two copies. Extra sections outside that
    // gap make the boundaries ambiguous. Keep ordinary selection in that case.
    let mut between = false;
    let mut summary = false;
    // A short context label above a row of links is not another report.
    for p in rows
        .iter()
        .filter(|p| prose(p) && (p.score > 0 || p.sentence))
    {
        let id = *p.groups.first()?;
        if id == a.id() {
            between = true;
        } else if id == b.id() {
            between = false;
        } else if id != tail.id() {
            if !between || summary {
                return None;
            }
            summary = true;
        }
    }
    // Avoid deleting editorial repetition later in the story. Match only
    // an exact suffix of the opening repeated at the very start of the body.
    let overlap = right
        .iter()
        .position(|p| p.text == rest[0].text)
        .map(|i| &right[i..])
        .filter(|end| {
            end.iter()
                .map(|p| &p.text)
                .eq(rest.iter().take(end.len()).map(|p| &p.text))
        })
        .map_or(0, |end| end.len());
    Some(Sections {
        duplicate: a.id(),
        lead: b.id(),
        body: tail.id(),
        overlap,
    })
}

pub(super) fn group(rows: &mut Vec<Passage>, doc: &Html) {
    let Some(mut parts) = pair(rows, doc) else {
        return;
    };
    rows.retain_mut(|p| {
        let Some(&id) = p.groups.first() else {
            return true;
        };
        if id == parts.duplicate {
            return false;
        }
        if id == parts.body && parts.overlap > 0 {
            parts.overlap -= 1;
            return false;
        }
        if id == parts.lead || id == parts.body {
            p.body = Some(parts.body);
        }
        true
    });
}
