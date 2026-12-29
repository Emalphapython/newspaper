//! Short reports that occupy a single column. A heading and its own
//! paragraphs must agree before a competing column can be set aside.
use super::{
    body, bounded, cjk, comment_markup, confirmed, disputed, furniture, heading_tag, label,
    on_topic, title_key, unlinked,
};
use crate::{embedded, owner_layout, Passage};
use scraper::ElementRef;

pub(crate) fn brief_column(
    rows: &[Passage],
    root: ElementRef,
    headings: &[ElementRef],
    title: &str,
    url: &str,
) -> Option<String> {
    let [h] = headings else { return None };
    let owner = h.parent().and_then(ElementRef::wrap)?;
    let page = owner.parent().and_then(ElementRef::wrap)?;
    if rows.len() > 128
        || !matches!(owner.value().name(), "div" | "section" | "main")
        || owner.child_elements().next()? != *h
        || !(page.value().name() == "body"
            || page.value().name() == "div"
                && page.parent()?.value().as_element()?.name() == "body")
    {
        return None;
    }
    let mut peers = page
        .child_elements()
        .filter(|e| *e != owner && !furniture(*e));
    let peer = peers.next();
    if peers.next().is_some()
        || peer.is_some_and(|p| {
            !p.child_elements()
                .next()
                .is_some_and(|n| n.value().name() == "h2")
        })
        || owner.traverse().nth(128).is_some()
    {
        return None;
    }
    // Allow a publisher suffix. Do not resolve conflicting headlines by
    // stripping away significant punctuation, numbers or combining marks.
    let name = bounded(*h);
    let suffix = title.strip_prefix(&name)?.trim_start();
    if !suffix.is_empty() && !suffix.starts_with(['|', '-', '–', '—', '»', '·'])
        || embedded::unique_meta(root, url, "og:title")? != name
        || embedded::conflicting_url(root, url)
        || owner
            .ancestors()
            .chain(owner.descendants())
            .filter_map(ElementRef::wrap)
            .any(|n| {
                owner_layout::uncertain_source(n, url)
                    || n.attr("data-story-url").is_some_and(|v| v != url)
                    || comment_markup(n)
                    || label(n, &["teaser", "summary", "card", "preview"])
                    || matches!(n.value().name(), "article" | "figure")
                    || heading_tag(n.value().name())
            })
    {
        return None;
    }
    let key = confirmed(*h)?;
    let mut lines = Vec::new();
    let mut parents = Vec::new();
    for p in rows.iter().filter(|p| p.groups.contains(&owner.id())) {
        if !p.paragraph || !p.unlinked || p.score == 0 || p.text.len() > 1024 {
            return None;
        }
        parents.push(p.groups.first()?);
        lines.push(p.text.clone());
    }
    if lines.is_empty() {
        // Short unspaced sentences in bare divs do not reach paragraph
        // scoring. Only read direct plain text, never a nested or hidden node.
        for n in owner.child_elements().skip(1) {
            if n.value().name() != "div"
                || n.value().attrs().next().is_some()
                || n.child_elements().next().is_some()
            {
                return None;
            }
            let text = bounded(n);
            if text.chars().nth(39).is_some() || text.chars().filter(|c| cjk(*c)).nth(11).is_none()
            {
                return None;
            }
            lines.push(text);
        }
    } else if owner
        .descendent_elements()
        .filter(|e| e.value().name() == "p")
        .count()
        != lines.len()
        || peer.is_none() && parents.windows(2).all(|p| p[0] == p[1])
    {
        // Leave ordinary unsplit paragraphs with the normal scorer.
        return None;
    }
    if !(2..=4).contains(&lines.len())
        || lines[0] == lines[1]
        || lines.iter().any(|s| {
            !s.ends_with(crate::SENTENCE_ENDS)
                || s.ends_with("...")
                || crate::standalone_widget(s)
                || crate::non_story::standalone(s)
        })
    {
        return None;
    }
    let mut text = lines.join("\n\n");
    let opening = title_key(&lines.join(" "));
    if !on_topic(&key, &opening, true) {
        return None;
    }
    let outside = rows
        .iter()
        .filter(|p| p.score > 0 && !p.groups.contains(&owner.id()));
    match peer {
        Some(p) => {
            let content = peer_content(p, root, outside, &lines, &key)?;
            // A subheading can introduce another aspect of the same story,
            // without repeating the opening. Favour document order within a
            // declared body or contiguous unmarked sections with a shared
            // headline stem. Otherwise require two corroborating lines.
            let continuation = body(page)
                || (owner.value().attrs().next().is_none()
                    && p.value().attrs().next().is_none()
                    && key.split_whitespace().any(|word| {
                        let stem = word.chars().take(6).collect::<String>();
                        stem.chars().count() == 6
                            && content.split_whitespace().any(|w| w.starts_with(&stem))
                    }))
                || (lines
                    .iter()
                    .take(2)
                    .all(|s| on_topic(&title_key(s), &content, true))
                    && (key.chars().any(cjk) || super::shared_phrase(&opening, &content)));
            if crate::next_element(owner) == Some(p)
                && owner.value().name() == p.value().name()
                && !owner_layout::uncertain_source(p, url)
                && p.attr("data-story-url").is_none_or(|v| v == url)
                && !label(p, &["card", "teaser", "preview"])
                && continuation
            {
                // Keep only the already visible heading and its direct, scored
                // paragraphs. A nested panel cannot inherit this connection.
                let mut passages = rows.iter().filter(|row| row.groups.contains(&p.id()));
                for (i, n) in p.child_elements().enumerate() {
                    let row = passages.next()?;
                    if row.id != n.id()
                        || !row.unlinked
                        || i > 0 && (row.score == 0 || !super::prose(n))
                    {
                        return None;
                    }
                    text.push_str("\n\n");
                    text.push_str(&row.text);
                }
            }
        }
        None if outside.count() != 0 => return None,
        None => (),
    }
    Some(text)
}

