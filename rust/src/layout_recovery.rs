//! Ownership evidence for layouts with competing columns and ambiguous
//! wrapper names. Giving a wrapper another chance in normal scoring does
//! not exempt any child from the visibility or access checks.
mod brief;
use super::{
    article_access, article_body, heading_tag, id_or_class, normalize,
    owner_layout::{article_conflict, comment_markup},
    restricted_region, title_key, Edge, LazyLock, Regex, NOISE,
};
pub(super) use brief::brief_column;
use scraper::{ElementRef, Html};
use std::cell::OnceCell;

/// Reconsidering a layout label must never relax an explicit publication
/// decision. Only inspect page-wide declarations on a possible recovery.
pub(super) struct Page<'a> {
    pub(super) doc: &'a Html,
    pub(super) url: &'a str,
    allowed: OnceCell<bool>,
    access: OnceCell<bool>,
    summary: OnceCell<Option<(String, String)>>,
}

impl<'a> Page<'a> {
    pub(super) fn new(doc: &'a Html, url: &'a str) -> Self {
        Self {
            doc,
            url,
            allowed: OnceCell::new(),
            access: OnceCell::new(),
            summary: OnceCell::new(),
        }
    }

    // The page gate already rejects nonstandard access values, including
    // "True". Without a heading constraint the remaining declaration
    // check is identical for all wrappers in this document.
    fn permits_label(&self, e: ElementRef) -> bool {
        self.permits_recovery()
            && *self
                .access
                .get_or_init(|| article_access(e, None) != Some(false))
    }

    pub(super) fn owns_story(&self, e: ElementRef) -> bool {
        owns_story(e, self) && self.permits_label(e)
    }

    pub(super) fn reported_credit(&self, n: ElementRef) -> bool {
        reported_credit(n) && self.permits_label(n)
    }

    // Use a summary only as proof of ownership of visible paragraphs.
    // A partial match or a competing URL cannot authorize the fallback.
    fn confirms_lead(&self, title: &str, lead: &str) -> bool {
        self.summary
            .get_or_init(|| {
                let root = self.doc.root_element();
                let head = root.child_elements().find(|n| n.value().name() == "head")?;
                let value = |key| {
                    let raw = super::embedded::unique_meta(head, self.url, key)?;
                    if raw.len() > 2048 {
                        return None;
                    }
                    let field = normalize(raw);
                    self.agrees(key, true, |s| s == field).then_some(field)
                };
                if self.url.is_empty() || value("og:type")? != "article" {
                    return None;
                }
                let title = value("og:title")?;
                let summary = value("og:description")?;
                let addressed = head.child_elements().any(|e| {
                    e.value().name() == "link"
                        && e.attr("rel") == Some("canonical")
                        && e.attr("href") == Some(self.url)
                }) || value("og:url").as_deref() == Some(self.url);
                (addressed
                    && !super::embedded::conflicting_url(root, self.url)
                    && self.agrees("og:url", false, |v| v == self.url)
                    && self.agrees("description", false, |v| v == summary))
                .then_some((title, summary))
            })
            .as_ref()
            .is_some_and(|(h, s)| h == title && s == lead && lead.chars().count() < 512)
    }

    // An absent declaration can be optional. Duplicate, disputed and
    // contradictory fields must never look like missing metadata.
    pub(super) fn agrees(
        &self,
        key: &str,
        required: bool,
        matches: impl FnOnce(&str) -> bool,
    ) -> bool {
        let root = self.doc.root_element();
        match super::embedded::unique_meta(root, self.url, key) {
            Some(value) => matches(&normalize(value)),
            None => {
                !required
                    && !root.descendent_elements().any(|m| {
                        m.value().name() == "meta"
                            && ["name", "property"].iter().any(|attr| {
                                m.attr(attr).is_some_and(|s| s.eq_ignore_ascii_case(key))
                            })
                    })
            }
        }
    }

    pub(super) fn matches_heading(&self, heading: &str, title: &str) -> bool {
        title.strip_prefix(heading).is_some_and(|tail| {
            tail.is_empty()
                || tail.starts_with(" | ")
                || tail.strip_prefix(" - ").is_some_and(|site| {
                    !site.is_empty() && self.agrees("og:site_name", true, |s| s == site)
                })
        })
    }

