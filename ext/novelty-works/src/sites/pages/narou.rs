//! Narou API and HTML parsing.

use serde_json::{Value, json};

use super::{attr_value, episode_json, find_between};
use crate::content::{decode_entities, strip_tags};

/// Parses a narou table-of-contents page into episodes JSON.
#[must_use]
pub fn narou_parse_episodes(html: &str) -> Value {
    narou_parse_episodes_on(html, "https://ncode.syosetu.com")
}

/// As [`narou_parse_episodes`], on a sister site's host (Nocturne's is the R18 one).
#[must_use]
pub fn narou_parse_episodes_on(html: &str, host: &str) -> Value {
    let mut episodes = Vec::new();
    let mut pos = 0;
    while let Some(rel) = html[pos..].find("p-eplist__sublist") {
        let idx = pos + rel;
        let after = idx + "p-eplist__sublist".len();
        let next = html[after..]
            .find("p-eplist__sublist")
            .map_or(html.len(), |n| after + n);
        let chunk = &html[idx..next];
        let subtitle_info = chunk.find("p-eplist__subtitle").and_then(|i| {
            let tag_start = chunk[..i].rfind('<').unwrap_or(i);
            let tag_end = chunk[i..].find('>').map(|g| i + g + 1)?;
            let tag = &chunk[tag_start..tag_end];
            let close = chunk[tag_end..].find("</a>").map(|c| tag_end + c)?;
            Some((tag.to_owned(), chunk[tag_end..close].to_owned()))
        });
        let (subtitle, href) = match subtitle_info {
            Some((tag, text)) => (
                Some(decode_entities(&strip_tags(&text)).trim().to_owned()),
                attr_value(&tag, "href"),
            ),
            None => (None, None),
        };
        let url = href.map(|h| {
            if h.starts_with("http") {
                h
            } else {
                format!("{host}{h}")
            }
        });
        let index = url
            .as_deref()
            .and_then(|u| {
                let parts: Vec<&str> = u.split('/').filter(|s| !s.is_empty()).collect();
                parts.iter().rev().find_map(|p| p.parse::<i64>().ok())
            })
            .unwrap_or(0);
        let (update, revised) = chunk.find("p-eplist__update").map_or((None, None), |i| {
            let tag_end = chunk[i..].find('>').map_or(chunk.len(), |g| i + g + 1);
            let end = chunk[tag_end..]
                .find("</div>")
                .map_or(chunk.len(), |c| tag_end + c);
            let raw = strip_tags(&chunk[tag_end..end]);
            let update_text = {
                let mut out = String::new();
                let mut depth = 0;
                for ch in raw.chars() {
                    match ch {
                        '（' | '(' => depth += 1,
                        '）' | ')' => depth = (depth - 1).max(0),
                        _ if depth == 0 => out.push(ch),
                        _ => {}
                    }
                }
                out.trim().to_owned()
            };
            let revised_attr = chunk[i..end]
                .find("<span")
                .and_then(|s| {
                    let tag_end = chunk[i + s..].find('>').map(|g| i + s + g + 1)?;
                    attr_value(&chunk[i + s..tag_end], "title")
                })
                .map(|t| t.replace(" 改稿", "").trim().to_owned());
            (
                if update_text.is_empty() {
                    None
                } else {
                    Some(update_text)
                },
                revised_attr.filter(|r| !r.is_empty()),
            )
        });
        episodes.push(episode_json(
            index,
            subtitle.as_deref(),
            url.as_deref(),
            update.as_deref(),
            revised.as_deref(),
        ));
        pos = next.max(after);
    }
    Value::Array(episodes)
}

/// Parses a narou episode page into `{ title, index, bodyHtml }`.
#[must_use]
pub fn narou_parse_episode(html: &str, is_short: bool) -> Value {
    let title = if is_short {
        find_between(html, "p-novel__title\">", "</h1>")
    } else {
        find_between(html, "p-novel__title--rensai\">", "</h1>")
            .or_else(|| find_between(html, "p-novel__title\">", "</h1>"))
    }
    .map(|t| decode_entities(&strip_tags(t)).trim().to_owned());
    let index = find_between(html, "p-novel__number\">", "</div>")
        .and_then(|t| t.split('/').next())
        .and_then(|n| n.trim().parse::<i64>().ok())
        .or(Some(1));
    let mut body = String::new();
    let mut pos = 0;
    while let Some(rel) = html[pos..].find("p-novel__text") {
        let idx = pos + rel;
        let tag_start = html[..idx].rfind('<').unwrap_or(idx);
        let tag_end = html[idx..].find('>').map_or(html.len(), |g| idx + g + 1);
        let tag = &html[tag_start..tag_end];
        let class = attr_value(tag, "class").unwrap_or_default();
        if class.contains("--preface") || class.contains("--afterword") {
            pos = tag_end;
            continue;
        }
        let close = html[tag_end..]
            .find("</div>")
            .map_or(html.len(), |c| tag_end + c);
        body.push_str(&html[tag_end..close]);
        pos = close + 6;
        if pos >= html.len() {
            break;
        }
    }
    json!({"title": title, "index": index, "bodyHtml": body})
}