fn plain(n: ElementRef) -> bool {
    n.child_elements().next().is_none() && n.value().attrs().next().is_none()
}

fn ungrouped_text(n: ElementRef) -> bool {
    n.children()
        .any(|c| c.value().as_text().is_some_and(|s| !s.trim().is_empty()))
}

impl super::Page<'_> {
    fn plain_lead(
        &self,
        h: ElementRef,
        column: ElementRef,
        p: ElementRef,
        other: Option<ElementRef>,
    ) -> Option<String> {
        let article = h.parent().and_then(ElementRef::wrap)?;
        let mut marks = column.value().attrs();
        let ("class" | "id", mark) = marks.next()? else {
            return None;
        };
        if marks.next().is_some()
            || article.value().name() != "article"
            || !matches!(column.value().name(), "div" | "section")
            || !super::layout_label(column, mark)
            || mark.split(['-', '_']).any(|s| {
                !super::layout_label(column, s)
                    && !s.eq_ignore_ascii_case("story")
                    && !s.eq_ignore_ascii_case("layout")
            })
            || [h, p]
                .iter()
                .any(|n| !plain(*n) || n.text().flat_map(str::chars).nth(511).is_some())
            || !super::paragraph(p)
            || ungrouped_text(article)
            || ungrouped_text(column)
            || article
                .value()
                .attrs()
                .any(|(k, _)| !matches!(k, "dir" | "lang"))
        {
            return None;
        }
        let line = bounded(p);
        self.plain_report(h, article, &line, other)?;
        (line.ends_with(crate::SENTENCE_ENDS)
            && !crate::public_previews::service_prompt(&line)
            && !crate::non_story::standalone(&line)
            && self.confirms_lead(&bounded(h), &line)
            && !self
                .doc
                .root_element()
                .descendent_elements()
                .any(embedded::structured_script)
            && self.permits_label(column))
        .then_some(line)
    }

    // A summary in its own block can be repeated at the start of the full
    // story. Only admit a single uninterrupted column of plain prose.
    pub(super) fn repeated_summary(
        &self,
        article: ElementRef,
        column: ElementRef,
        rows: &[ElementRef],
    ) -> Option<()> {
        let [first, _, _, ..] = rows else { return None };
        let mut children = article.child_elements();
        let (h, deck) = (children.next()?, children.next()?);
        let p = deck.child_elements().next()?;
        if h.value().name() != "h1"
            || !children.eq([column])
            || !matches!(deck.value().name(), "div" | "section")
            || deck.value().attrs().next().is_some()
            || !deck.child_elements().eq([p])
            || ungrouped_text(deck)
            || !column.child_elements().eq(rows.iter().copied())
            || !rows.iter().copied().all(plain)
            || first.text().flat_map(str::chars).nth(511).is_some()
            || bounded(*first) != self.plain_lead(h, column, p, None)?
            || !self.permits_verified_preview()
        {
            return None;
        }
        // A repeated introduction cannot reconcile competing figures or
        // two editions differing only in a clause of the same sentence.
        let title = bounded(h);
        let line = bounded(*first);
        let key = title_key(&line);
        if !on_topic(&title_key(&title), &key, true)
            || !super::corroborated_brief(&title, &title_key(&title), &line, false)
            || rows[1..]
                .iter()
                .any(|r| super::shared_phrase(&key, &title_key(&bounded(*r))))
            || bounded(rows[1]) == bounded(rows[2])
        {
            return None;
        }
        self.copies.get_or_init(|| (p.id(), first.id()));
        Some(())
    }

    // With no selected passages, a visible lead may share a layout with
    // another story. Confirm the plain paragraph itself, never its neighbour.
    fn isolated_lead(&self, h: ElementRef, title: &str) -> Option<String> {
        let article = h.parent().and_then(ElementRef::wrap)?;
        let column = crate::next_element(h)?;
        let mut children = column.child_elements();
        let (p, other) = (children.next()?, children.next()?);
        let mut attrs = other.value().attrs();
        let ("data-article-url" | "data-story-url" | "data-post-url", href) = attrs.next()? else {
            return None;
        };
        if attrs.next().is_some()
            || children.next().is_some()
            || !article.child_elements().eq([h, column])
            || !matches!(other.value().name(), "div" | "section" | "article")
            || other.traverse().nth(2048).is_some()
            || other
                .child_elements()
                .any(|n| n.value().name() != "p" || !plain(n))
        {
            return None;
        }
        let request = url::Url::parse(self.url).ok()?;
        let target = request.join(href).ok()?;
        if !(href.starts_with('/') || href.starts_with("https://") || href.starts_with("http://"))
            || target.origin() != request.origin()
            || target.path().trim_end_matches('/') == request.path().trim_end_matches('/')
            || title != bounded(h)
        {
            return None;
        }
        self.plain_lead(h, column, p, Some(other))
    }

    // One reported paragraph can lose to a longer notice directly after
    // the article. Restore the corroborated paragraph without dropping the
    // existing output. An unlabeled notice may itself be a correction.
    pub(crate) fn brief_body(
        &self,
        rows: &[Passage],
        h: ElementRef,
        title: &str,
    ) -> Option<(String, Option<String>)> {
        if rows.is_empty() {
            return self.isolated_lead(h, title).map(|lead| (lead, None));
        }
        let article = h
            .ancestors()
            .take(2)
            .filter_map(ElementRef::wrap)
            .find(|a| crate::named(*a, "article"))?;
        let panel = crate::next_element(article)?;
        if rows.len() > 128 || panel.value().name() != "div" || body(panel) {
            return None;
        }
        let note = rows
            .iter()
            .find(|p| p.id == panel.id() && !p.paragraph && p.unlinked && p.score > 0)?;
        let mut columns = article.child_elements().filter(|e| body(*e));
        let column = columns.next()?;
        let mut paragraphs = rows
            .iter()
            .filter(|p| p.paragraph && p.score > 0)
            .filter_map(|p| {
                let n = self.doc.tree.get(p.id).and_then(ElementRef::wrap)?;
                super::paragraph(n).then_some((p, n))
            });
        let (line, node) = paragraphs.next()?;
        let heading = bounded(h);
        let tail = title.strip_prefix(&heading)?.trim_start();
        if columns.next().is_some()
            || paragraphs.next().is_some()
            || !line.groups.contains(&column.id())
            || !line.sentence
            || !line.unlinked
            || line.text.len() > 1024
            || note.text.len() > 2048
            || note.text.chars().any(char::is_numeric)
            || heading.chars().nth(5).is_none()
            || !tail.is_empty() && !tail.starts_with(['_', '|', '-', '–', '—'])
            || !unlinked(h)
            || h.ancestors()
                .chain(node.ancestors())
                .chain(node.descendants())
                .filter_map(ElementRef::wrap)
                .any(|n| {
                    owner_layout::disputed_report(n, self.url)
                        || label(n, &["teaser", "summary", "card", "preview"])
                })
        {
            return None;
        }
        let key = title_key(&heading);
        (on_topic(&key, &title_key(&line.text), false)
            && !on_topic(&key, &title_key(&note.text), true)
            && super::corroborated_brief(&heading, &key, &line.text, false)
            && self.agrees("og:title", false, |v| v == heading)
            && self.agrees("og:type", false, |v| v == "article")
            && !embedded::conflicting_url(self.doc.root_element(), self.url))
        .then(|| {
            // A notice can split the article. Preserve a one-line update
            // immediately following it in another explicitly marked body.
            let update = crate::next_element(panel)
                .filter(|n| body(*n))
                .and_then(|part| {
                    let mut children = part.child_elements();
                    let correction = children.next()?;
                    if children.next().is_some()
                        || correction.value().name() != "p"
                        || correction.child_elements().next().is_some()
                        || part
                            .descendants()
                            .filter_map(ElementRef::wrap)
                            .any(|n| owner_layout::disputed_report(n, self.url))
                    {
                        return None;
                    }
                    let content = crate::normalize(&correction.text().collect::<String>());
                    (content.ends_with(crate::SENTENCE_ENDS)
                        && content.chars().any(char::is_numeric))
                    .then_some(content)
                });
            (line.text.clone(), update)
        })
    }
}