    pub(super) fn permits_recovery(&self) -> bool {
        *self.allowed.get_or_init(|| {
            let root = self.doc.root_element();
            let mut has_state = false;
            if root.descendent_elements().any(|e| {
                has_state |= e.value().name() == "script"
                    && e.attr("id") == Some("__NEXT_DATA__")
                    && super::embedded::active_script(e);
                super::script_denies_access(e)
                    || e.value().name() == "meta" && super::explicit_denial(e)
            }) || super::embedded::disputed_publication_with(root, self.url, &["isMembersOnly"])
            {
                return false;
            }
            // Only primary records describe this story. Recommendations
            // may be private even when the current report is public.
            !has_state
                || super::embedded::next_data(root).is_some_and(|data| {
                    let props = &data["props"]["pageProps"];
                    ["article", "post"].iter().all(|key| {
                        !super::embedded::disputed_state_with(&props[*key], &["isMembersOnly"])
                    })
                })
        })
    }
}

pub(super) fn layout_label(token: &str) -> bool {
    token.split(['-', '_']).any(|w| {
        matches!(w, "share" | "social" | "related")
            || w != token
                && matches!(
                    w,
                    "menu" | "navigation" | "footer" | "newsletter" | "highlights" | "byline"
                )
    })
}

fn label(e: ElementRef, words: &[&str]) -> bool {
    id_or_class(e)
        .flat_map(str::split_ascii_whitespace)
        .flat_map(|s| s.split(['-', '_']))
        .any(|w| words.contains(&w))
}

fn bounded(n: ElementRef) -> String {
    normalize(&n.text().flat_map(str::chars).take(512).collect::<String>())
}

fn disputed(n: ElementRef) -> bool {
    n.value().name() == "a" || comment_markup(n) || article_conflict(n, "")
}

fn unlinked(n: ElementRef) -> bool {
    !n.descendants().filter_map(ElementRef::wrap).any(disputed)
}

fn prose(p: ElementRef) -> bool {
    paragraph(p) && unlinked(p)
}

fn paragraph(p: ElementRef) -> bool {
    p.value().name() == "p"
        && (p.text().flat_map(str::bytes).nth(53).is_some()
            || p.text()
                .flat_map(str::chars)
                .filter(|c| cjk(*c))
                .nth(11)
                .is_some())
}

// Only the page title can identify the story. A lower-level heading
// requires an independent article declaration as well.
fn confirmed(h: ElementRef) -> Option<String> {
    checked_heading(h).map(|(key, _)| key)
}

fn checked_heading(h: ElementRef) -> Option<(String, bool)> {
    let key = title_key(&bounded(h));
    key.chars().nth(5)?;
    if !unlinked(h) {
        return None;
    }
    let root = h.ancestors().take(64).filter_map(ElementRef::wrap).last()?;
    let head = root.child_elements().find(|e| e.value().name() == "head")?;
    let mut matches = false;
    let mut article = false;
    let mut declared_title = false;
    for (i, n) in head.child_elements().enumerate() {
        if i >= 256 || super::access_marker(n) {
            return None;
        }
        match (n.value().name(), n.attr("property")) {
            ("title", _) => matches |= title_key(&bounded(n)) == key,
            ("meta", Some("og:type")) if n.attr("content") == Some("article") => article = true,
            ("meta", Some("og:type")) => return None,
            ("meta", Some("og:title")) => {
                let text = n.attr("content")?;
                if text.len() > 2048 || title_key(&normalize(text)) != key {
                    return None;
                }
                matches = true;
                declared_title = true;
            }
            _ => (),
        }
    }
    if !matches || !article && h.value().name() != "h1" {
        return None;
    }
    let declared = article && declared_title;
    // A secondary heading can follow site navigation on pages without h1.
    if h.value().name() != "h1" {
        return (!root
            .descendent_elements()
            .take(16384)
            .any(|n| n.value().name() == "h1" && title_key(&bounded(n)) == key))
        .then_some((key, declared));
    }
    root.descendent_elements()
        .take(16384)
        .find(|n| n.value().name() == h.value().name())
        .filter(|n| *n == h)
        .map(|_| (key, declared))
}

