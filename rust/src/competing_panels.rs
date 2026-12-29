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

// A link stretched over a card can be an empty sibling of its headline.
// The text scorer would otherwise count every headline as unlinked prose.
pub(super) fn headline_cards(panel: ElementRef) -> bool {
    let mut destinations = std::collections::HashSet::new();
    for card in panel.child_elements() {
        let Some(href) = card
            .child_elements()
            .find(|e| e.value().name() == "a" && e.text().all(|t| t.trim().is_empty()))
            .and_then(|a| a.attr("href"))
            .map(str::trim)
        else {
            return false;
        };
        if !(href.starts_with('/') || href.starts_with("https://") || href.starts_with("http://")) {
            return false;
        }
        let mut headline = false;
        for e in card.descendent_elements() {
            let tag = e.value().name();
            // Keep a numbered report with section headings and footnotes.
            // A time or byline can also appear in a headline card.
            if tag == "article"
                || article_body(e)
                || tag == "p" && e.text().flat_map(str::chars).nth(39).is_some()
            {
                return false;
            }
            headline |= super::heading_tag(tag);
        }
        if !headline {
            return false;
        }
        if destinations.len() < 3 {
            destinations.insert(
                href.split(['?', '#'])
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches('/'),
            );
        }
    }
    destinations.len() >= 3
}

// Tabs can put a full methodology or directory next to the report. Only
// resolve that competition when the one visible headline and substantial
// reporting are together inside the one selected pane.
pub(super) fn article_tab(
    rows: &mut Vec<Passage>,
    doc: &scraper::Html,
    h: ElementRef,
    title: &str,
    url: &str,
) {
    let mut parents = h.ancestors().filter_map(ElementRef::wrap);
    let Some(article) = parents.find(|e| e.value().name() == "article") else {
        return;
    };
    let Some(pane) = parents.next() else { return };
    let tab = |e| named(e, "pane") || named(e, "tab-pane");
    let selected = |e| named(e, "on") || named(e, "active") || named(e, "is-active");
    if !tab(pane)
        || !selected(pane)
        || super::owner_layout::article_conflict(article, url)
        || super::owner_layout::article_conflict(pane, url)
        || article
            .descendent_elements()
            .any(|n| super::owner_layout::linked_heading(n) || super::visibility_attrs(n).withheld)
    {
        return;
    }
    let conflict = |n| super::owner_layout::article_conflict(n, url);
    let (mut first, mut second) = (None, None);
    for row in rows.iter().filter(|r| r.article == Some(article.id())) {
        let Some(e) = doc.tree.get(row.id).and_then(ElementRef::wrap) else {
            return;
        };
        if e.ancestors()
            .filter_map(ElementRef::wrap)
            .take_while(|n| *n != article)
            .chain(e.descendants().filter_map(ElementRef::wrap))
            .any(conflict)
        {
            return;
        }
        if e.value().name() == "p"
            && row.unlinked
            && row.score > 0
            && row.text.chars().nth(39).is_some()
        {
            if row.text.ends_with('…') || row.text.ends_with("...") {
                return;
            }
            if first.is_none() {
                first = Some(row.text.as_str());
            } else if first != Some(row.text.as_str()) && second.is_none() {
                second = Some(row.text.as_str());
            }
        }
    }
    let (Some(first), Some(second)) = (first, second) else {
        return;
    };
    let name = super::normalize(&h.text().collect::<String>());
    use super::embedded::ArticleRecord;
    match super::embedded::matching_report(doc, &name, url) {
        ArticleRecord::Conflict => return,
        ArticleRecord::Single(Some(body)) if !body.contains(first) || !body.contains(second) => {
            return
        }
        ArticleRecord::Single(_) => (),
        ArticleRecord::Missing => {
            if [
                Some(title),
                super::open_graph(doc.root_element(), "og:title"),
            ]
            .into_iter()
            .flatten()
            .any(|v| !v.is_empty() && v != name)
            {
                return;
            }
        }
    }
    let siblings = pane
        .prev_siblings()
        .chain(pane.next_siblings())
        .filter_map(ElementRef::wrap)
        .filter(|e| tab(*e));
    let mut inactive = std::collections::HashSet::new();
    for sibling in siblings {
        if selected(sibling)
            || sibling.descendent_elements().any(|n| {
                // A directory may use one article per single-paragraph card.
                // A marked body or another multi-paragraph article competes.
                article_body(n)
                    || n.value().name() == "article"
                        && n.descendent_elements()
                            .filter(|v| v.value().name() == "p")
                            .nth(1)
                            .is_some()
            })
        {
            return;
        }
        inactive.insert(sibling.id());
    }
    let other = |r: &Passage| {
        doc.tree
            .get(r.id)
            .is_some_and(|n| n.ancestors().any(|a| inactive.contains(&a.id())))
    };
    if !inactive.is_empty()
        && !rows
            .iter()
            .any(|r| (r.text.contains(first) || r.text.contains(second)) && other(r))
    {
        rows.retain(|r| !other(r));
    }
}

