//! Publication date resolution for previously extracted metadata.

use regex::{Captures, Regex};
use std::sync::LazyLock;

static URL_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)\W(?:
            (?P<compact>(?:19|20)[0-9]{6})[./-](?:[^0-9]|$)
          | (?P<year>(?:19|20)[0-9]{2})[./-](?P<month>[0-9]{1,2}|[A-Za-z]{3,9})
            [./-](?P<day>[0-9]{1,2})(?:[^\p{L}\p{N}]|$)
        )",
    )
    .unwrap()
});

// Python tries only the first date-like URL fragment. An earlier partial
// match (e.g. "2027-why-") gives explicit metadata priority over a later date.
static URL_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\W(?:19|20)[0-9]{2}[./_-]?(?:[0-3]?[0-9]|[A-Za-z0-9_]{3,5})[./_-]").unwrap()
});

// A dated slug followed by a numeric ID is weaker evidence than metadata.
// The ID is never a time, even when its first digits resemble an hour.
static DATED_SLUG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^/]-((?:19|20)[0-9]{6})-[0-9]+(?:[.][a-zA-Z]+)?$").unwrap());

// A numeric directory may itself be an ID. Require the filename to
// independently repeat the day before reading it as a calendar date.
static DATED_ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"/((?:19|20)[0-9]{6})/([0-9]{8})[0-9]+(?:[.][a-zA-Z]+)?$").unwrap()
});

const WEEKDAY: &str = r"(?i:(?:mon(?:day)?|tue(?:sday)?|wed(?:nesday)?|thu(?:rsday)?|fri(?:day)?|sat(?:urday)?|sun(?:day)?),?\s+)?";

static NUMERIC_DATE: LazyLock<Regex> = LazyLock::new(|| {
    let body = r"(?:(?P<first>[0-9]{1,4})[./-](?P<second>[0-9]{1,2})[./-](?P<third>[0-9]{1,4})|(?P<compact>[0-9]{8}))(?P<tail>(?:[Tt]|,\s+|\s).*)?";
    Regex::new(&format!(r"^{WEEKDAY}{body}$")).unwrap()
});

static TEXT_DATES: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    [
        r"(?P<month>[a-z]{3,9})\.?[\s-]+(?P<day>[0-9]{1,2})(?P<suffix>st|nd|rd|th)?[,\s-]+(?P<year>[0-9]{4})(?P<tail>[,\s].*)?",
        r"(?P<day>[0-9]{1,2})(?:\.|(?P<suffix>st|nd|rd|th)(?:\s+of)?)?[\s-]+(?P<month>[a-z]{3,9})(?:,\s+|[\s-]+)(?P<year>[0-9]{4})(?P<tail>[,\s].*)?",
        r"(?P<month>[a-z]{3,9})\s+(?P<day>[0-9]{1,2})\s+(?P<tail>[0-9]{1,2}:.*?)\s+(?P<year>[0-9]{4})",
    ]
    .map(|body| {
        Regex::new(&format!(r"(?i)^{WEEKDAY}{body}$")).unwrap()
    })
});

static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)^
        (?:at\s+)?(?P<hour>[0-9]{1,2}):(?P<minute>[0-9]{2})
        (?::(?P<second>[0-9]{1,2})(?:[.,](?P<fraction>[0-9]+))?)?
        (?:\s*(?P<meridiem>am|pm))?
        (?:\s*(?P<zone>z|utc|gmt|[a-z]{2,5})|
           \s*(?:utc|gmt)?(?P<sign>[+-])(?P<offset_hour>[0-9]{1,2})(?::?(?P<offset_minute>[0-9]{2}))?(?P<utc_label>\s*\(UTC\))?)?
        $",
    )
    .unwrap()
});