fn headline(n: ElementRef) -> Option<ElementRef> {
    n.child_elements().find(|h| h.value().name() == "h1")
}

fn body(n: ElementRef) -> bool {
    const NAMES: &[&str] = &["article-body", "story-body", "post-body", "article__body"];
    article_body(n)
        || id_or_class(n)
            .flat_map(str::split_ascii_whitespace)
            .any(|v| NAMES.contains(&v))
}

fn furniture(n: ElementRef) -> bool {
    matches!(n.value().name(), "aside" | "footer" | "script" | "nav")
}

// A short, unmarked preview may precede the full story. A distinct owner,
// a direct prose paragraph or another heading establishes a competing story.
struct Opening {
    headline: String,
    title: String,
    text: String,
    credited: bool,
    declared_title: bool,
    multiple: bool,
}

fn signed(n: ElementRef) -> bool {
    n.descendent_elements()
        .take(64)
        .any(|x| super::has_itemprop(x, "author"))
        && n.descendent_elements()
            .take(64)
            .any(|x| x.value().name() == "time" && x.attr("datetime").is_some())
}

fn opening(e: ElementRef, parent: ElementRef) -> Option<Opening> {
    let siblings = e
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .filter(|n| !furniture(*n));
    let mut heading = None;
    let mut size = 0;
    let mut lines = 0;
    let mut earlier = String::new();
    let mut credited = false;
    let mut short_sentence = false;
    for (i, n) in siblings
        .flat_map(|s| s.descendants().filter_map(ElementRef::wrap))
        .enumerate()
    {
        if i >= 512
            || matches!(n.value().name(), "main" | "article")
            || article_body(n)
            || (body(n) && n.descendent_elements().take(128).any(prose))
        {
            return None;
        }
        if matches!(n.value().name(), "h1" | "h2" | "h3") {
            if heading.is_some()
                || n.ancestors()
                    .take_while(|p| p.id() != parent.id())
                    .filter_map(ElementRef::wrap)
                    .any(disputed)
            {
                return None;
            }
            heading = Some((bounded(n), checked_heading(n)?));
        }
        credited |= label(n, &["byline"]) && signed(n);
        if n.value().name() != "p" {
            continue;
        }
        let text = bounded(n);
        if super::non_story::attribution_or_control(&text) {
            credited = true;
        } else if paragraph(n) || text.contains(char::is_numeric) {
            // A vote or a new rate can be the shortest line on a page.
            earlier.push_str(&title_key(&text));
            earlier.push(' ');
            size += text.chars().count();
            lines += 1;
            if size > 512 || n.parent()?.id() == parent.id() {
                return None;
            }
        } else if text.ends_with(super::SENTENCE_ENDS)
            && text.chars().any(char::is_alphabetic)
            && !super::notice_only(&text)
        {
            // A pair of short sentences can announce and qualify a decision.
            // Do not let a longer story about the same topic replace them.
            if short_sentence || lines > 0 {
                return None;
            }
            short_sentence = true;
        }
    }
    let (headline, (title, declared_title)) = heading?;
    // Even a short opening with a figure or a distinctive headline term
    // can be the entire story. Never replace it with a related column.
    if lines == 1
        && (short_sentence
            || earlier.chars().any(char::is_numeric)
            || title
                .split_whitespace()
                .filter(|v| v.chars().nth(4).is_some())
                .any(|v| earlier.split_whitespace().any(|w| v == w))
            || on_topic(&title, &earlier, true))
    {
        return None;
    }
    Some(Opening {
        headline,
        title,
        text: earlier,
        multiple: lines > 1,
        declared_title,
        credited,
    })
}

fn cjk(c: char) -> bool {
    matches!(c,'\u{3040}'..='\u{9fff}'|'\u{ac00}'..='\u{d7af}')
}