fn novel_from_narou(item: &Value, source: &str) -> Value {
    let get_str = |k: &str| item.get(k).and_then(Value::as_str).map(decode_entities);
    let get_i64 = |k: &str| {
        item.get(k).and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
    };
    let ncode = get_str("ncode").unwrap_or_default().to_ascii_lowercase();
    let general_all_no = get_i64("general_all_no");
    let novel_type = get_i64("noveltype")
        .or_else(|| get_i64("novel_type"))
        .or_else(|| {
            Some(if general_all_no.unwrap_or(2) <= 1 {
                2
            } else {
                1
            })
        });
    let genre = item.get("genre").map(|v| match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    });
    json!({
        "source": source,
        "workId": ncode,
        "title": get_str("title"),
        "writer": get_str("writer"),
        "userId": get_i64("userid"),
        "story": get_str("story"),
        "novelType": novel_type,
        "end": get_i64("end"),
        "genreId": genre,
        "isr15": get_i64("isr15"),
        "isbl": get_i64("isbl"),
        "isgl": get_i64("isgl"),
        "iszankoku": get_i64("iszankoku"),
        "istensei": get_i64("istensei"),
        "istenni": get_i64("istenni"),
        "keyword": get_str("keyword"),
        "globalPoint": get_i64("global_point"),
        "fav": get_i64("fav_novel_cnt"),
        "reviewCount": get_i64("review_cnt"),
        "rateCount": get_i64("all_hyoka_cnt"),
        "allPoint": get_i64("all_point").or_else(|| get_i64("global_point")),
        "pointCount": get_i64("all_hyoka_cnt"),
        "dailyPoint": get_i64("daily_point"),
        "weeklyPoint": get_i64("weekly_point"),
        "monthlyPoint": get_i64("monthly_point"),
        "quarterPoint": get_i64("quarter_point"),
        "yearlyPoint": get_i64("yearly_point"),
        "generalAllNo": general_all_no,
        "totalChars": get_i64("length"),
        "novelUpdatedAt": get_str("novelupdated_at").or_else(|| get_str("novel_updated_at")),
        "cachedAt": null,
        "isPrivate": false,
    })
}

/// Parses a narou API JSON response into `{ allCount, novels }`.
/// # Errors
/// Returns an error message when the operation fails.
pub fn narou_parse_api(text: &str) -> Result<Value, String> {
    narou_parse_api_as(text, "narou")
}

/// As [`narou_parse_api`], for a Syosetu sister site whose works are kept apart in the database.
/// # Errors
/// Returns an error message when the operation fails.
pub fn narou_parse_api_as(text: &str, source: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let items = match value {
        Value::Array(items) => items,
        other => vec![other],
    };
    let all_count = items
        .first()
        .and_then(|m| m.get("allcount"))
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0);
    let novels: Vec<Value> = items
        .iter()
        .skip(1)
        .map(|item| novel_from_narou(item, source))
        .collect();
    Ok(json!({"allCount": all_count, "novels": novels}))
}