// A heading can open a list of linked headlines with much longer,
// unlinked summaries. Require separate destinations and a matching
// thumbnail link in each card, after an independent block of reporting.
fn clipped_cards(
    rows: &[Passage],
    start: usize,
    doc: &scraper::Html,
    dates: &std::ops::RangeInclusive<chrono::NaiveDate>,
) -> Option<usize> {
    let heading = doc
        .tree
        .get(rows.get(start)?.id)
        .and_then(ElementRef::wrap)?;
    let list = super::next_element(heading)?;
    let panel = heading.parent().and_then(ElementRef::wrap)?;
    let owner = panel.parent().and_then(ElementRef::wrap)?;
    if heading.value().name() != "h2"
        || list.value().name() != "ul"
        || panel.child_elements().next()? != heading
        || super::next_element(list).is_some()
        || !owner
            .child_elements()
            .take(32)
            .take_while(|n| *n != panel)
            .any(|n| n.value().name() == "h1" && !super::hidden_control(n))
    {
        return None;
    }
    let prose = |p: &Passage| {
        p.paragraph
            && p.unlinked
            && p.score > 0
            && p.text.len() >= 60
            && p.groups.get(1) == Some(&owner.id())
            && doc
                .tree
                .get(p.id)
                .and_then(ElementRef::wrap)
                .is_some_and(|e| e.value().name() == "p")
    };
    rows[..start]
        .windows(2)
        .rev()
        .take(48)
        .find(|pair| pair[0].groups.first() == pair[1].groups.first() && pair.iter().all(prose))?;
    let mut paths = std::collections::HashSet::new();
    let mut count = 0;
    let mut previous = None;
    for row in rows[start + 1..]
        .iter()
        .take_while(|p| p.groups.contains(&panel.id()))
    {
        if row.unlinked || !row.text.ends_with("[…]") || row.body.is_some() || row.article.is_some()
        {
            return None;
        }
        let item = doc
            .tree
            .get(row.id)?
            .ancestors()
            .take(3)
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "li")?;
        if item.parent()?.id() != list.id() || previous.replace(item.id()) == Some(item.id()) {
            return None;
        }
        // A program or speaker list can have thumbnails and venue links
        // too. Only exclude entries advertising a different calendar date.
        let date = item
            .child_elements()
            .flat_map(|n| n.text())
            .flat_map(|s| s.split_whitespace())
            .find_map(super::decks::calendar_date)?;
        if dates.contains(&date) {
            return None;
        }
        let mut links = item
            .descendent_elements()
            .filter(|e| e.value().name() == "a");
        let headline = links.next()?;
        let venue = links.next()?;
        let image = links.last()?;
        let href = headline.attr("href")?;
        if venue.attr("href")? == href
            || image.attr("href")? != href
            || !image.child_elements().any(|e| e.value().name() == "img")
            || !image.text().all(|s| s.trim().is_empty())
            || !headline.text().any(|s| !s.trim().is_empty())
            || !(href.starts_with('/')
                || href.starts_with("https://")
                || href.starts_with("http://"))
        {
            return None;
        }
        if paths.len() < 3 {
            paths.insert(href.split(['?', '#']).next()?.trim_end_matches('/'));
        }
        count += 1;
    }
    (paths.len() >= 3).then_some(count + 1)
}

