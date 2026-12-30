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
    opening: OnceCell<Vec<super::NodeId>>,
    access: OnceCell<bool>,
    copies: OnceCell<(super::NodeId, super::NodeId)>,
    summary: OnceCell<Option<(String, String)>>,
}

impl<'a> Page<'a> {
    pub(super) fn new(doc: &'a Html, url: &'a str) -> Self {
        Self {
            doc,
            url,
            allowed: OnceCell::new(),
            opening: OnceCell::new(),
            access: OnceCell::new(),
            copies: OnceCell::new(),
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

    // A rejected or unscored second copy must never remove the first.
    pub(super) fn deduplicate_lead(&self, rows: &mut Vec<super::Passage>) {
        if let Some(&(deck, start)) = self.copies.get() {
            if rows.iter().any(|p| p.id == start && p.score > 0) {
                rows.retain(|p| p.id != deck);
            }
        }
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

    // Nothing, a dateline, a verified credit, or a row of share icons can
    // separate the opening. Never skip a notice or a standalone link.
    fn publication_control(&self, panel: ElementRef, author: Option<&str>) -> Option<()> {
        static STAMP: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:\d{4}-\d\d-\d\d|\d{1,2} \p{L}{3,12}\p{P}? \d{4})(?: \d\d:\d\d)?$")
                .unwrap()
        });
        if !matches!(panel.value().name(), "div" | "figure" | "ul")
            || panel.traverse().nth(96).is_some()
        {
            return None;
        }
        let page = url::Url::parse(self.url).ok()?;
        let mut credit = false;
        let mut shares = 0;
        let mut icons = 0;
        for n in panel.descendent_elements() {
            let text = n
                .children()
                .filter_map(|s| s.value().as_text())
                .map(|s| s.trim())
                .collect::<String>();
            if n.attr("role").is_some()
                || n.attr("itemid").is_some()
                || text.chars().nth(39).is_some()
            {
                return None;
            }
            match n.value().name() {
                "div" | "figure" | "ul" | "img" | "li" | "i" | "em" | "span" if text.is_empty() => {
                }
                "li" | "p" | "span" | "time" if STAMP.is_match(&text) => credit = true,
                "span"
                    if text == "•"
                        || n.attr("aria-hidden") == Some("true") && text.chars().count() <= 2 => {}
                "a" => {
                    let href = n.attr("href")?;
                    if href == "#" && panel.value().name() == "ul"
                        || text.is_empty() && href.trim_end_matches(';') == "javascript:void(0)"
                    {
                        continue;
                    }
                    let link = page.join(href).ok()?;
                    if link.host() == page.host() {
                        let home =
                            link.path() == "/" && self.agrees("og:site_name", true, |v| v == text);
                        if text.is_empty()
                            || !home
                                && author != Some(text.as_str())
                                && !self.agrees("author", true, |v| v == text)
                        {
                            return None;
                        }
                        credit = true;
                    } else if link.query().is_some()
                        && n.child_elements()
                            .any(|n| matches!(n.value().name(), "i" | "img"))
                    {
                        icons += 1;
                        shares += usize::from(
                            page.path() != "/"
                                && link.query_pairs().any(|(_, v)| v.contains(page.path())),
                        );
                    } else {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        if icons > 0 {
            (shares >= 2 && icons <= shares + 1).then_some(())
        } else {
            (credit || panel.text().all(|s| s.trim().is_empty())).then_some(())
        }
    }

    // A short opening can fall below the stopword average of two long
    // paragraphs. Reuse only a visible, scored passage between the matching
    // headline and the selected paragraphs. Descriptions never supply text.
    pub(super) fn summary_before(
        &self,
        lead: &super::Passage,
        node: ElementRef,
        body: ElementRef,
        rows: &[super::Passage],
    ) -> Option<()> {
        use super::{embedded, owner_layout};
        let [first, second, ..] = rows else {
            return None;
        };
        let mut children = body.child_elements();
        let (a, b) = (children.next()?, children.next()?);
        if !matches!(node.value().name(), "p" | "div")
            || node.child_elements().next().is_some()
            || !matches!(body.value().name(), "div" | "section" | "main")
            || [(a, first), (b, second)].iter().any(|(n, p)| {
                n.id() != p.id
                    || n.value().name() != "p"
                    || p.article != lead.article
                    || p.body != lead.body
                    || p.score == 0
            })
            || super::public_previews::service_prompt(&lead.text)
            || rows.iter().any(|p| p.text.contains(&lead.text))
        {
            return None;
        }
        let scope = body.parent().and_then(ElementRef::wrap)?;
        let root = self.doc.root_element();
        let mut headings = root
            .descendent_elements()
            .filter(|n| n.value().name() == "h1");
        let h = headings.next()?;
        let name = bounded(h);
        name.chars().nth(11)?;
        let region: Vec<_> = [h, node, a, b]
            .into_iter()
            .flat_map(|n| std::iter::once(n).chain(n.ancestors().filter_map(ElementRef::wrap)))
            .collect();
        const STRUCTURE: &[&str] = &[
            "main", "article", "section", "div", "header", "h1", "p", "html", "body",
        ];
        const OTHER: &[&str] = &["author", "ticker", "profile", "card", "correction", "note"];
        let disputed = |n: ElementRef| {
            !STRUCTURE.contains(&n.value().name())
                || owner_layout::disputed_report(n, self.url)
                || n.value().attrs().any(|(key, value)| match key {
                    "class" | "id" | "dir" | "lang" | "xmlns" => false,
                    "style" => value
                        .split(';')
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .any(|s| {
                            !s.starts_with("--")
                                && !s.starts_with("font-weight:")
                                && !s.starts_with("text-align:")
                        }),
                    _ => true,
                })
                || label(n, OTHER)
                || earlier_edition(n)
        };
        if headings.next().is_some()
            || h.child_elements().next().is_some()
            || !matches!(scope.value().name(), "article" | "section" | "main" | "div")
            || h.ancestors()
                .filter_map(ElementRef::wrap)
                .find(|a| a.value().name() == "article")
                .map(|n| n.id())
                != lead.article
            || region.iter().copied().any(disputed)
            || if region
                .iter()
                .any(|n| id_or_class(*n).any(|s| NOISE.is_match(s) || super::WIDGET.is_match(s)))
            {
                // Style names can describe the page layout. Check the
                // actual visibility and generated qualifiers instead.
                !self.permits_verified_preview()
                    || competing_values(&lead.text, &first.text)
                    || owner_layout::styled_measurement(root, &region)
            } else {
                owner_layout::styled_edit(root, &region)
            }
        {
            return None;
        }
        // An article declaration can corroborate a byline. Its own URL
        // and description must not contradict the visible opening.
        let mut author = None;
        for n in root
            .descendent_elements()
            .filter(|n| embedded::structured_script(*n))
        {
            let Some(raw) = n.text().next().filter(|s| s.contains("headline")) else {
                continue;
            };
            if raw.len() > 256 * 1024 {
                return None;
            }
            let item: serde_json::Value = serde_json::from_str(raw).ok()?;
            if item["headline"] != name
                || item.get("@id").is_some_and(|v| v != self.url)
                || item
                    .get("description")
                    .is_some_and(|v| v != lead.text.as_str())
            {
                return None;
            }
            author = item["author"]["name"].as_str().map(str::to_owned);
        }
        let mut gap = scope
            .traverse()
            .skip_while(|x| !matches!(x, Edge::Close(n) if n.id()==h.id()))
            .skip(1)
            .take(256);
        for target in [node, a] {
            loop {
                let Edge::Open(n) = gap.next()? else { continue };
                if n.id() == target.id() {
                    break;
                }
                if n.value().as_text().is_some_and(|t| !t.trim().is_empty()) {
                    return None;
                }
                let Some(e) = ElementRef::wrap(n) else {
                    continue;
                };
                if region.contains(&e) {
                    continue;
                }
                self.publication_control(e, author.as_deref())?;
                gap.find(|x| matches!(x,Edge::Close(v) if v.id()==e.id()))?;
            }
            if target == node {
                gap.find(|x| matches!(x,Edge::Close(v)if v.id()==node.id()))?;
            }
        }
        if !self.agrees("og:title", true, |v| self.matches_heading(&name, v))
            || !self.agrees("og:type", false, |v| v == "article")
            || !self.agrees("premium", false, |v| matches!(v, "false" | "0"))
            || !self.agrees("access", false, |v| matches!(v, "public" | "free"))
            || !self.agrees("og:description", true, |v| v == lead.text)
            || !self.agrees("description", true, |v| v == lead.text)
            || embedded::conflicting_url(root, self.url)
            || !self.permits_label(node)
            || matches!(
                embedded::matching_report(self.doc, &name, self.url),
                embedded::ArticleRecord::Conflict
            )
        {
            return None;
        }
        Some(())
    }

    // A simple story can use a run of divs for its opening paragraphs.
    // Score only a complete run. A second owner or ungrouped text makes
    // the order ambiguous (for example, a withdrawn rate above an update).
    pub(super) fn plain_opening(&self, line: ElementRef) -> Option<()> {
        let plain = |n: ElementRef| {
            n.value().name() == "div"
                && n.value().attrs().all(|(k, _)| matches!(k, "class" | "id"))
                && n.child_elements().next().is_none()
        };
        if !plain(line) {
            return None;
        }
        if let Some(ids) = self.opening.get() {
            return ids.contains(&line.id()).then_some(());
        }
        let column = line.parent().and_then(ElementRef::wrap)?;
        let owner = match column.value().name() {
            "article" => column,
            "div" | "section" if column.value().attrs().next().is_none() => column
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|n| n.value().name() == "article")?,
            _ => return None,
        };
        let elements = owner.child_elements().take(35).collect::<Vec<_>>();
        let (h, siblings) = elements.split_first()?;
        if elements.len() == 35 || h.value().name() != "h1" || h.child_elements().next().is_some() {
            return None;
        }
        // The same layout panel can appear at either end of the column.
        // After a panel, require a corroborated run, never a lone text box.
        let labelled = |n: ElementRef| {
            id_or_class(n)
                .flat_map(str::split_ascii_whitespace)
                .any(|s| layout_label(n, s))
        };
        let (opening, panel, panel_first) = match siblings {
            [rows @ .., end] if labelled(*end) => (rows, end, false),
            [start, rows @ ..] if labelled(*start) => (rows, start, true),
            _ => return None,
        };
        if [owner, column, *h]
            .iter()
            .any(|n| n.value().attrs().next().is_some())
            || [owner, column].iter().any(|n| {
                n.children()
                    .any(|c| c.value().as_text().is_some_and(|s| !s.trim().is_empty()))
            })
            || !panel.child_elements().all(|c| c.value().name() == "p")
            || panel.child_elements().next().is_none()
        {
            return None;
        }
        let rows = if owner == column {
            opening.to_vec()
        } else if opening == [column] {
            column.child_elements().take(33).collect()
        } else {
            return None;
        };
        if rows.len() > 32
            || panel_first && rows.len() < 2 && line.value().attrs().next().is_none()
            || !rows.contains(&line)
            || !rows.iter().all(|n| plain(*n))
        {
            return None;
        }
        let first = *rows.first()?;
        let lead = bounded(first);
        // A corrected opening can be a single styled line. The
        // publisher must repeat that line on this same article.
        let marked = rows.iter().any(|n| n.value().attrs().next().is_some());
        if marked || panel_first {
            // A neighboring layout cannot override an explicit body.
            if body(*panel)
                || !self.permits_verified_preview()
                || competing_values(&lead, &bounded(panel.child_elements().next()?))
                || panel
                    .value()
                    .attrs()
                    .any(|(k, _)| !matches!(k, "class" | "id"))
            {
                return None;
            }
            if marked && (rows.len() != 1 || !confirmed_update(first, &lead, *h, self.url)) {
                return None;
            }
        }
        if (marked || rows.len() > 1) && !self.confirms_lead(&bounded(*h), &lead) {
            return None;
        }
        self.plain_report(*h, owner, &lead, None)?;
        let mut region = rows.clone();
        region.push(*h);
        if !self.permits_label(line) || !super::visible_rows(line, region, self) {
            return None;
        }
        // Confirm the whole opening once, even on a long unmarked column.
        self.opening
            .get_or_init(|| rows.iter().map(|r| r.id()).collect());
        Some(())
    }

    // Untagged openings have little evidence of ownership. Restrict this
    // path to a single visible article with an uncontested literal headline.
    fn plain_report(
        &self,
        h: ElementRef,
        owner: ElementRef,
        lead: &str,
        separate: Option<ElementRef>,
    ) -> Option<()> {
        let root = self.doc.root_element();
        let name = bounded(h);
        confirmed(h)?;
        if !self.agrees("og:title", false, |t| t == name)
            || !self.agrees("og:type", false, |t| t == "article")
            || !self.agrees("og:description", false, |t| t == lead)
            || !self.agrees("description", false, |t| t == lead)
            || !self.agrees("premium", false, |s| matches!(s, "false" | "0"))
            || !self.agrees("access", false, |s| matches!(s, "public" | "free"))
            || super::embedded::conflicting_url(root, self.url)
            || owner.ancestors().nth(64).is_some()
            || owner.ancestors().filter_map(ElementRef::wrap).any(|n| {
                !matches!(
                    n.value().name(),
                    "main" | "div" | "section" | "html" | "body"
                ) || n.value().attrs().any(|(k, _)| !matches!(k, "dir" | "lang"))
            })
            || root
                .descendent_elements()
                .any(|el| match el.value().name() {
                    "article" => el != owner && separate != Some(el),
                    "h1" => el != h,
                    "title" => bounded(el) != name,
                    // An external style can also change visibility. We have
                    // no computed styles, so decline explicit local styling.
                    "style" => true,
                    _ => false,
                })
        {
            return None;
        }
        Some(())
    }

    pub(super) fn permits_verified_preview(&self) -> bool {
        self.agrees("access", false, |s| matches!(s, "free" | "public"))
            && self.agrees("premium", false, |s| matches!(s, "false" | "0"))
            && self.agrees("isAccessibleForFree", false, |s| matches!(s, "true" | "1"))
            && self.permits_recovery()
    }

    pub(super) fn permits_recovery(&self) -> bool {
        *self
            .allowed
            .get_or_init(|| self.published(super::script_denies_access))
    }

    // Only the interpretation of cache keys differs. A corroborated list
    // must still satisfy the same publication and page-state checks.
    pub(super) fn permits_reported_list(&self) -> bool {
        self.published(|e| e.value().name() == "script" && e.text().any(super::list_denied))
    }

    fn published(&self, denies_access: fn(ElementRef) -> bool) -> bool {
        let root = self.doc.root_element();
        let mut has_state = false;
        if root.descendent_elements().any(|e| {
            has_state |= e.value().name() == "script"
                && e.attr("id") == Some("__NEXT_DATA__")
                && super::embedded::active_script(e);
            denies_access(e) || e.value().name() == "meta" && super::explicit_denial(e)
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
    }
}

// A page form can own an ordinary reading column while its only controls
// are hidden postback fields. Keep its confirmed sequence of sibling paragraphs.
// In particular, do not turn the form's other panels into article text.
impl Page<'_> {
    // Some pages declare a second route to the same edition in their
    // social card. Require a canonical request, matching headline, same
    // origin, stable numeric id and the same opening before accepting it.
    fn form_identity(&self, name: &str, lead: &str) -> bool {
        let root = self.doc.root_element();
        if !self.agrees("og:title", false, |s| {
            self.matches_heading(name, s)
                || s.strip_suffix(name).is_some_and(|prefix| {
                    prefix.ends_with(" - ")
                        && root
                            .descendent_elements()
                            .any(|n| n.value().name() == "title" && bounded(n) == s)
                })
        }) {
            return false;
        }
        if self.agrees("og:url", false, |s| s == self.url) {
            return !super::embedded::conflicting_url(root, self.url);
        }
        let Some(social) = super::embedded::unique_meta(root, self.url, "og:url") else {
            return false;
        };
        let (Ok(a), Ok(b)) = (url::Url::parse(self.url), url::Url::parse(social)) else {
            return false;
        };
        let id = |s: &str| s.len() >= 4 && s.bytes().all(|c| c.is_ascii_digit());
        let tail = a.path().rsplit('/').next().unwrap_or_default();
        a.origin() == b.origin()
            && matches!(a.scheme(), "https" | "http")
            && id(tail)
            && b.path().rsplit('/').next() == Some(tail)
            && [&a, &b].into_iter().all(|u| {
                u.query().is_none()
                    && u.fragment().is_none()
                    && u.username().is_empty()
                    && u.password().is_none()
            })
            && root
                .descendent_elements()
                .filter(|n| n.value().name() == "link" && n.attr("rel") == Some("canonical"))
                .map(|n| n.attr("href"))
                .eq([Some(self.url)])
            && self.agrees("og:description", true, |s| {
                let common = title_key(lead)
                    .chars()
                    .zip(title_key(s).chars())
                    .take_while(|(a, b)| a == b)
                    .count();
                common >= 48
            })
            && !super::embedded::conflicting_url_with_alias(root, social, |x| x == self.url)
    }

    pub(super) fn form_story(&self, title: &str) -> Option<String> {
        use super::owner_layout;
        let form = self
            .doc
            .root_element()
            .descendent_elements()
            .find(|n| n.value().name() == "form")?;
        if title.is_empty()
            || !form
                .attr("method")
                .is_some_and(|m| m.eq_ignore_ascii_case("post"))
            || super::web_forms_page(form)
        {
            return None;
        }
        // A spacer or byline padded with non-breaking spaces can look
        // like prose in a byte count. Count the visible letters instead.
        let narrative = |n: ElementRef| {
            bounded(n)
                .chars()
                .filter(|c| c.is_alphabetic())
                .nth(11)
                .is_some()
        };
        let mut headline = None;
        let mut opening = None;
        let mut state = false;
        let mut generator = false;
        let mut sharing = false;
        for n in form.descendent_elements() {
            match n.value().name() {
                "input"
                    if n.attr("type")
                        .is_some_and(|v| v.eq_ignore_ascii_case("hidden")) =>
                {
                    match n.attr("name") {
                        Some("__VIEWSTATE") => state = true,
                        Some("__VIEWSTATEGENERATOR") => generator = true,
                        _ => return None,
                    }
                }
                "textarea"
                    if n.parent().is_some_and(|p| p.id() == form.id())
                        && super::hidden_layout(n)
                        && n.text().all(|s| s.trim().is_empty()) =>
                {
                    sharing = true
                }
                "input" | "select" | "textarea" | "button" | "fieldset" | "search" => return None,
                "h1" => headline = Some(n),
                tag if heading_tag(tag)
                    && headline.is_some()
                    && opening.is_none()
                    && owner_layout::linked_heading(n) =>
                {
                    return None
                }
                "p" if headline.is_some() && opening.is_none() && prose(n) && narrative(n) => {
                    opening = Some(n)
                }
                _ => {}
            }
        }
        if !sharing && !(state && generator) {
            return None;
        }
        let h = headline?;
        let first = opening?;
        let column = first
            .ancestors()
            .take_while(|n| n.id() != form.id())
            .filter_map(ElementRef::wrap)
            .find(|n| matches!(n.value().name(), "div" | "section"))?;
        let name = bounded(h);
        name.chars().nth(5)?;
        let disputed = |n: ElementRef| {
            n.value().name() == "a"
                || earlier_edition(n)
                || owner_layout::conflicting_record(n, self.url)
                || matches!(n.attr("role"), Some("search" | "feed" | "grid" | "listbox"))
                || label(
                    n,
                    &["feed", "search", "ticker", "dashboard", "rating", "survey"],
                )
                || if n == form {
                    owner_layout::disputed_slot(n, self.url)
                } else {
                    owner_layout::disputed_report(n, self.url)
                }
        };
        let root = self.doc.root_element();
        if !self.matches_heading(&name, title)
            || !self.form_identity(&name, &bounded(first))
            || !unlinked(h)
            || !h
                .ancestors()
                .take(3)
                .any(|a| column.ancestors().take(2).any(|b| a.id() == b.id()))
            || !root
                .descendent_elements()
                .filter(|n| matches!(n.value().name(), "form" | "h1"))
                .eq([form, h])
        {
            return None;
        }
        let rows = evidence(column, self.url)?;
        if rows
            .iter()
            .any(|n| n.value().name() != "p" || !unlinked(*n))
        {
            return None;
        }
        let region = h
            .descendants()
            .chain(h.ancestors())
            .chain(column.descendants())
            .chain(column.ancestors())
            .filter_map(ElementRef::wrap)
            .collect::<Vec<_>>();
        if region.iter().copied().any(disputed) || owner_layout::styled_column(root, &region) {
            return None;
        }
        let mut paragraphs = rows.into_iter().filter(|n| narrative(*n));
        let (a, b) = (paragraphs.next()?, paragraphs.next()?);
        if a != first
            || a.parent() != b.parent()
            || paragraphs.any(|n| n.parent() != first.parent())
        {
            return None;
        }
        let lines = [bounded(a), bounded(b)];
        if lines[0] == lines[1]
            || !on_topic(&title_key(&name), &title_key(&lines.join(" ")), true)
            || lines
                .iter()
                .any(|s| super::public_previews::service_prompt(s))
            || !lines.iter().any(|s| s.ends_with(super::SENTENCE_ENDS))
            || !self.permits_verified_preview()
            || !self.permits_label(column)
        {
            return None;
        }
        // Score-based trimming can lose the last short price in a table
        // written as paragraphs. Read the consecutive visible rows once.
        let parent = first.parent().and_then(ElementRef::wrap)?;
        let mut text = Vec::new();
        for p in parent.child_elements().skip_while(|n| *n != first) {
            if p.value().name() == "br" {
                continue;
            }
            if p.value().name() != "p"
                || !unlinked(p)
                || p.descendent_elements().skip(1).any(|n| {
                    !matches!(
                        n.value().name(),
                        "span" | "b" | "em" | "i" | "strong" | "br"
                    )
                })
            {
                return None;
            }
            // Adjacent quotes separated by <br> must not become one number.
            let value = normalize(&super::text_with_breaks(p));
            if !value.is_empty() {
                text.push(value);
            }
        }
        (text.len() >= 2).then(|| text.join("\n\n"))
    }
}

// Layout exclusion already matches without regard to ASCII case. Apply
// the same rule to both the report and the labels that disqualify a card.
fn has_label(token: &str, words: &[&str]) -> bool {
    token
        .split(['-', '_'])
        .any(|part| words.iter().any(|word| part.eq_ignore_ascii_case(word)))
}

pub(super) fn layout_label(e: ElementRef, token: &str) -> bool {
    // Bare labels can describe the report inside an article. A menu
    // around the entire page still needs independent evidence.
    let inside_article = || {
        e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|n| n.value().name() == "article")
    };
    has_label(token, &["share", "social", "related"])
        || (token.contains(['-', '_']) || inside_article())
            && has_label(
                token,
                &[
                    "menu",
                    "navigation",
                    "footer",
                    "newsletter",
                    "highlights",
                    "byline",
                ],
            )
}

fn label(e: ElementRef, words: &[&str]) -> bool {
    id_or_class(e)
        .flat_map(str::split_ascii_whitespace)
        .any(|token| has_label(token, words))
}

// A lone timestamp, heading or invitation to continue reading must keep
// retries available. A short update can have a cue followed by the claim.
fn confirmed_update(line: ElementRef, text: &str, heading: ElementRef, url: &str) -> bool {
    !earlier_edition(line)
        && !super::owner_layout::disputed_data(line, url)
        && !super::public_previews::service_prompt(text)
        && text.ends_with(super::SENTENCE_ENDS)
        && title_key(text) != title_key(&bounded(heading))
        && text
            .split([':', '：', '。', '！', '؟', '۔', '।'])
            .flat_map(|s| s.split(". "))
            .filter(|s| s.chars().filter(|c| c.is_alphabetic()).nth(2).is_some())
            .nth(1)
            .is_some()
}

// A publisher can mark an earlier revision explicitly, independently
// of the layout that holds it. Matching metadata can be stale too.
fn earlier_edition(n: ElementRef) -> bool {
    label(
        n,
        &[
            "stale",
            "archive",
            "archived",
            "deleted",
            "withdrawn",
            "old",
            "expired",
            "removed",
            "superseded",
            "outdated",
            "retracted",
            "incorrect",
            "draft",
            "previous",
        ],
    )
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
    const NAMES: &[&str] = &[
        "article-body",
        "article_body",
        "article-content",
        "article_content",
        "story-body",
        "post-body",
        "article__body",
    ];
    article_body(n)
        || id_or_class(n)
            .flat_map(str::split_ascii_whitespace)
            .any(|v| NAMES.iter().any(|k| k.eq_ignore_ascii_case(v)))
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

// A credit can be the only text before a report. A class name alone
// cannot make a claim or a correction into a credit.
fn credit_line(n: ElementRef, text: &str) -> bool {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:(?i:by) )?\p{Lu}[\p{L}\p{M}'’-]+(?: \p{Lu}[\p{L}\p{M}'’-]+){1,3}$")
            .unwrap()
    });
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\d{4}-\d\d-\d\d$|^(?:\p{L}{3,12}, )?\p{L}{3,12} \d{1,2}, \d{4}$").unwrap()
    });
    label(n, &["author", "byline", "credit"]) && NAME.is_match(text)
        || label(n, &["date", "dateline"]) && DATE.is_match(text)
}