// An ordinary subheading is not a story boundary. Check the second
// column against its own headline and against the primary report.
fn peer_content<'a>(
    peer: ElementRef,
    root: ElementRef,
    outside: impl Iterator<Item = &'a Passage>,
    lines: &[String],
    key: &str,
) -> Option<String> {
    let other = peer.child_elements().next()?;
    if !matches!(peer.value().name(), "article" | "div" | "section")
        || body(peer)
        || peer.child_elements().any(body)
        || disputed(peer)
        || !unlinked(other)
    {
        return None;
    }
    let other_key = title_key(&bounded(other));
    other_key.chars().nth(5)?;
    let description = crate::open_graph(root, "og:description");
    let mut prose = Vec::new();
    for p in outside {
        if p.body.is_some()
            || !p.groups.contains(&peer.id())
            || description == Some(p.text.as_str())
            || lines.iter().any(|line| p.text.contains(line))
        {
            return None;
        }
        if p.id != other.id() && p.unlinked && p.sentence && p.paragraph && prose.len() < 6 {
            prose.push(p.text.chars().take(256).collect::<String>());
        }
    }
    let content = title_key(&prose.join(" "));
    (prose.len() >= 2
        && on_topic(&other_key, &content, true)
        && !on_topic(key, &other_key, true)
        && !on_topic(key, &content, true))
    .then_some(content)
}