pub(super) fn filter(rows: &mut Vec<Passage>, doc: &scraper::Html, url: &str) {
    // On a roundup those very links may be the news. Only discount a
    // separate listing when this page is itself one identified event.
    let event_date = std::cell::LazyCell::new(|| {
        let e = super::decks::event_record(doc)?;
        if url.is_empty()
            || e["url"] != url
            || e["mainEntityOfPage"]["@id"] != url
            || e.get("canonicalUrl").is_some_and(|v| v != url)
        {
            return None;
        }
        let date = |s: &str| {
            chrono::DateTime::parse_from_rfc3339(s)
                .ok()
                .map(|t| t.date_naive())
        };
        let start = date(e["startDate"].as_str()?)?;
        let end = match e.get("endDate") {
            Some(end) => {
                date(end.as_str()?).or_else(|| super::decks::calendar_date(end.as_str()?))?
            }
            None => start,
        };
        (end >= start).then_some(start..=end)
    });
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
        if rows[i].paragraph
            && rows[i].unlinked
            && rows
                .get(i + 1)
                .is_some_and(|r| !r.unlinked && r.text.ends_with("[…]"))
        {
            if let Some(n) = event_date
                .as_ref()
                .and_then(|dates| clipped_cards(rows, i, doc, dates))
            {
                i += n;
                removed.push(start..i);
                continue;
            }
        }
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

// An archive can put the current report above older, independently headed
// stories. Only return a paragraph already accepted by the visible text pass.
pub(super) fn stream_lead(
    rows: &[Passage],
    doc: &scraper::Html,
    request: &str,
    headings: &[ElementRef],
    title: &str,
) -> Option<String> {
    use super::{embedded, next_element, normalize, owner_layout, SENTENCE_ENDS};
    let [h] = headings else { return None };
    let p = next_element(*h).filter(|p| p.value().name() == "p")?;
    let line = rows.iter().find(|r| {
        r.id == p.id() && r.score > 0 && r.unlinked && r.paragraph && r.article.is_none()
    })?;
    let lead = &line.text;
    let page = url::Url::parse(request).ok()?;
    // Never map a post query or fragment to the general page. Page numbers
    // are significant, and path aliases need their own identity evidence.
    if !matches!(page.scheme(), "http" | "https")
        || page.fragment().is_some()
        || page.password().is_some()
        || !page.username().is_empty()
        || page.query()?.strip_prefix("page=")?.parse::<u32>().ok()? < 2
        || !lead.ends_with(SENTENCE_ENDS)
        || lead.ends_with("...")
        || lead.chars().nth(79).is_none()
    {
        return None;
    }
    let root = doc.root_element();
    let meta = |name| embedded::unique_meta(root, request, name);
    let heading = normalize(&h.text().collect::<String>());
    let suffix = title.strip_prefix(&heading)?;
    if heading.chars().nth(11).is_none()
        || !(suffix.is_empty() || suffix.starts_with(", ") || suffix.starts_with(" - "))
        || meta("og:type")? != "website"
        || meta("og:title")? != title
        || meta("og:url")? != request
        || meta("og:description")? != lead
        || embedded::conflicting_url(root, request)
        || h.descendants()
            .chain(p.descendants())
            .chain(h.ancestors())
            .filter_map(ElementRef::wrap)
            .any(|n| {
                matches!(n.value().name(), "a" | "article" | "aside")
                    || owner_layout::uncertain_source(n, request)
            })
    {
        return None;
    }

    // All competing report bodies must belong to one ordered stream. Do not
    // truncate a separate article or a second paragraph outside the list.
    let main = h
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "main")?;
    let mut list = None;
    let mut ids = std::collections::HashSet::new();
    for e in main.descendent_elements() {
        match e.value().name() {
            "article" => {
                let item = e.parent().and_then(ElementRef::wrap)?;
                let parent = item.parent().and_then(ElementRef::wrap)?;
                let header = e.child_elements().next()?;
                if item.value().name() != "li"
                    || parent.value().name() != "ol"
                    || list
                        .replace(parent.id())
                        .is_some_and(|id| id != parent.id())
                    || !matches!(header.value().name(), "h2" | "h3")
                    || !header
                        .descendent_elements()
                        .any(|t| t.value().name() == "time" && t.attr("datetime").is_some())
                    || !ids.insert(header.attr("id")?.trim())
                    || normalize(&header.text().collect::<String>()).contains(&heading)
                {
                    return None;
                }
            }
            "p" if e != p && !e.ancestors().take(12).any(|a| Some(a.id()) == list) => return None,
            _ => {}
        }
    }
    if ids.len() < 3 || ids.contains("") {
        return None;
    }
    // Corroborate page identity only. Never extract text from a feed's JSON.
    let mut scripts = root
        .descendent_elements()
        .filter(|s| embedded::structured_script(*s));
    let raw = scripts.next()?.text().next()?;
    if raw.len() > 262_144 || scripts.next().is_some() {
        return None;
    }
    let data: serde_json::Value = serde_json::from_str(raw).ok()?;
    if embedded::disputed_state(&data) {
        return None;
    }
    let graph = data["@graph"].as_array()?;
    let mut streams = graph.iter().filter(|v| v["@type"] == "LiveBlogPosting");
    let stream = streams.next()?;
    if streams.next().is_some()
        || stream["url"] != request
        || stream["isAccessibleForFree"] != true
        || graph.iter().any(|v| {
            v.get("url").is_some_and(|u| u != request)
                || v.get("headline")
                    .is_some_and(|t| !t.as_str().is_some_and(|s| s.starts_with(&heading)))
                || v.get("description").is_some_and(|d| d != lead.as_str())
                || v.get("articleBody").is_some()
        })
    {
        return None;
    }
    // An active feed may still be reporting on this exact headline.
    let day = |v: &serde_json::Value| {
        let stamp = v.as_str()?;
        if !stamp.ends_with('Z') {
            return None;
        }
        let date = super::date::resolve("", &[stamp.to_owned()])?;
        Some(date.get(..10)?.to_owned())
    };
    let end = day(&stream["coverageEndTime"])?;
    for update in stream["liveBlogUpdate"].as_array()? {
        let fragment = update["@id"]
            .as_str()?
            .strip_prefix(request)?
            .strip_prefix('#')?;
        if day(&update["datePublished"])? >= end
            || !ids.remove(fragment.strip_prefix("post-").unwrap_or(fragment))
            || update["mainEntityOfPage"]["@id"] != request
            || update["headline"].as_str()?.contains(heading.as_str())
            || update["articleBody"]
                .as_str()
                .is_some_and(|b| b.contains(lead.as_str()))
        {
            return None;
        }
    }
    ids.is_empty().then(|| lead.clone())
}