fn opening(e: ElementRef, parent: ElementRef) -> Option<Opening> {
    // A distinct body declaration is stronger than a nested text field,
    // which may be just a byline, a dateline or a preliminary value.
    let marked = e.child_elements().next().is_some_and(article_body);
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
            || (body(n)
                && n.descendent_elements()
                    .take(128)
                    .any(|child| child.value().name() == "p" && !bounded(child).is_empty()))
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
        // A plain text block can carry a correction, even inside a
        // wrapper. Nested timestamps and credit fields are not prose.
        let bare = n.value().name() == "div"
            && n.child_elements().next().is_none()
            && (!marked || n.parent()?.id() == parent.id());
        if n.value().name() != "p" && !bare {
            continue;
        }
        let text = bounded(n);
        if bare
            && n.parent()?.id() != parent.id()
            && n.value().attrs().next().is_some()
            && !text.ends_with(super::SENTENCE_ENDS)
        {
            continue;
        }
        static PROMPT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)^(?:read|follow|see) (?:the |our )?(?:latest |live )?(?:updates|news|coverage)(?: from (?:the|our) (?:\p{L}+ ){0,3}(?:desk|team|reporters))?[.!]?$").unwrap()
        });
        if PROMPT.is_match(&text) {
            continue;
        }
        if super::non_story::attribution_or_control(&text) || credit_line(n, &text) {
            credited = true;
        } else if text.contains(char::is_numeric)
            || text.chars().any(char::is_alphabetic) && !super::notice_only(&text)
        {
            // A short update without punctuation can reverse an earlier
            // decision. Neither length nor an extra wrapper changes that.
            short_sentence |= !paragraph(n);
            earlier.push_str(&title_key(&text));
            earlier.push(' ');
            size += text.chars().count();
            lines += 1;
            if size > 512 || n.parent()?.id() == parent.id() || short_sentence && lines > 1 {
                return None;
            }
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

// A single paragraph may be the entire correction. Only attach a
// qualification after two consecutive paragraphs in the same column.
fn closing(e: ElementRef, parent: ElementRef) -> Option<()> {
    let mut children = e.child_elements();
    let p = children.next()?;
    let quote = p.value().name() == "blockquote"
        && p.child_elements().nth(1).is_none()
        && p.child_elements().any(prose);
    e.prev_siblings()
        .filter_map(ElementRef::wrap)
        .take_while(|n| prose(*n))
        .nth(1)?;
    if children.next().is_some() || !(quote || prose(p)) {
        return None;
    }
    let owner = if body(parent) {
        let article = parent.parent().and_then(ElementRef::wrap)?;
        // A single unlinked qualification can be part of the signed
        // article. Reject a longer panel or a separate footer.
        if label(e, &["footer"])
            || label(e, &["related"]) && (!signed(article) || bounded(p).chars().count() > 256)
        {
            return None;
        }
        article
    } else if label(e, &["related", "footer"]) {
        return None;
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
    let owner = std::iter::once(e)
        .chain(e.ancestors().filter_map(ElementRef::wrap))
        .find_map(|n| n.attr("data-article-id"));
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
        static MASK: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"(?i)(?:^|;)\s*(?:font-size|height|max-height|opacity)\s*:\s*0(?:[a-z%!;\s]|$)",
            )
            .unwrap()
        });
        if comment_markup(n)
            || owner
                .zip(n.attr("data-article-id"))
                .is_some_and(|(a, b)| a != b)
            || attrs.style.is_some_and(|s| MASK.is_match(s))
                && n.text().any(|s| !s.trim().is_empty())
            || super::story_focus::ambiguous_inline(n)
            || article_conflict(n, "") && !plain_related
            || super::has_itemprop(n, "isRelatedTo")
            || n.attr("role") == Some("heading")
            || matches!(tag, "link" | "meta")
                && super::has_itemprop(n, "url")
                && n.attr("href").or_else(|| n.attr("content")) != Some(url)
            || n.attr("data-locked").is_some()
            || tag != "a"
                && [
                    "data-story-url",
                    "data-article-url",
                    "data-post-url",
                    "data-href",
                ]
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