// Prefer a shared headline phrase. On unspaced text compare short runs
// of letters instead of requiring exact reproduction of the headline.
pub(super) fn on_topic(title: &str, lead: &str, declared: bool) -> bool {
    if lead.contains(title) {
        return true;
    }
    if title.chars().any(cjk) {
        let letters = title.chars().filter(|c| cjk(*c)).collect::<Vec<_>>();
        let mut hits = letters
            .windows(3)
            .enumerate()
            .filter(|(_, w)| lead.contains(&w.iter().collect::<String>()))
            .map(|(i, _)| i);
        return hits
            .next()
            .is_some_and(|first| hits.any(|next| declared || next >= first + 3));
    }
    fn terms(text: &str) -> impl Iterator<Item = &str> {
        text.split_whitespace().filter(|w| {
            w.chars().nth(if w.is_ascii() { 3 } else { 2 }).is_some()
                && w.chars().any(char::is_alphabetic)
        })
    }
    let mut words = terms(title).collect::<Vec<_>>();
    let body = terms(lead).collect::<Vec<_>>();
    let phrase = words
        .windows(2)
        .any(|pair| body.windows(2).any(|p| p == pair));
    words.sort_unstable();
    words.dedup();
    let hits = words
        .iter()
        .filter(|w| {
            let stem = w.chars().take(6).collect::<String>();
            body.iter().any(|v| v.starts_with(&stem))
        })
        .count();
    if declared {
        hits >= 2 && hits * 3 >= words.len()
    } else {
        phrase && hits == words.len()
    }
}

fn shared_phrase(first: &str, second: &str) -> bool {
    first
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(4)
        .any(|window| second.contains(&window.join(" ")))
}

// A single final qualification can follow ordinary paragraphs in an
// article body. An unmarked article needs a quotation or emphasis.
fn closing(e: ElementRef, parent: ElementRef) -> Option<()> {
    let mut children = e.child_elements();
    let p = children.next()?;
    let quote = p.value().name() == "blockquote"
        && p.child_elements().nth(1).is_none()
        && p.child_elements().any(prose);
    let mut before = e
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .take_while(|n| prose(*n));
    before.next()?;
    if children.next().is_some() || !(quote || prose(p)) {
        return None;
    }
    let owner = if body(parent) && before.next().is_some() {
        let article = parent.parent().and_then(ElementRef::wrap)?;
        // A single unlinked qualification can be part of the signed
        // article. Reject a longer panel or a separate footer.
        if label(e, &["footer"])
            || label(e, &["related"]) && (!signed(article) || bounded(p).chars().count() > 256)
        {
            return None;
        }
        article
    } else if quote
        || p.child_elements()
            .next()
            .is_some_and(|n| n.value().name() == "strong")
    {
        parent
    } else {
        return None;
    };
    (owner.value().name() == "article").then_some(())?;
    confirmed(headline(owner)?)?;
    Some(())
}