/// Try the first URL date candidate, then metadata in the supplied order.
/// Later complete URL dates and dated slugs with numeric IDs are fallbacks.
/// The ISO 8601 result retains numeric UTC offsets and represents date-only
/// values as midnight. Ambiguous timezone abbreviations leave the result
/// naive. Missing calendar parts are never inferred.
pub fn resolve(url: &str, candidates: &[String]) -> Option<String> {
    let parts = URL_DATE.captures(url);
    let metadata_date = || candidates.iter().find_map(|value| metadata(value.trim()));
    let repeated_day = |path: &str| {
        let id = DATED_ID.captures(path)?;
        if id[1] != id[2] {
            return None;
        }
        metadata(&id[1])
    };
    // A referrer or fragment may name another story. Its date must not
    // displace a day repeated by this article's directory and filename.
    let full = parts.as_ref().and_then(|p| p.get(0));
    if let Some(day) = full
        .and_then(|m| url[..m.end()].split_once(['?', '#']))
        .and_then(|(path, _)| repeated_day(path))
    {
        return metadata_date().or(Some(day));
    }
    let url_date = || {
        let parts = parts.as_ref()?;
        // A trailing numeric segment can be part of a longer identifier.
        // Only recognize separated YYYYMMDD values without such a suffix.
        if let Some(compact) = parts.name("compact") {
            return metadata(compact.as_str());
        }
        calendar(
            parts.name("year")?.as_str().parse().ok()?,
            month(&parts["month"])?,
            parts["day"].parse().ok()?,
            "",
        )
    };
    let date = if full.is_some_and(|full| {
        URL_PREFIX
            .find(url)
            .is_some_and(|prefix| prefix.start() < full.start())
    }) {
        metadata_date().or_else(url_date)
    } else {
        url_date().or_else(metadata_date)
    };
    date.or_else(|| {
        let path = url.split(['?', '#']).next()?;
        if let Some(slug) = DATED_SLUG.captures(path) {
            return metadata(&slug[1]);
        }
        repeated_day(path)
    })
}

fn publication_label(clock: scraper::ElementRef) -> bool {
    let label = clock.text().collect::<String>();
    let update = |s: &str| s.eq_ignore_ascii_case("updated") || s.eq_ignore_ascii_case("modified");
    let separator = |c: char| !c.is_alphabetic();
    if label.trim().is_empty() || label.split(separator).any(update) {
        return false;
    }
    // A label can precede the element, e.g. "Last updated: <time>…".
    let preceding_update = clock.prev_siblings().find_map(|n| {
        if let Some(text) = n.value().as_text() {
            return (!text.trim().is_empty()).then(|| {
                text.rsplit(separator)
                    .find(|w| !w.is_empty())
                    .is_some_and(update)
            });
        }
        let e = scraper::ElementRef::wrap(n)?;
        Some(
            e.text()
                .flat_map(|s| s.split(separator))
                .filter(|w| !w.is_empty())
                .last()
                .is_some_and(update),
        )
    });
    preceding_update != Some(true)
}