/// A date as the writer pages write it: 2012年07月30日.
fn dates_in(text: &str) -> Vec<(usize, String)> {
    let bytes: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut parts: Vec<String> = Vec::new();
            let mut j = i;
            for mark in ['年', '月', '日'] {
                let mut num = String::new();
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    num.push(bytes[j]);
                    j += 1;
                }
                if num.is_empty() || j >= bytes.len() || bytes[j] != mark {
                    parts.clear();
                    break;
                }
                parts.push(num);
                j += 1;
            }
            if parts.len() == 3 && parts[0].len() == 4 {
                let at: usize = text.char_indices().nth(start).map_or(0, |(b, _)| b);
                out.push((at, format!("{}年{}月{}日", parts[0], parts[1], parts[2])));
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// The page with whole blocks taken out, contents and all: what a
/// script or a style says is not words on the page.
fn without_blocks(html: &str, tags: &[&str]) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while pos < html.len() {
        let mut nearest: Option<(usize, &str)> = None;
        for tag in tags {
            let open = format!("<{tag}");
            let mut from = pos;
            while let Some(rel) = lower[from..].find(&open) {
                let at = from + rel;
                let after = lower[at + open.len()..].chars().next();
                if after.is_some_and(|c| c == '>' || c.is_whitespace() || c == '/') {
                    if nearest.is_none_or(|(had, _)| at < had) {
                        nearest = Some((at, tag));
                    }
                    break;
                }
                from = at + open.len();
            }
        }
        let Some((at, tag)) = nearest else {
            out.push_str(&html[pos..]);
            break;
        };
        out.push_str(&html[pos..at]);
        let close = format!("</{tag}>");
        pos = lower[at..]
            .find(&close)
            .map_or(html.len(), |rel| at + rel + close.len());
    }
    out
}

/// Where an element carrying `class` as one token of its class
/// attribute stands: the whole element and its inside. Only the
/// class attribute counts, never the class name standing in a
/// script, a style, a comment or the words of the page.
fn element_range_by_class(html: &str, class: &str) -> Option<(usize, usize, usize, usize)> {
    let lower = html.to_ascii_lowercase();
    let mut pos = 0;
    while pos < html.len() {
        let open = lower[pos..].find('<').map(|rel| pos + rel)?;
        // A comment is not an element, and what stands in it is not
        // the page's marking either.
        if lower[open..].starts_with("<!--") {
            pos = lower[open..]
                .find("-->")
                .map_or(html.len(), |rel| open + rel + 3);
            continue;
        }
        let tag: String = html[open + 1..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        if tag.is_empty() {
            pos = open + 1;
            continue;
        }
        // The end of the opening tag, quoted attribute values and all.
        let mut gt = None;
        let mut quote: Option<char> = None;
        for (rel, c) in html[open..].char_indices() {
            if let Some(q) = quote {
                if c == q {
                    quote = None;
                }
            } else if c == '"' || c == '\'' {
                quote = Some(c);
            } else if c == '>' {
                gt = Some(open + rel);
                break;
            }
        }
        let gt = gt?;
        let opening = &html[open..=gt];
        pos = gt + 1;
        if !class_tokens(opening).any(|token| token == class) {
            continue;
        }
        if opening[..opening.len() - 1].trim_end().ends_with('/') {
            return Some((open, gt + 1, gt + 1, gt + 1));
        }
        let inner_start = gt + 1;
        let open_tag = format!("<{tag}");
        let close_tag = format!("</{tag}>");
        let mut depth = 1usize;
        let mut at = inner_start;
        while at < html.len() {
            if lower[at..].starts_with("<!--") {
                at = lower[at..]
                    .find("-->")
                    .map_or(html.len(), |rel| at + rel + 3);
                continue;
            }
            let next_open = lower[at..].find(&open_tag).map(|r| at + r).filter(|&o| {
                lower[o + open_tag.len()..]
                    .chars()
                    .next()
                    .is_some_and(|c| c == '>' || c.is_whitespace() || c == '/')
            });
            let next_close = lower[at..].find(&close_tag).map(|r| at + r);
            match (next_open, next_close) {
                (Some(o), Some(c)) if o < c => {
                    depth += 1;
                    at = o + open_tag.len();
                }
                (_, Some(c)) => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((open, c + close_tag.len(), inner_start, c));
                    }
                    at = c + close_tag.len();
                }
                _ => return None,
            }
        }
        return None;
    }
    None
}