// Check the whole subtree before admitting any prose. Excluded branches
// never provide evidence for this layout, even if the heading matches.
fn evidence<'a>(e: ElementRef<'a>, url: &str) -> Option<Vec<ElementRef<'a>>> {
    let mut skip = None;
    let mut widget = None;
    let mut nodes = Vec::new();
    if e.traverse().nth(32768).is_some() {
        return None;
    }
    for edge in e.traverse() {
        let n = match edge {
            Edge::Close(n) => {
                if skip == Some(n.id()) {
                    skip = None;
                }
                if widget == Some(n.id()) {
                    widget = None;
                }
                continue;
            }
            Edge::Open(n) if skip.is_none() && n.id() != e.id() => n,
            _ => continue,
        };
        let Some(n) = ElementRef::wrap(n) else {
            continue;
        };
        let tag = n.value().name();
        // Plain text paragraphs have no visibility, access or link markup.
        if tag == "p" && n.value().attrs().next().is_none() && n.child_elements().next().is_none() {
            if widget.is_none() && paragraph(n) {
                nodes.push(n);
            }
            continue;
        }
        let attrs = super::visibility_attrs(n);
        if furniture(n)
            || matches!(tag, "style" | "template" | "form" | "noscript" | "button")
            || attrs.declared_promotion
            || attrs.withheld
            || attrs.hidden
            || attrs.aria_hidden
            || attrs.style.is_some_and(super::inline_hidden_style)
        {
            skip = Some(n.id());
            continue;
        }
        let plain_related = super::named(n, "related")
            && n.value()
                .attrs()
                .all(|(k, v)| matches!(k, "id" | "class") && v == "related");
        if comment_markup(n)
            || article_conflict(n, "") && !plain_related
            || n.attr("data-locked").is_some()
            || tag != "a"
                && ["data-story-url", "data-href"]
                    .iter()
                    .any(|k| n.attr(k).is_some_and(|v| v != url))
            || n.attr("aria-expanded") == Some("false") && n.attr("role") == Some("button")
        {
            return None;
        }
        // Widget prose cannot corroborate its parent. Still inspect every
        // child for independent publication flags, even within a widget.
        if widget.is_some() {
            continue;
        }
        if id_or_class(n).any(|s| NOISE.is_match(s)) {
            widget = Some(n.id());
        } else if matches!(tag, "h1" | "article")
            || heading_tag(tag)
            || prose(n)
            || tag == "a"
                && !n
                    .ancestors()
                    .take(12)
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().name() == "p")
        {
            nodes.push(n);
        }
    }
    Some(nodes)
}

// A date or common subject alone cannot distinguish two editions. Keep
// signs and decimal points intact and compare rates in their stated order.
// The position of a date relative to a rate can change in a paraphrase.
fn figures(line: &str) -> Vec<String> {
    static VALUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:[+-]\s*)?(?:\p{Nd}+(?:[.,]\p{Nd}+)*|[.,]\p{Nd}+)(?:\s*%)?").unwrap()
    });
    let canonical = line
        .chars()
        .map(|c| match c {
            '０'..='９' => (b'0' + (c as u32 - '０' as u32) as u8) as char,
            '％' | '٪' => '%',
            '．' | '٫' => '.',
            '−' | '－' => '-',
            '＋' => '+',
            _ => c,
        })
        .collect::<String>();
    VALUE
        .find_iter(&canonical)
        .map(|m| m.as_str().replace(char::is_whitespace, ""))
        .collect()
}

fn corroborated_brief(heading: &str, title: &str, lead: &str, short: bool) -> bool {
    let weak_match = short && title.chars().any(cjk);
    if !heading.chars().any(char::is_numeric) {
        // Short unspaced panels can share a long subject but reverse the
        // decision. Quoting a headline is also different from announcing it.
        return !weak_match || lead.starts_with(heading);
    }
    let expected = figures(heading);
    let actual = figures(lead);
    let rates = |s: &&String| s.ends_with('%');
    if expected.iter().any(|v| v.ends_with('%')) {
        // An omitted year need not match an unrelated count. When both
        // state a year or a day, a shared percentage cannot overrule it.
        let year = |s: &&String| s.chars().count() == 4 && s.chars().all(char::is_numeric);
        let other = |s: &&String| !rates(s) && !year(s);
        // Longer reports often add a comparison with a prior quarter.
        // Match the leading rates in order, before any background figures.
        let mut reported_rates = actual.iter().filter(rates);
        return expected
            .iter()
            .filter(rates)
            .all(|v| reported_rates.next() == Some(v))
            && (!short || reported_rates.next().is_none())
            && expected
                .iter()
                .filter(year)
                .zip(actual.iter().filter(year))
                .all(|(a, b)| a == b)
            && expected
                .iter()
                .filter(other)
                .zip(actual.iter().filter(other))
                .all(|(a, b)| a == b);
    }
    // A bridge year can occur between a funding amount and a deadline.
    // Keep the first figure anchored and the remaining ones in order.
    let mut reported = actual.iter();
    let Some((first, rest)) = expected.split_first() else {
        return false;
    };
    reported.next() == Some(first) && rest.iter().all(|v| reported.any(|n| n == v))
}