// A correction can quote the withdrawn value before or after its replacement.
// Compare the full sequence for each unit. Dates and counts are not rates.
fn competing_values(lead: &str, other: &str) -> bool {
    fn measurements(line: &str) -> (Vec<String>, Vec<String>) {
        static PERCENT: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)(\p{Nd})\s*per\s*cent\b").unwrap());
        static PRICE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\p{Sc}\s*[+−-]?\s*\p{Nd}+(?:[.,．٫]\p{Nd}+)*").unwrap());
        let mut prices = Vec::new();
        let remaining = PRICE.replace_all(line, |m: &regex::Captures<'_>| {
            prices.push(m[0].replace(char::is_whitespace, ""));
            " "
        });
        let rates = figures(&PERCENT.replace_all(&remaining, "${1}%"))
            .into_iter()
            .filter(|v| v.contains(['.', ',', '%']))
            .map(|v| v.trim_end_matches('%').to_owned())
            .collect();
        (rates, prices)
    }
    let (rates, amounts) = measurements(lead);
    let (other_rates, other_amounts) = measurements(other);
    let conflict = |a: &[String], b: &[String]| !a.is_empty() && !b.is_empty() && a != b;
    conflict(&rates, &other_rates) || conflict(&amounts, &other_amounts)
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
        let key = confirmed(h)?;
        // A copy in another article can repeat the same headline. Its
        // position in the page is not an endorsement of that edition.
        if page
            .doc
            .root_element()
            .descendent_elements()
            .take(16384)
            .any(|other| {
                other != h
                    && other.value().name() == "h1"
                    && title_key(&bounded(other)) == key
                    && other
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .any(|p| p.value().name() == "article")
            })
        {
            return None;
        }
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
    // A headline-free fragment can consist solely of a sentence and its
    // dated observations. A price grid alone cannot identify the story.
    if let [lead] = nodes.as_slice() {
        if parent.value().name() == "body"
            && parent.child_elements().eq([e])
            && e.child_elements().next() == Some(*lead)
            && lead.child_elements().next().is_none()
            && [parent, e].into_iter().all(|n| {
                n.children().all(|c| {
                    c.value().is_element()
                        || c.value().as_text().is_some_and(|s| s.trim().is_empty())
                })
            })
            && super::price_rows::standalone_report(e, *lead, &bounded(*lead), page).is_some()
        {
            return Some(());
        }
    }
    if e.next_siblings().find_map(ElementRef::wrap).is_none() && closing(e, parent).is_some() {
        return Some(());
    }
    let Some(Opening {
        headline,
        title,
        text,
        declared_title,
        credited,
        multiple,
    }) = opening(e, parent)
    else {
        return page.repeated_summary(parent, e, &nodes);
    };
    if !text.is_empty()
        && page.agrees("og:description", true, |s| {
            let key = title_key(s);
            !key.is_empty()
                && text
                    .strip_prefix(&key)
                    .is_some_and(|tail| tail.starts_with(' '))
        })
    {
        return None;
    }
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
    // A separately labelled region between the headline and the first
    // paragraph may own a different story. Require the corroboration above.
    if tagged("p")
        .next()?
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take_while(|n| *n != parent)
        .any(|n| {
            n.attr("aria-label").is_some()
                || n != e && label(n, &["article"]) && label(n, &["other", "previous", "related"])
        })
    {
        return None;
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
        && !super::has_itemprop(e, "isRelatedTo")
        && !restricted_region(e)
        && !id_or_class(e).any(|s| EXCLUDED.is_match(s))
        && e.value().attrs().all(|(key, value)| match key {
            "class" | "id" | "dir" | "lang" | "itemprop" | "itemtype" | "itemscope"
            | "data-testid" | "aria-label" => true,
            "role" => matches!(value, "main" | "article" | "region"),
            _ => false,
        })
        && inspect(e, page).is_some()
        && {
            // Only a recovered wrapper needs this local stylesheet check.
            let region = e
                .ancestors()
                .chain(e.descendants())
                .filter_map(ElementRef::wrap)
                .take(1025)
                .collect::<Vec<_>>();
            region.len() <= 1024
                && !super::owner_layout::styled_edit(page.doc.root_element(), &region)
        }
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