// A timetable can outscore the narrative above it. Keep the explanation
// when the page description confirms its opening sentence. Use only the
// visible paragraphs already scored in this article, never metadata as copy.
pub(super) fn schedule_intro(
    earlier: &[Passage],
    winner: ElementRef,
    owner: super::NodeId,
    page: &super::layout_recovery::Page<'_>,
) -> Option<std::collections::HashSet<super::NodeId>> {
    let list = winner
        .child_elements()
        .find(|n| matches!(n.value().name(), "ol" | "ul"))?;
    list.child_elements()
        .filter(|li| {
            li.value().name() == "li" && li.child_elements().any(|n| n.value().name() == "time")
        })
        .nth(1)?;
    let mut visible = earlier
        .iter()
        .filter(|p| p.article == Some(owner) && p.score > 0)
        .peekable();
    let first = visible.peek()?;
    let parent = page
        .doc
        .tree
        .get(first.id)?
        .parent()
        .and_then(ElementRef::wrap)?;
    let outer = parent.parent().and_then(ElementRef::wrap)?;
    let disputed = |n| super::owner_layout::disputed_report(n, page.url);
    let root = page.doc.root_element();
    let url = super::embedded::permalink(page.url, super::open_graph(root, "og:url"));
    if outer.id() != owner
        || outer.value().name() != "article"
        || disputed(list)
        || disputed(outer)
        || outer.ancestors().filter_map(ElementRef::wrap).any(disputed)
        || !page.agrees("og:url", false, |s| {
            super::embedded::permalink(page.url, Some(s)) == s
        })
        || !page.agrees("og:description", true, |s| {
            s.chars().nth(39).is_some()
                && s.ends_with(super::SENTENCE_ENDS)
                && first.text.strip_prefix(s).is_some_and(|rest| {
                    rest.is_empty() || !s.ends_with('.') || rest.starts_with(char::is_whitespace)
                })
        })
        || super::embedded::conflicting_url(root, url)
    {
        return None;
    }
    let mut group = winner;
    while group.parent()?.id() != parent.id() {
        if disputed(group) {
            return None;
        }
        group = group.parent().and_then(ElementRef::wrap)?;
    }
    if disputed(parent) || disputed(group) {
        return None;
    }
    let mut selected = std::collections::HashSet::new();
    for n in parent.child_elements().take_while(|n| *n != group) {
        let row = visible.next()?;
        if n.value().name() != "p"
            || row.id != n.id()
            || !row.sentence
            || disputed(n)
            || n.descendent_elements().any(disputed)
        {
            return None;
        }
        selected.insert(row.id);
    }
    (selected.len() >= 2 && page.permits_recovery()).then_some(selected)
}