// A summary can vouch for the rest of its paragraph group, but never
// for a second column, a separate article or text after another byline.
fn continuous_column(wrapper: ElementRef, first: ElementRef) -> bool {
    let Some(group) = first.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    let plain = |n: ElementRef| {
        !label(n, &["byline", "author", "related", "card"])
            && n.value()
                .attrs()
                .all(|(key, _)| matches!(key, "class" | "id" | "dir" | "lang" | "data-testid"))
    };
    (wrapper == group || wrapper.child_elements().eq([group]) && plain(group))
        && group.child_elements().next() == Some(first)
        && group
            .child_elements()
            .all(|p| p.value().name() == "p" && plain(p))
}

// The page frame and heading must enclose the same article.
fn inspect(e: ElementRef, page: &Page) -> Option<()> {
    let nodes = evidence(e, page.url)?;
    let tagged = |tag| {
        nodes
            .iter()
            .copied()
            .filter(move |n| n.value().name() == tag)
    };
    let mut headings = tagged("h1");
    if let Some(h) = headings.next() {
        if headings.next().is_some()
            || tagged("article").nth(1).is_some()
            || h.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| n != e && (disputed(n) || id_or_class(n).any(|s| NOISE.is_match(s))))
        {
            return None;
        }
        confirmed(h)?;
        let scope = h
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| matches!(n.value().name(), "main" | "article"))?;
        // A headline at the top of a column cannot claim another article
        // nested below it, or a report with its own intervening heading.
        let mut after = nodes.iter().skip_while(|n| **n != h).skip(1);
        if e.prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(|a| {
                a.value().name() == "article" && a.descendent_elements().take(128).any(prose)
            })
            || after.next()?.value().name() != "p"
            || tagged("article").any(|a| a != scope)
            || (scope != e && !scope.ancestors().any(|a| a.id() == e.id()))
        {
            return None;
        }
        tagged("p")
            .filter(|p| {
                p.ancestors()
                    .take(64)
                    .filter_map(ElementRef::wrap)
                    .find(|n| matches!(n.value().name(), "main" | "article"))
                    == Some(scope)
            })
            .nth(1)?;
        return Some(());
    }
    if e.value().name() == "article"
        || nodes.is_empty()
        || nodes.iter().any(|n| n.value().name() != "p")
        || label(e, &["card", "list", "links", "widget", "button"])
        || e.next_siblings()
            .filter_map(ElementRef::wrap)
            .any(|n| !furniture(n))
    {
        return None;
    }
    let parent = e.parent().and_then(ElementRef::wrap)?;
    if e.next_siblings().find_map(ElementRef::wrap).is_none() && closing(e, parent).is_some() {
        return Some(());
    }
    let Opening {
        headline,
        title,
        text,
        declared_title,
        credited,
        multiple,
    } = opening(e, parent)?;
    let prior = text.chars().count();
    let mut lines = Vec::new();
    for n in tagged("p").take(12) {
        let s = bounded(n);
        if !lines.contains(&s) {
            lines.push(s);
        }
    }
    if lines.len() < 3 && !matches!(parent.value().name(), "article" | "main") {
        return None;
    }
    let length = lines.iter().map(|s| s.chars().count()).sum::<usize>();
    // A repeated lead is often the page summary followed by the story.
    let repeated = lines
        .first()
        .zip(lines.get(1))
        .is_some_and(|(a, b)| a.ends_with('…') && b.starts_with(a.trim_end_matches('…')));
    // Earlier reporting is stronger evidence of ownership than the
    // layout name or a body declaration in a neighbouring story.
    if length <= prior {
        return None;
    }
    // A verified summary may discuss a different figure from the
    // headline, such as today's harvest versus the last comparable year.
    if prior == 0
        && !multiple
        && declared_title
        && page.confirms_lead(&headline, lines.first()?)
        && continuous_column(e, tagged("p").next()?)
    {
        return Some(());
    }
    let first = title_key(lines.first()?);
    let declared = repeated
        || (prior == 0
            && (credited
                || body(e)
                || e.child_elements().any(|n| body(n) || label(n, &["byline"]))
                || label(e, &["byline", "article"])
                || !matches!(parent.value().name(), "main" | "article")));
    if !declared
        && !multiple
        && !corroborated_brief(
            &headline,
            &title,
            lines.first()?,
            !declared_title && lines.len() < 3,
        )
    {
        return None;
    }
    if first.contains(&title)
        && !text.contains(char::is_numeric)
        && (!multiple || on_topic(&title, &text, true))
    {
        return Some(());
    }
    if multiple {
        let full = title_key(&lines.join(" "));
        // Require shared reporting beyond a name. A short preview with
        // figures should agree with at least one figure in the full story.
        let number = text
            .split_whitespace()
            .find(|w| w.chars().all(char::is_numeric));
        let repeated_fact = number.is_none_or(|n| full.split_whitespace().any(|w| w == n))
            && shared_phrase(&text, &full);
        return (length > prior * 3
            && repeated_fact
            && on_topic(&text, &full, true)
            && on_topic(&title, &full, true))
        .then_some(());
    }
    if !declared {
        lines.truncate(3);
    }
    let lead = title_key(&lines.join(" "));
    let corroborated = declared || title.chars().any(cjk) && !label(e, &["related"]);
    (length > prior * 3 && on_topic(&title, &lead, corroborated)).then_some(())
}