// Missing dates pass the scraper's freshness check. Only consider a unique
// visible timestamp when independent publication metadata agrees on the
// instant. Neither a modification date nor a clock without an offset suffices.
pub(super) fn corroborated_publication(
    doc: &scraper::Html,
    url: &str,
    article: &super::Article,
) -> Option<String> {
    use super::{embedded, normalize, open_graph, owner_layout, stream};
    use chrono::DateTime;
    use scraper::ElementRef;
    use std::{cell::LazyCell, collections::HashMap};

    let previous = article.publish_date.as_deref();
    if article.title.is_empty()
        || url.is_empty()
        || previous.is_some_and(|s| !s.ends_with("+00:00"))
    {
        return None;
    }
    let (mut heading, mut clock, mut declared) = (None, None, None);
    for e in doc.root_element().descendent_elements() {
        let slot = match e.value().name() {
            "h1" => &mut heading,
            "time" if e.attr("datetime").is_some() => &mut clock,
            "meta"
                if [e.attr("property"), e.attr("name")]
                    .into_iter()
                    .flatten()
                    .any(|v| v.trim().eq_ignore_ascii_case("article:published_time")) =>
            {
                &mut declared
            }
            _ => continue,
        };
        if slot.replace(e).is_some() {
            return None;
        }
    }
    let (heading, clock) = (heading?, clock?);
    let owner = |e: ElementRef| {
        e.ancestors()
            .filter_map(ElementRef::wrap)
            .find(|p| p.value().name() == "article")
            .map(|e| e.id())
    };
    let name = normalize(&article.title);
    let root = doc.root_element();
    let complete = LazyCell::new(|| stream::completed_segments(doc, &mut HashMap::new()));
    let placed = |e: ElementRef| {
        e.value().name() == "div"
            && e.attr("hidden").is_some()
            && e.value()
                .attrs()
                .all(|(key, _)| matches!(key, "id" | "hidden"))
            && e.attr("id").is_some_and(|id| complete.contains(id))
    };
    let linked_or_hidden = |e: ElementRef| {
        e.value().name() == "a"
            || super::has_itemprop(e, "dateModified")
            || owner_layout::comment_markup(e)
            || (owner_layout::article_conflict(e, url) && !placed(e))
    };
    if normalize(&heading.text().collect::<String>()) != name
        || owner(clock) != owner(heading)
        || !publication_label(clock)
        || [heading, clock].into_iter().any(|n| {
            n.ancestors()
                .filter_map(ElementRef::wrap)
                .chain(n.descendent_elements())
                .chain(std::iter::once(n))
                .any(linked_or_hidden)
        })
    {
        return None;
    }
    let shown = metadata(clock.attr("datetime")?.trim())?;
    let instant = DateTime::parse_from_rfc3339(&shown).ok()?;
    let record = match embedded::matching_publication(doc, &name, url) {
        embedded::ArticleRecord::Conflict => return None,
        embedded::ArticleRecord::Single(value) => Some(metadata(value.trim())?),
        embedded::ArticleRecord::Missing => None,
    };
    let meta = match declared {
        Some(tag) => {
            // Streamed documents can place the page metadata under body.
            let parent = ElementRef::wrap(tag.parent()?)?;
            let streamed = parent.value().name() == "body"
                && owner(heading).is_some()
                && heading.ancestors().filter_map(ElementRef::wrap).any(placed)
                && open_graph(root, "og:url") == Some(url)
                && open_graph(root, "og:title")
                    .is_some_and(|s| normalize(s).split(" | ").next() == Some(name.as_str()));
            if parent.value().name() != "head" && !streamed {
                return None;
            }
            Some(metadata(tag.attr("content")?.trim())?)
        }
        None => None,
    };
    for stamp in meta.iter().chain(&record) {
        if DateTime::parse_from_rfc3339(stamp).ok()? != instant {
            return None;
        }
    }
    // Preserve an existing selection unless the publisher confirms the
    // same instant on a different calendar day in two independent places.
    if record.as_ref() == Some(&shown)
        && meta.as_deref().is_some_and(|utc| {
            utc.ends_with("+00:00")
                && shown.get(..10) != utc.get(..10)
                && previous.unwrap_or(utc) == utc
        })
    {
        return Some(shown);
    }
    if previous.is_some() {
        None
    } else {
        meta.or(record)
    }
}