/// The tokens of an opening tag's class attribute, if it has one.
fn class_tokens(opening: &str) -> impl Iterator<Item = &str> {
    let lower = opening.to_ascii_lowercase();
    let value = (|| {
        let mut from = 0;
        while let Some(rel) = lower[from..].find("class") {
            let at = from + rel;
            from = at + "class".len();
            // A whole attribute name, not the end of another one
            // (data-class and the like are not it).
            let before_ok = opening[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
            if !before_ok {
                continue;
            }
            let rest = opening[from..].trim_start();
            let Some(rest) = rest.strip_prefix('=') else {
                continue;
            };
            let rest = rest.trim_start();
            if let Some(quoted) = rest.strip_prefix(['"', '\'']) {
                let quote = rest.chars().next().unwrap_or('"');
                let end = quoted.find(quote).unwrap_or(quoted.len());
                return &quoted[..end];
            }
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .unwrap_or(rest.len());
            return &rest[..end];
        }
        ""
    })();
    value.split_whitespace()
}

/// The inside of the first element carrying `class` as a whole class
/// name, nested elements of the same tag counted. The writer pages
/// mark the article with classes; what stands outside them (the time,
/// the pager, the comments) is not the article.
fn element_by_class<'a>(html: &'a str, class: &str) -> Option<&'a str> {
    let (_, _, inner_start, inner_end) = element_range_by_class(html, class)?;
    Some(&html[inner_start..inner_end])
}