fn owns_story(e: ElementRef, page: &Page) -> bool {
    static EXCLUDED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)(?:^|[-_\s])(?:hidden|d-none|draft|private|unpublished|sponsored|promoted|",
            r"advertisement|promo|promotion|comments?|locked|login|preview)(?:$|[-_\s])"
        ))
        .unwrap()
    });
    matches!(e.value().name(), "article" | "section" | "div")
        && e.descendent_elements()
            .take(128)
            .any(|n| matches!(n.value().name(), "p" | "h1"))
        && (!label(e, &["card", "list", "links", "widget", "button"])
            || e.descendent_elements()
                .take(16384)
                .any(|n| n.value().name() == "h1"))
        && e.ancestors().nth(64).is_none()
        && !e.ancestors().filter_map(ElementRef::wrap).any(disputed)
        && !comment_markup(e)
        && !restricted_region(e)
        && !id_or_class(e).any(|s| EXCLUDED.is_match(s))
        && e.value().attrs().all(|(key, value)| match key {
            "class" | "id" | "dir" | "lang" | "itemprop" | "itemtype" | "itemscope"
            | "data-testid" | "aria-label" => true,
            "role" => matches!(value, "main" | "article" | "region"),
            _ => false,
        })
        && inspect(e, page).is_some()
}

// A credit can double as an on-location dispatch. Only accept it before
// reporting in the same column, so an author bio never stops a retry.
fn reported_credit(n: ElementRef) -> bool {
    if n.value().name() != "p" {
        return false;
    }
    let Some(article) = n
        .ancestors()
        .take(4)
        .filter_map(ElementRef::wrap)
        .find(|a| a.value().name() == "article")
    else {
        return false;
    };
    article
        .descendent_elements()
        .take(128)
        .find(|e| e.value().name() == "p")
        == Some(n)
        && prose(n)
        && bounded(n).ends_with(['.', '。', '！', '؟'])
        && n.next_siblings()
            .filter_map(ElementRef::wrap)
            .take_while(|p| prose(*p))
            .nth(1)
            .is_some()
        && headline(article).and_then(confirmed).is_some()
        && !n.ancestors().filter_map(ElementRef::wrap).any(|a| {
            disputed(a)
                || super::has_itemprop(a, "author")
                || a.attr("itemtype").is_some_and(|x| x.ends_with("/Person"))
        })
}

