//! Suppress competing panels before scoring so visible reporting can win.
use super::{article_body, named, ElementRef, Passage};

pub(super) fn image_tools(e: ElementRef, token: &str) -> bool {
    // Image sharing scripts sometimes decorate the entire reading surface.
    // Only exempt that class, never sibling ad/share tokens or hidden content.
    if !token.contains("share") || e.value().name() != "div" {
        return false;
    }
    let class = token.replace('-', "_");
    let name = class.strip_prefix("js_").unwrap_or(&class);
    matches!(
        name,
        "img_share_area" | "image_share_area" | "image_share_wrapper" | "img_share_wrapper"
    ) && e.child_elements().any(|child| {
        article_body(child)
            || child.value().name() == "main"
            || named(child, "main_content")
            || named(child, "main-content")
    })
}

fn quote(row: &str) -> bool {
    if row.len() > 128 || !row.ends_with('%') {
        return false;
    }
    let mut numbers = 0;
    let mut labels = 0;
    for part in row.split_whitespace() {
        if part.bytes().any(|b| b.is_ascii_digit())
            && part
                .bytes()
                .all(|b| b.is_ascii_digit() || b"+-.,%".contains(&b))
        {
            numbers += 1;
        } else {
            labels += 1;
        }
    }
    numbers >= 3 && (1..=3).contains(&labels)
}

// A carousel can repeat a sequence of quotes to simulate infinite scrolling.
// Keep a single non-repeating table and any adjoining analysis.
fn carousel(rows: &[Passage]) -> bool {
    if rows.len() < 4 {
        return false;
    }
    let Some(period) = rows[1..]
        .iter()
        .position(|p| p.text == rows[0].text)
        .map(|i| i + 1)
    else {
        return false;
    };
    period >= 2
        && rows.len() % period == 0
        && rows
            .iter()
            .skip(period)
            .zip(rows)
            .all(|(a, b)| a.text == b.text)
}

// A list of headlines followed by long unlinked summaries can outweigh the
// entire report. Only drop a separate list after a substantial marked body.
fn teaser_list(rows: &[Passage], doc: &scraper::Html) -> bool {
    if rows.len() < 3 {
        return false;
    }
    let mut urls = std::collections::HashSet::new();
    for row in rows {
        let Some(item) = doc.tree.get(row.id).and_then(ElementRef::wrap) else {
            return false;
        };
        if item.value().name() != "li" {
            return false;
        }
        let Some(link) = item
            .child_elements()
            .filter(|c| c.value().name() == "dl")
            .flat_map(|dl| dl.child_elements())
            .filter(|c| c.value().name() == "dt")
            .flat_map(|dt| dt.child_elements())
            .find(|c| c.value().name() == "a")
            .and_then(|a| a.attr("href"))
        else {
            return false;
        };
        if link.is_empty() || link.starts_with('#') {
            return false;
        }
        urls.insert(link);
    }
    urls.len() >= 3
}

pub(super) fn filter(rows: &mut Vec<Passage>, doc: &scraper::Html) {
    let mut marked = None;
    let mut substantial = false;
    let mut i = 0;
    let mut removed = Vec::new();
    while i < rows.len() {
        let start = i;
        let s = &rows[i].text;
        if !substantial
            && rows[i].unlinked
            && rows[i].paragraph
            && rows[i].score > 0
            && s.len() >= 60
        {
            if let Some(id) = rows[i].body {
                if marked == Some(id) {
                    substantial = true;
                } else if doc
                    .tree
                    .get(id)
                    .and_then(ElementRef::wrap)
                    .is_some_and(article_body)
                {
                    marked = Some(id);
                }
            }
        }
        let teaser = |p: &Passage| p.body.is_none() && !p.unlinked && p.paragraph;
        if substantial && teaser(&rows[i]) {
            i += 1;
            while i < rows.len()
                && teaser(&rows[i])
                && rows[i].groups.first() == rows[start].groups.first()
            {
                i += 1;
            }
            if teaser_list(&rows[start..i], doc) {
                removed.push(start..i);
            }
        } else if quote(s) {
            i += 1;
            while i < rows.len() && quote(&rows[i].text) {
                i += 1;
            }
            if carousel(&rows[start..i]) {
                removed.push(start..i);
            }
        } else if s == "Copyright Notice"
            && rows.get(i + 1).is_some_and(|p| {
                p.groups.first() == rows[i].groups.first()
                    && p.text.len() < 768
                    && p.text.starts_with("This asset")
                    && p.text.contains("not verified or endorsed")
                    && p.text.contains("media customers")
            })
        {
            i += 2;
            removed.push(start..i);
        } else {
            i += 1;
        }
    }
    if removed.is_empty() {
        return;
    }
    let mut rejected = removed.into_iter().flatten().peekable();
    let mut index = 0;
    rows.retain(|_| {
        let keep = rejected.next_if_eq(&index).is_none();
        index += 1;
        keep
    });
}

// Some live pages interleave updates to one report with independent stories.
// Require distinct timestamped updates whose permalinks identify both the
// parent story and the update. Reuse only already screened visible paragraphs.
pub(super) fn updates(rows: &[Passage], doc: &scraper::Html, request: &str) -> Option<String> {
    let page = url::Url::parse(request).ok()?;
    let canonical = url::Url::parse(super::open_graph(doc.root_element(), "og:url")?).ok()?;
    if page.origin() != canonical.origin()
        || page.path().rsplit_once('/').map(|v| v.0)
            != canonical.path().rsplit_once('/').map(|v| v.0)
    {
        return None;
    }
    let key = page
        .path()
        .trim_end_matches('/')
        .rsplit(['/', '-'])
        .next()?;
    if canonical
        .path()
        .trim_end_matches('/')
        .rsplit(['/', '-'])
        .next()
        != Some(key)
        || key.len() < 5
        || !key.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mut ids = std::collections::HashSet::new();
    let mut owner = None;
    let mut copy = Vec::new();
    let mut last = None;
    for p in rows
        .iter()
        .filter(|p| p.paragraph && p.score > 0 && p.article.is_some())
    {
        let node = doc.tree.get(p.id).and_then(ElementRef::wrap)?;
        if node.value().name() != "p"
            || !node
                .parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|e| named(e, "event-body"))
        {
            continue;
        }
        let Some(event) = node
            .ancestors()
            .take(6)
            .filter_map(ElementRef::wrap)
            .find(|e| named(*e, "event"))
        else {
            continue;
        };
        if last != Some(event.id()) {
            let id = event.attr("data-id")?;
            if !id.bytes().all(|b| b.is_ascii_digit()) || id.is_empty() {
                return None;
            }
            let mut timed = false;
            let mut link = None;
            for child in event.descendants().take(80).filter_map(ElementRef::wrap) {
                timed |= child.value().name() == "time" && child.attr("datetime").is_some();
                if child.value().name() == "a" && named(child, "event-link") {
                    link = page.join(child.attr("href")?).ok();
                    break;
                }
            }
            let url = link?;
            let mut parts = url.path_segments()?.rev();
            if !timed
                || url.origin() != page.origin()
                || parts.next()?.rsplit('-').next() != Some(id)
                || parts.next() != Some(key)
            {
                continue;
            }
            if owner.is_some() && owner != p.article || !ids.insert(id) {
                return None;
            }
            owner = p.article;
            last = Some(event.id());
        }
        copy.push(p.text.as_str());
    }
    (ids.len() >= 3).then(|| copy.join("\n\n"))
}