/// The page with every element carrying `class` taken out whole.
fn without_element_by_class(html: &str, class: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((start, end, _, _)) = element_range_by_class(rest, class) {
        out.push_str(&rest[..start]);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// A weekday and a time at the head, as the writer pages write them
/// after the date: （土） 12:34 is not body.
fn without_when(text: &str) -> &str {
    let mut rest = text.trim_start();
    if rest.starts_with('（')
        && let Some(end) = rest.find('）')
    {
        rest = rest[end + '）'.len_utf8()..].trim_start();
    }
    let bytes = rest.as_bytes();
    if bytes.len() >= 5
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b':'
        && bytes[3].is_ascii_digit()
        && bytes[4].is_ascii_digit()
    {
        rest = rest[5..].trim_start();
    }
    rest
}

fn plain(html: &str) -> String {
    let cleaned = without_blocks(html, &["script", "style", "noscript", "head"]);
    let broken = cleaned
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</p>", "\n")
        .replace("</div>", "\n")
        .replace("</li>", "\n");
    decode_entities(&strip_tags(&broken))
}

fn tidy(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() && lines.last().is_some_and(|last: &&str| last.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    lines.join("\n").trim().to_owned()
}

/// The entries of a writer's activity report list page, newest first as
/// the page has them. The side column repeats the newest few; each entry
/// is taken once, from where it first stands.
#[must_use]
pub fn narou_parse_blog_list(html: &str) -> Vec<crate::types::AuthorBlog> {
    let mut out: Vec<crate::types::AuthorBlog> = Vec::new();
    let mut pos = 0;
    while let Some(rel) = html[pos..].find("/mypageblog/view/userid/") {
        let at = pos + rel;
        let rest = &html[at..];
        let Some(key_at) = rest.find("/blogkey/") else {
            break;
        };
        let key_start = at + key_at + "/blogkey/".len();
        let key: String = html[key_start..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        pos = key_start + key.len();
        if key.is_empty() || out.iter().any(|entry| entry.key == key) {
            continue;
        }
        let Some(tag_end) = html[at..].find('>').map(|g| at + g + 1) else {
            break;
        };
        let Some(close) = html[tag_end..].find("</a>").map(|c| tag_end + c) else {
            break;
        };
        let title = plain(&html[tag_end..close]).trim().to_owned();
        if title.is_empty() {
            continue;
        }
        let mut before_at = at.saturating_sub(4000);
        while before_at > 0 && !html.is_char_boundary(before_at) {
            before_at -= 1;
        }
        let before = &html[before_at..at];
        let date = dates_in(&plain(before))
            .last()
            .map_or_else(String::new, |(_, date)| date.clone());
        let after = &html[close + 4..];
        let mut end = after
            .find("/mypageblog/view/userid/")
            .unwrap_or_else(|| after.len().min(4000));
        while end > 0 && !after.is_char_boundary(end) {
            end -= 1;
        }
        let excerpt_text = tidy(&plain(&after[..end.min(after.len())]));
        let excerpt: String = excerpt_text.chars().take(140).collect();
        out.push(crate::types::AuthorBlog {
            key,
            title,
            date,
            excerpt: (!excerpt.is_empty()).then_some(excerpt),
        });
    }
    out
}

/// One activity report entry whole: its title, date and body.
///
/// The page marks the article: the headline, the info line with the
/// date, and the first item of the blog panel is the body. What
/// stands after it in the panel (the pager, the comments) and the
/// time in the info line are not body. A page without that marking
/// is read from its heading, and a date that cannot be read does
/// not leave the body empty. The heading and date may stand inside
/// a `header`, so that is not taken out whole.
#[must_use]
pub fn narou_parse_blog_post(html: &str) -> crate::types::AuthorBlogPost {
    // What a script or a style says is not the page's marking: the
    // classes are looked for only once those blocks are out.
    let marked = without_blocks(html, &["script", "style", "noscript", "head"]);
    if let Some(body_html) = element_by_class(&marked, "p-blogview")
        .and_then(|panel| element_by_class(panel, "c-panel__item"))
    {
        let title = element_by_class(&marked, "c-panel__headline")
            .map(|raw| tidy(&plain(raw)))
            .filter(|title| !title.is_empty())
            .or_else(|| {
                find_between(html, "<title>", "</title>").map(|raw| {
                    plain(raw)
                        .split('｜')
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_owned()
                })
            })
            .unwrap_or_default();
        let date = element_by_class(&marked, "p-blogview__info")
            .and_then(|raw| {
                dates_in(&plain(raw))
                    .into_iter()
                    .next()
                    .map(|(_, date)| date)
            })
            .unwrap_or_default();
        // The info line with the date stands inside the first item
        // on the writer page; it is told apart above, and is not body.
        let body = tidy(&plain(&without_element_by_class(
            body_html,
            "p-blogview__info",
        )));
        if !body.is_empty() {
            return crate::types::AuthorBlogPost { title, date, body };
        }
    }
    let cleaned = without_blocks(
        html,
        &[
            "script", "style", "noscript", "head", "footer", "nav", "aside",
        ],
    );
    let heading = find_between(&cleaned, "<h1", "</h1>")
        .and_then(|raw| raw.split_once('>').map(|(_, text)| text.to_owned()))
        .map(|raw| plain(&raw).trim().to_owned())
        .filter(|title| !title.is_empty());
    let title = heading
        .or_else(|| {
            find_between(html, "<title>", "</title>").map(|raw| {
                plain(raw)
                    .split('｜')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            })
        })
        .unwrap_or_default();
    // From the heading on, when there is one: what stands before it is
    // the page around the entry, not the entry.
    let article = cleaned
        .to_ascii_lowercase()
        .find("<h1")
        .map_or_else(|| &cleaned[..], |at| &cleaned[at..]);
    let text = tidy(&plain(article));
    let dates = dates_in(&text);
    let (date, rest) = match dates.first() {
        Some((at, date)) => (date.clone(), without_when(&text[at + date.len()..])),
        None => (String::new(), &text[..]),
    };
    let mut end = rest.len();
    for mark in [
        "最新の活動報告",
        "前の活動報告",
        "次の活動報告",
        "コメントを書く",
        "コメント一覧",
        "小説家になろう 小説を読もう",
    ] {
        if let Some(found) = rest.find(mark) {
            end = end.min(found);
        }
    }
    let mut body = rest[..end].trim().to_owned();
    if !title.is_empty() && body.starts_with(&title) {
        body = body[title.len()..].trim_start().to_owned();
    }
    // The heading and the date may stand either way round; what is
    // left of them at the head is not body either.
    if !date.is_empty() && body.starts_with(&date) {
        body = without_when(&body[date.len()..]).to_owned();
    }
    if !title.is_empty() && body.starts_with(&title) {
        body = body[title.len()..].trim_start().to_owned();
    }
    crate::types::AuthorBlogPost { title, date, body }
}

/// The N-codes a writer's bookmark page links to, in the page's order.
#[must_use]
pub fn narou_parse_bookmarks(html: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut pos = 0;
    while let Some(rel) = html[pos..].find("ncode.syosetu.com/") {
        let at = pos + rel + "ncode.syosetu.com/".len();
        let code: String = html[at..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_lowercase();
        pos = at + code.len().max(1);
        if code.starts_with('n')
            && code.len() > 2
            && code[1..].chars().any(|c| c.is_ascii_digit())
            && !out.contains(&code)
        {
            out.push(code);
        }
    }
    out
}

#[cfg(test)]
mod blog_tests {
    use super::*;

    #[test]
    fn a_blog_list_reads_once_each_with_its_date() {
        let html = "<div>2012年07月30日 <a href=\"https://mypage.syosetu.com/mypageblog/view/userid/1/blogkey/abc/\">題</a><p>本文の出だし</p></div>\
                    <div>最新の活動報告 2012年07月30日 <a href=\"https://mypage.syosetu.com/mypageblog/view/userid/1/blogkey/abc/\">題</a></div>";
        let list = narou_parse_blog_list(html);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].key, "abc");
        assert_eq!(list[0].date, "2012年07月30日");
        assert!(
            list[0]
                .excerpt
                .as_deref()
                .is_some_and(|e| e.contains("本文の出だし"))
        );
    }

    #[test]
    fn a_blog_post_is_the_article_not_the_page() {
        let html = "<html><head><title>題｜活動報告</title><style>.x</style></head>\
                    <body><header>小説家になろう メニュー</header>\
                    <script>var tracking = 1;</script>\
                    <article><h1>題</h1><p>2026年01月02日</p><p>本文です。</p>\
                    <script>alert('x')</script><style>p</style></article>\
                    <aside>最新の活動報告 別の題</aside>\
                    <footer>小説家になろう 小説を読もう</footer></body></html>";
        let post = narou_parse_blog_post(html);
        assert_eq!(post.title, "題");
        assert_eq!(post.date, "2026年01月02日");
        assert_eq!(post.body, "本文です。");
    }

    #[test]
    fn a_blog_post_reads_the_panel_not_the_pager_or_comments() {
        // As the writer page stands: the headline in a header, the
        // info line with the weekday and time inside the first item
        // of the panel (so the body does not begin with the date),
        // and the pager and comments as later items of the panel.
        // A script, a style and a comment naming the same classes
        // before them are not the marking and must not be read as it.
        let html = "<html><head><title>題｜活動報告</title>                    <style>.p-blogview .c-panel__item { color: red; }</style></head><body>                    <script>var mark = \"p-blogview c-panel__item c-panel__headline p-blogview__info\";</script>                    <!-- <div class=\"p-blogview\"><div class=\"c-panel__item\">偽の本文</div></div> -->                    <header><div class=\"c-panel__headline\">題</div></header>                    <div class=\"c-panel__body p-blogview\">                    <div class=\"c-panel__item\">                    <div class=\"p-blogview__info\">2026年01月03日（土） 12:34</div>                    <p>本文です。</p><div><p>続きです。</p></div></div>                    <div class=\"c-panel__item\">前の活動報告 次の活動報告</div>                    <div class=\"c-panel__item\">コメント一覧 コメントの書き込みはログインが必要です。</div>                    </div><footer>小説家になろう 小説を読もう</footer></body></html>";
        let post = narou_parse_blog_post(html);
        assert_eq!(post.title, "題");
        assert_eq!(post.date, "2026年01月03日");
        assert_eq!(post.body, "本文です。\n続きです。");
    }

    #[test]
    fn a_blog_post_heading_inside_a_header_still_stands() {
        let html = "<body><header><h1>題</h1><p>2026年01月03日（土） 12:34</p></header>                    <p>本文です。</p><p>コメント一覧</p></body>";
        let post = narou_parse_blog_post(html);
        assert_eq!(post.title, "題");
        assert_eq!(post.date, "2026年01月03日");
        assert_eq!(post.body, "本文です。");
    }

    #[test]
    fn a_blog_post_without_a_date_still_has_its_body() {
        let html = "<body><script>var x = 1;</script><h1>題</h1><p>日付のない本文。</p></body>";
        let post = narou_parse_blog_post(html);
        assert_eq!(post.date, "");
        assert_eq!(post.body, "日付のない本文。");
    }

    #[test]
    fn a_blog_list_excerpt_holds_no_script_or_style() {
        let html = "<div>2026年01月02日 <a href=\"https://mypage.syosetu.com/mypageblog/view/userid/1/blogkey/abc/\">題</a>\
                    <script>var tracking = 1;</script><style>.x</style><p>本文の出だし</p></div>";
        let list = narou_parse_blog_list(html);
        let excerpt = list[0].excerpt.as_deref().unwrap_or_default();
        assert!(excerpt.contains("本文の出だし"), "{excerpt}");
        assert!(
            !excerpt.contains("tracking") && !excerpt.contains(".x"),
            "{excerpt}"
        );
    }

    #[test]
    fn bookmark_codes_stand_in_page_order_once() {
        let html = "<a href=\"https://ncode.syosetu.com/n1234ab/\">a</a>\
                    <a href=\"https://ncode.syosetu.com/n9999zz/\">b</a>\
                    <a href=\"https://ncode.syosetu.com/n1234ab/2/\">a2</a>";
        assert_eq!(narou_parse_bookmarks(html), ["n1234ab", "n9999zz"]);
    }
}