// Only compare adjacent articles, so a feed does not rescan all previous items.
pub(super) fn competing_article(e: ElementRef, url: &str) -> bool {
    let Some(address) = e.attr("data-url") else {
        return false;
    };
    if !label(e, &["related"]) || address.trim().is_empty() {
        return false;
    }
    let Some(prev) = e.prev_siblings().find_map(ElementRef::wrap) else {
        return false;
    };
    if prev.value().name() != "article" || disputed(prev) {
        return false;
    }
    if let Ok(request) = url::Url::parse(url) {
        // Fragments, query variants and trailing slashes can all denote
        // alternate views of the current article.
        if request.join(address).is_ok_and(|other| {
            other.origin() == request.origin()
                && other.path().trim_end_matches('/') == request.path().trim_end_matches('/')
        }) {
            return false;
        }
    }
    let Some(lead) = prev.child_elements().find(|n| prose(*n)) else {
        return false;
    };
    if e.descendent_elements()
        .take(256)
        .find(|n| prose(*n))
        .is_some_and(|later| bounded(later) == bounded(lead))
    {
        return false;
    }
    headline(prev)
        .and_then(confirmed)
        .zip(headline(e))
        .is_some_and(|(key, h)| {
            let next = title_key(&bounded(h));
            !next.is_empty() && !on_topic(&key, &next, true) && !key.contains(&next)
        })
}

// Reuse a visible scored paragraph between the verified headline and its
// body. The body and lead must share an owner and a public reading order.
pub(super) fn adjacent_lead(
    wrapper: ElementRef,
    lead: &super::Passage,
    rows: &[super::Passage],
    winner: super::NodeId,
) -> Option<()> {
    let [first, second, ..] = rows else {
        return None;
    };
    let body = super::next_element(wrapper)?;
    let parent = wrapper.parent().and_then(ElementRef::wrap)?;
    if !matches!(parent.value().name(), "article" | "main")
        || wrapper.value().name() != "div"
        || !wrapper.child_elements().map(|p| p.id()).eq([lead.id])
        || body.id() != winner
        || !matches!(body.value().name(), "div" | "section")
        || !body
            .child_elements()
            .take(2)
            .map(|n| n.id())
            .eq([first.id, second.id])
        || lead.text.len() > 2048
        || !lead.text.chars().any(cjk)
        || [lead, first, second].into_iter().any(|p| {
            !p.paragraph
                || !p.unlinked
                || p.score == 0
                || !p.sentence
                || p.article != first.article
                || p.body != first.body
        })
    {
        return None;
    }
    let head = wrapper.prev_siblings().find_map(ElementRef::wrap)?;
    let h = match head.value().name() {
        "header" => headline(head)?,
        "h1" => head,
        _ => return None,
    };
    let title = confirmed(h)?;
    if !on_topic(&title, &title_key(&lead.text), false)
        || [head, h, body]
            .into_iter()
            .chain(wrapper.ancestors().filter_map(ElementRef::wrap))
            .chain(wrapper.descendants().filter_map(ElementRef::wrap))
            .any(|n| {
                n.value().name() == "a"
                    || comment_markup(n)
                    || super::owner_layout::uncertain_source(n, "")
            })
        || rows.iter().any(|p| p.text.contains(&lead.text))
        || article_access(wrapper, None) == Some(false)
    {
        return None;
    }
    Some(())
}

#[test]
fn repeated_wrappers_keep_the_same_page_restrictions_in_both_orders() {
    let free = r#"{"@type":"NewsArticle","isAccessibleForFree":true}"#;
    let ambiguous = format!("[{free},{free}]");
    for (declaration, allowed) in [
        (free, true),
        (ambiguous.as_str(), false),
        (
            r#"{"@type":"NewsArticle","isAccessibleForFree":"True"}"#,
            false,
        ),
        (
            r#"{"@type":"NewsArticle","isAccessibleForFree":false}"#,
            false,
        ),
    ] {
        let doc = Html::parse_document(&format!(
            r#"<script type="application/ld+json">{declaration}</script>
            <div class="share"></div><div class="floating-ad-container"></div>"#,
        ));
        let mut wrappers = doc
            .root_element()
            .descendent_elements()
            .filter(|n| n.value().name() == "div");
        let a = wrappers.next().unwrap();
        let b = wrappers.next().unwrap();
        for order in [[a, b, a, b], [b, a, b, a]] {
            let page = Page::new(&doc, "https://local.example/report");
            for n in order {
                let uncached = page.permits_recovery() && article_access(n, None) != Some(false);
                assert_eq!(uncached, allowed, "{declaration}");
                assert_eq!(page.permits_label(n), allowed, "{declaration}");
            }
        }
    }
}