// Some publishers join DD, time and an ID into one filename. The fork
// returns only the URL day. An ID alone cannot distinguish this layout
// from an unrelated serial number, so require an independent match.
pub(crate) fn confirmed_url_day(url: &str, root: scraper::ElementRef<'_>) -> Option<String> {
    static PATH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"/((?:19|20)[0-9]{2})/([0-9]{2})/([0-9]{2})[0-9]{4,}(?:\.[a-zA-Z]+)?$").unwrap()
    });
    let path = url.split(['?', '#']).next()?;
    let Some(parts) = PATH.captures(path) else {
        return month_article_date(path, root).or_else(|| confirmed_filename_day(path, root));
    };
    let day = calendar(
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
        parts[3].parse().ok()?,
        "",
    )?;
    let mut confirmed = None;
    for script in root
        .descendants()
        .filter_map(scraper::ElementRef::wrap)
        .filter(|e| e.value().name() == "script" && e.attr("type") == Some("application/ld+json"))
    {
        let Some(raw) = script.text().next().filter(|s| s.contains("datePublished")) else {
            continue;
        };
        if raw.len() > 256 * 1024 {
            return None;
        }
        let item: serde_json::Value = serde_json::from_str(raw).ok()?;
        if !matches!(item["@type"].as_str(), Some("Article" | "NewsArticle")) {
            return None;
        }
        let published = metadata(item["datePublished"].as_str()?)?;
        if published.get(..10) != day.get(..10)
            || confirmed.as_ref().is_some_and(|other| other != &published)
        {
            return None;
        }
        confirmed = Some(published);
    }
    confirmed.map(|_| day)
}

// A YYYYMMDD-ID filename is ambiguous. Require a unique, visible article
// date matching it exactly, and never interpret the ID as a clock.
fn confirmed_filename_day(path: &str, root: scraper::ElementRef<'_>) -> Option<String> {
    use scraper::ElementRef;
    let (digits, id) = path.rsplit('/').next()?.split_once('-')?;
    if digits.len() != 8
        || id.is_empty()
        || !digits.bytes().chain(id.bytes()).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let day = metadata(digits)?;
    let mut dates = root.descendants().filter_map(ElementRef::wrap).filter(|e| {
        if e.value().name() != "time" || super::hidden_control(*e) {
            return false;
        }
        let mut article = false;
        for ancestor in e.ancestors().filter_map(ElementRef::wrap) {
            if super::hidden_control(ancestor)
                || matches!(
                    ancestor.value().name(),
                    "a" | "nav" | "aside" | "footer" | "template"
                )
            {
                return false;
            }
            article |= ancestor.value().name() == "article";
        }
        article
    });
    let date = dates.next()?;
    if dates.next().is_some()
        || date.attr("datetime").is_some()
        || date.child_elements().next().is_some()
    {
        return None;
    }
    let expected = format!("{}年{}月{}日", &digits[..4], &digits[4..6], &digits[6..]);
    (date.text().collect::<String>().trim() == expected).then_some(day)
}

// YYYY-MM/ can be followed by an arbitrary identifier. Never use its
// first digits or the system clock for the day. Require the publisher's
// structured article record to identify this page and confirm the month.
fn month_article_date(path: &str, root: scraper::ElementRef<'_>) -> Option<String> {
    use scraper::ElementRef;
    static MONTH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[-/]((?:19|20)[0-9]{2}-[01][0-9])/").unwrap());
    let month = MONTH.captures(path)?;
    let mut result = None;
    let mut accept = |raw: &str| {
        let value = metadata(raw)?;
        if value.get(..7) != Some(&month[1]) || result.as_ref().is_some_and(|prior| prior != &value)
        {
            return None;
        }
        result = Some(value);
        Some(())
    };
    for node in root.descendants().filter_map(ElementRef::wrap) {
        match node.value().name() {
            _ if node.attr("itemscope").is_some()
                && matches!(
                    node.attr("itemtype"),
                    Some(
                        "http://schema.org/Article"
                            | "https://schema.org/Article"
                            | "http://schema.org/NewsArticle"
                            | "https://schema.org/NewsArticle"
                    )
                ) =>
            {
                let fields = || node.child_elements().filter(|e| e.value().name() == "meta");
                let mut urls = fields().filter(|e| e.attr("itemprop") == Some("url"));
                if urls.next().and_then(|e| e.attr("content")) != Some(path)
                    || urls.next().is_some()
                {
                    continue;
                }
                for field in fields().filter(|e| e.attr("itemprop") == Some("datePublished")) {
                    accept(field.attr("content")?)?;
                }
            }
            "script" if node.attr("type") == Some("application/ld+json") => {
                let Some(raw) = node.text().next().filter(|s| s.contains("datePublished")) else {
                    continue;
                };
                if raw.len() > 256 * 1024 {
                    return None;
                }
                let doc: serde_json::Value = serde_json::from_str(raw).ok()?;
                for item in
                    std::iter::once(&doc).chain(doc["@graph"].as_array().into_iter().flatten())
                {
                    if matches!(item["@type"].as_str(), Some("Article" | "NewsArticle"))
                        && item["mainEntityOfPage"].as_str() == Some(path)
                    {
                        accept(item["datePublished"].as_str()?)?;
                    }
                }
            }
            _ => {}
        }
    }
    result
}

fn metadata(value: &str) -> Option<String> {
    // Normalize localized decimal digits for parsing only. Keep the raw metadata intact.
    let normalized;
    let value = if value.contains(|c| matches!(c,'০'..='৯' | '۰'..='۹' | '٠'..='٩')) {
        normalized = value
            .chars()
            .map(|c| match c {
                '০'..='৯' => char::from(b'0' + (c as u32 - '০' as u32) as u8),
                '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
                '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
                _ => c,
            })
            .collect::<String>();
        &normalized
    } else {
        value
    };
    // Publishers sometimes omit even the separator between YYYYMMDD
    // and HHMM[SS]. Keep the ordinary calendar and clock validation.
    if matches!(value.len(), 12 | 14) && value.bytes().all(|b| b.is_ascii_digit()) {
        return calendar(
            value[..4].parse().ok()?,
            value[4..6].parse().ok()?,
            value[6..8].parse().ok()?,
            &value[8..],
        );
    }
    if let Some(parts) = NUMERIC_DATE.captures(value) {
        let tail = parts.name("tail").map_or("", |value| value.as_str());
        let (year, month, day) = if let Some(compact) = parts.name("compact") {
            let digits = compact.as_str();
            (
                digits[..4].parse().ok()?,
                digits[4..6].parse().ok()?,
                digits[6..].parse().ok()?,
            )
        } else {
            numeric_fields(&parts)?
        };
        return calendar(year, month, day, tail.strip_prefix(" - ").unwrap_or(tail));
    }

    let parts = TEXT_DATES
        .iter()
        .find_map(|pattern| pattern.captures(value))?;
    let day = parts["day"].parse().ok()?;
    if let Some(suffix) = parts.name("suffix") {
        let expected = match day {
            1 | 21 | 31 => "st",
            2 | 22 => "nd",
            3 | 23 => "rd",
            _ => "th",
        };
        if !suffix.as_str().eq_ignore_ascii_case(expected) {
            return None;
        }
    }
    calendar(
        parts["year"].parse().ok()?,
        month(&parts["month"])?,
        day,
        parts.name("tail").map_or("", |value| value.as_str()),
    )
}

fn numeric_fields(parts: &Captures<'_>) -> Option<(u32, u32, u32)> {
    let first: u32 = parts["first"].parse().ok()?;
    let second = parts["second"].parse().ok()?;
    let third: u32 = parts["third"].parse().ok()?;
    if parts["first"].len() == 4 {
        return (parts["third"].len() <= 2).then_some((first, second, third));
    }
    if parts["first"].len() > 2 || matches!(parts["third"].len(), 1 | 3) {
        return None;
    }
    if parts["third"].len() == 2 && first > 31 {
        return Some((expand_year(first), second, third));
    }
    let year = if parts["third"].len() == 4 {
        third
    } else {
        expand_year(third)
    };
    // The Python caller defaults to month-first unless the first number
    // can only be a day. Use a fixed pivot for 2-digit years.
    Some(if first > 12 {
        (year, second, first)
    } else {
        (year, first, second)
    })
}

fn expand_year(year: u32) -> u32 {
    if year < 69 {
        2000 + year
    } else {
        1900 + year
    }
}

fn month(value: &str) -> Option<u32> {
    if let Ok(number) = value.parse() {
        return Some(number);
    }
    let name = value.to_ascii_lowercase();
    [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ]
    .iter()
    .position(|month| {
        name == *month || name == month[..3] || (name == "sept" && *month == "september")
    })
    .map(|index| index as u32 + 1)
}

// A complete, local publication stamp from an identified story footer.
// Do not search arbitrary prose or dates on neighboring stories.
pub(super) fn spanish_stamp(value: &str) -> Option<String> {
    let lower = value.to_ascii_lowercase();
    let (day, rest) = lower.split_once(" de ")?;
    let (month, rest) = rest.split_once(" de ")?;
    let (year, time) = rest.split_once(" a las ")?;
    let months = [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ];
    let month = months.iter().position(|m| *m == month)? as u32 + 1;
    if year.len() != 4
        || day.len() > 2
        || !day.bytes().all(|b| b.is_ascii_digit())
        || time.is_empty()
    {
        return None;
    }
    let year = year.parse().ok()?;
    if !(1900..=2099).contains(&year) {
        return None;
    }
    calendar(year, month, day.parse().ok()?, time)
}

fn calendar(year: u32, month: u32, day: u32, tail: &str) -> Option<String> {
    if year == 0 {
        return None;
    }
    chrono::NaiveDate::from_ymd_opt(year.try_into().ok()?, month, day)?;
    let time = if tail.is_empty() {
        "00:00:00".to_owned()
    } else {
        let tail = tail.strip_prefix(['T', 't', ',']).unwrap_or(tail).trim();
        clock(tail)?
    };
    Some(format!("{year:04}-{month:02}-{day:02}T{time}"))
}

fn clock(value: &str) -> Option<String> {
    // Expand basic ISO times before validating the clock and offset. Reject
    // mixed separators (such as 1234:56) instead of repairing them.
    let expanded;
    let digits = value.bytes().take_while(u8::is_ascii_digit).count();
    let (prefix, suffix) = value.split_at(digits);
    let value = match digits {
        2 if !suffix.starts_with(':') => {
            expanded = format!("{prefix}:00{suffix}");
            &expanded
        }
        4 if !suffix.starts_with(':') => {
            expanded = format!("{}:{}{suffix}", &prefix[..2], &prefix[2..]);
            &expanded
        }
        6 => {
            expanded = format!(
                "{}:{}:{}{suffix}",
                &prefix[..2],
                &prefix[2..4],
                &prefix[4..]
            );
            &expanded
        }
        _ => value,
    };
    // Some publishers append the same ISO offset twice. Strip one exact
    // copy and leave conflicting or malformed offsets to normal validation.
    let value = match value.rfind(['+', '-']) {
        Some(i) if value.len() - i == 6 && value[..i].ends_with(&value[i..]) => &value[..i],
        _ => value,
    };
    let parts = CLOCK.captures(value)?;
    let mut hour: u32 = parts["hour"].parse().ok()?;
    let minute: u32 = parts["minute"].parse().ok()?;
    let second: u32 = parts
        .name("second")
        .map_or("0", |v| v.as_str())
        .parse()
        .ok()?;
    if let Some(meridiem) = parts.name("meridiem") {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour %= 12;
        if meridiem.as_str().eq_ignore_ascii_case("pm") {
            hour += 12;
        }
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut time = format!("{hour:02}:{minute:02}:{second:02}");
    if let Some(fraction) = parts.name("fraction") {
        let digits = fraction.as_str();
        let length = digits.len().min(6);
        let microseconds = &digits[..length];
        if microseconds.bytes().any(|digit| digit != b'0') {
            time.push('.');
            time.push_str(microseconds);
            time.push_str(&"000000"[length..]);
        }
    }
    if let Some(sign) = parts.name("sign") {
        let hours: u32 = parts["offset_hour"].parse().ok()?;
        let minutes: u32 = parts
            .name("offset_minute")
            .map_or("0", |v| v.as_str())
            .parse()
            .ok()?;
        if hours > 23
            || minutes > 59
            || (parts.name("utc_label").is_some() && (hours != 0 || minutes != 0))
        {
            return None;
        }
        let sign = if hours == 0 && minutes == 0 {
            "+"
        } else {
            sign.as_str()
        };
        time.push_str(&format!("{sign}{hours:02}:{minutes:02}"));
    } else if let Some(zone) = parts.name("zone") {
        match zone.as_str().to_ascii_uppercase().as_str() {
            "Z" | "UTC" | "GMT" => time.push_str("+00:00"),
            "ET" | "EST" | "EDT" | "CT" | "CST" | "CDT" | "MT" | "MST" | "MDT" | "PT" | "PST"
            | "PDT" | "IST" | "BST" => {}
            _ => return None,
        }
    }
    Some(time)
}

#[cfg(test)]
mod tests {
    use super::resolve;

    fn date(url: &str, candidates: &[&str]) -> Option<String> {
        let candidates: Vec<_> = candidates
            .iter()
            .map(|value| (*value).to_string())
            .collect();
        resolve(url, &candidates)
    }

    #[test]
    fn first_complete_valid_date_wins() {
        let candidates = [
            "2024-03",
            "2024-02-30",
            "2024-03-02T12:30-5:00",
            "2024-03-03",
        ];
        assert_eq!(
            date("https://example.com/news/2024/Feb/29/story", &candidates).as_deref(),
            Some("2024-02-29T00:00:00")
        );
        for url in [
            "https://example.com/news/2023/02/29/story",
            "https://example.com/news/2024/02/story",
            "https://example.com/news/2024/02/304/story",
            "https://example.com/news/story2024/02/29/story",
        ] {
            assert_eq!(
                date(url, &candidates).as_deref(),
                Some("2024-03-02T12:30:00-05:00")
            );
        }
    }

    #[test]
    fn ambiguous_url_uses_metadata_after_first_failed_date_match() {
        let explicit = "2026-12-18T15:36:59+00:00";
        for path in [
            "outlook-2027-why-markets-rose-2026-12-18",
            "articles/2026/2026-12-18-story",
            "report-2027-2026-12-18",
            "2026/2026.12.18_story",
            "2026-2027/20261218/story",
            "sales-2026-auto-news-20261218-story",
        ] {
            let url = format!("https://example.org/{path}");
            assert_eq!(date(&url, &[explicit]).as_deref(), Some(explicit), "{path}");
            // Unlike the fork, preserve a complete later date if metadata
            // is absent. The scraper treats missing dates as in range.
            assert_eq!(
                date(&url, &[]).as_deref(),
                Some("2026-12-18T00:00:00"),
                "{path}"
            );
        }
    }

    #[test]
    fn compact_url_date_precedes_metadata_only_for_a_complete_calendar_date() {
        let candidates = ["2024-03-01T01:30:00+05:30"];
        for path in ["20240229-story", "20240229/story", "20240229.html"] {
            let url = format!("https://example.org/{path}");
            assert_eq!(
                date(&url, &candidates).as_deref(),
                Some("2024-02-29T00:00:00"),
                "{path}"
            );
        }
        for path in [
            "20230229-story",
            "202402290/",
            "20240229-123/",
            "id20240229/",
            "202402/",
        ] {
            let url = format!("https://example.org/{path}");
            assert_eq!(
                date(&url, &candidates).as_deref(),
                Some(candidates[0]),
                "{path}"
            );
        }
    }

    #[test]
    fn dated_slug_with_numeric_id_is_only_a_fallback() {
        let url = "https://example.org/story-20240229-0130.html";
        assert_eq!(date(url, &[]).as_deref(), Some("2024-02-29T00:00:00"));
        let explicit = "2024-03-01T08:00:00+09:00";
        assert_eq!(date(url, &[explicit]).as_deref(), Some(explicit));
        for path in [
            "story-20230229-0130.html",
            "story-202402-0130",
            "story?ref=x-20240229-0130",
            "story-202402291-0130",
        ] {
            assert_eq!(date(&format!("https://example.org/{path}"), &[]), None);
        }
    }

    #[test]
    fn only_identical_repeated_offsets_are_unambiguous() {
        let explicit = "2026-12-12T12:25:00+07:00";
        assert_eq!(
            date("", &["2026-12-12T12:25:00+07:00+07:00"]).as_deref(),
            Some(explicit)
        );
        assert_eq!(date("", &["2026-12-12T12:25:00+07:00-07:00"]), None);
    }

    #[test]
    fn english_ordinals_require_matching_suffixes() {
        for (input, expected) in [
            ("November 5th, 2025", "2025-11-05T00:00:00"),
            ("11th November 2025", "2025-11-11T00:00:00"),
            ("12th November 2025", "2025-11-12T00:00:00"),
            ("13th November 2025", "2025-11-13T00:00:00"),
            ("21st of November 2025", "2025-11-21T00:00:00"),
            ("21st November 2025", "2025-11-21T00:00:00"),
            ("November 22nd, 2025", "2025-11-22T00:00:00"),
            ("Nov 23RD, 2025 11:15 UTC", "2025-11-23T11:15:00+00:00"),
        ] {
            assert_eq!(date("", &[input]).as_deref(), Some(expected), "{input}");
        }
        for input in [
            "11st November 2025",
            "12nd November 2025",
            "13rd November 2025",
            "November 21th, 2025",
            "November 5st, 2025",
            "November 31st, 2025",
        ] {
            assert_eq!(date("", &[input]), None, "{input}");
        }
    }

    #[test]
    fn saved_metadata_formats() {
        for (input, expected) in [
            ("Tue, 11/24/2026 - 12:00", "2026-11-24T12:00:00"),
            ("2014-9-5T12:00Z", "2014-09-05T12:00:00+00:00"),
            ("2014-12-18 01:01:00 UTC", "2014-12-18T01:01:00+00:00"),
            (
                "2014-12-08T18:26:46.427Z",
                "2014-12-08T18:26:46.427000+00:00",
            ),
            ("20141223 15:21:00", "2014-12-23T15:21:00"),
            ("14-12-28", "2028-12-14T00:00:00"),
            ("Fri Jan 02 10:28:20 EST 2015", "2015-01-02T10:28:20"),
            ("Friday, December 26, 2014,  3:52 PM", "2014-12-26T15:52:00"),
            (
                "Wed, 14 Jan 2015 09:42:15 -0500",
                "2015-01-14T09:42:15-05:00",
            ),
            (
                "2014-12-29T15:32:29.123456789+0530",
                "2014-12-29T15:32:29.123456+05:30",
            ),
        ] {
            assert_eq!(date("", &[input]).as_deref(), Some(expected), "{input}");
        }
    }

    #[test]
    fn incomplete_invalid_and_unknown_values_have_no_date() {
        for input in [
            "",
            "December 2014",
            "2024-04",
            "2024/04/",
            "202402",
            "1900-02-29",
            "0000-01-01",
            "2024-04-31",
            "2014-12-29T24:01:00",
            "2014-12-29T07:00+24:00",
            "2014-12-29T07:60:00",
            "2014-12-29T07:00+00:60",
            "2014-12-29T07:00 invalid",
            "2014-12-29TT07:00",
        ] {
            assert_eq!(
                date("https://example.com/2024/04/story", &[input]),
                None,
                "{input}"
            );
        }
        assert_eq!(
            date("", &["2000-02-29"]).as_deref(),
            Some("2000-02-29T00:00:00")
        );
    }
}
