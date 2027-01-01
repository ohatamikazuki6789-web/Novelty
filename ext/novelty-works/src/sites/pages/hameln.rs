//! Hameln (syosetu.org) HTML parsers: the detail table, the contents, lists, an episode.
//!
//! The site has no API. Its pages are plain tables and links, read tolerantly:
//! a label that is not there leaves its field unset rather than failing the work.

use serde_json::{Value, json};

use super::episode_json;
use crate::content::{decode_entities, strip_tags};

/// The text of a fragment, tags gone and space folded.
fn text_of(html: &str) -> String {
    decode_entities(&strip_tags(html))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The digits of a text as a number: "34,383文字" is 34383.
fn number_in(text: &str) -> Option<i64> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The cell after a row whose first cell is `label`, on the detail page.
fn row<'a>(html: &'a str, label: &str) -> Option<&'a str> {
    let inner = |cell: &'a str| cell.split_once('>').map_or(cell, |(_, rest)| rest);
    let mut rest = html;
    while let Some(at) = rest.find("<tr") {
        rest = &rest[at..];
        let end = rest.find("</tr>").unwrap_or(rest.len());
        let cells: Vec<&str> = rest[..end]
            .split("<td")
            .skip(1)
            .map(|cell| inner(cell).split("</td").next().unwrap_or(cell))
            .collect();
        if cells.first().is_some_and(|cell| text_of(cell) == label) {
            return cells.get(1).copied();
        }
        // The label may stand in a <th> before the first <td>.
        let head = rest[..end].split("<td").next().unwrap_or_default();
        if text_of(head) == label {
            return cells.first().copied();
        }
        rest = &rest[end..];
    }
    None
}

fn row_text(html: &str, labels: &[&str]) -> Option<String> {
    labels
        .iter()
        .find_map(|label| row(html, label))
        .map(text_of)
        .filter(|text| !text.is_empty())
}

/// "2025年11月09日(日) 22:20" or "2025/11/09 22:20" as "2025-11-09 22:20".
fn date_in(text: &str) -> Option<String> {
    let digits: Vec<i64> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    if digits.len() < 3 || digits[0] < 2000 {
        return None;
    }
    let (hour, minute) = (
        digits.get(3).copied().unwrap_or(0),
        digits.get(4).copied().unwrap_or(0),
    );
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        digits[0], digits[1], digits[2], hour, minute
    ))
}

/// A work from its detail page (`?mode=ss_detail&nid=`), with the contents page
/// telling how many episodes there are when the detail page does not.
/// # Errors
/// When the page has no title: an age check, or a work that is gone.
pub fn hameln_parse_work(detail: &str, contents: &str, work_id: &str) -> Result<Value, String> {
    let title = row_text(detail, &["タイトル"]).ok_or_else(|| "タイトルがありません".to_owned())?;
    let status = row_text(detail, &["話数", "状態"]).unwrap_or_default();
    let episodes = hameln_parse_toc(contents, work_id);
    let count = episodes.as_array().map_or(0, Vec::len);
    // No contents page is no evidence of a short work: only the status, or a
    // single episode actually seen, says so.
    let short = status.contains("短編") || (count == 1 && !status.contains("連載"));
    let known = short || count > 0 || status.contains("連載") || status.contains("完結");
    let total = row_text(detail, &["合計文字数", "総文字数", "文字数"])
        .and_then(|text| number_in(&text))
        .or_else(|| row_text(detail, &["文字数/話数"]).and_then(|text| number_in(&text)));
    let keywords: Vec<String> = ["原作", "必須タグ", "タグ"]
        .iter()
        .filter_map(|label| row(detail, label))
        .flat_map(|cell| {
            cell.split("<a")
                .skip(1)
                .filter_map(|part| part.split('>').nth(1))
                .map(|part| text_of(part.split("</a").next().unwrap_or(part)))
                .filter(|tag| !tag.is_empty())
                .collect::<Vec<_>>()
        })
        .collect();
    Ok(json!({
        "source": "hameln",
        "workId": work_id,
        "title": title,
        "writer": row_text(detail, &["作者"]),
        "story": row_text(detail, &["あらすじ"]),
        "novelType": if short { Some(2) } else if known { Some(1) } else { None },
        "end": if short || status.contains("完結") {
            Some(0)
        } else if known {
            Some(1)
        } else {
            None
        },
        "keyword": keywords.join(" "),
        "allPoint": row_text(detail, &["総合評価"]).and_then(|text| number_in(&text)),
        "generalAllNo": if short {
            Some(1)
        } else if count > 0 {
            i64::try_from(count).ok()
        } else {
            None
        },
        "totalChars": total,
        "novelUpdatedAt": row_text(detail, &["最終投稿日", "最終更新日", "更新日"])
            .and_then(|text| date_in(&text)),
    }))
}

/// The contents: one entry per episode link, in the order they stand. A work
/// with its text on the contents page itself is one episode.
#[must_use]
pub fn hameln_parse_toc(html: &str, work_id: &str) -> Value {
    let mut episodes = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(".html\"") {
        let before = &rest[..at];
        let Some(href_at) = before.rfind("href=\"") else {
            rest = &rest[at + 6..];
            continue;
        };
        let href = &before[href_at + 6..];
        let number = href
            .trim_start_matches("./")
            .rsplit('/')
            .next()
            .unwrap_or_default();
        let ours = href.starts_with("./")
            || href.contains(&format!("/novel/{work_id}/"))
            || number.chars().all(|c| c.is_ascii_digit()) && !href.contains('/');
        if !ours || number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
            rest = &rest[at + 6..];
            continue;
        }
        let after = &rest[at + 6..];
        let subtitle = after
            .split('>')
            .nth(1)
            .map(|part| text_of(part.split("</a").next().unwrap_or(part)))
            .filter(|text| !text.is_empty());
        // The date stands in the same row, after the link.
        let row_end = after.find("</tr>").unwrap_or_else(|| after.len().min(600));
        let update = date_in(&text_of(&after[..row_end.min(after.len())]));
        let url = format!("https://syosetu.org/novel/{work_id}/{number}.html");
        if episodes
            .iter()
            .all(|episode: &Value| episode["url"] != url.as_str())
        {
            let index = i64::try_from(episodes.len() + 1).unwrap_or(1);
            // As on Kakuyomu, the contents date is the revision mark.
            episodes.push(episode_json(
                index,
                subtitle.as_deref(),
                Some(&url),
                update.as_deref(),
                update.as_deref(),
            ));
        }
        rest = after;
    }
    if episodes.is_empty() && html.contains("id=\"honbun\"") {
        episodes.push(episode_json(
            1,
            None,
            Some(&format!("https://syosetu.org/novel/{work_id}/")),
            None,
            None,
        ));
    }
    Value::Array(episodes)
}

/// Works of a search or ranking page: every `/novel/{id}/` title link, with
/// what stands after it until the next work.
#[must_use]
pub fn hameln_parse_list(html: &str, page: i32) -> Value {
    // Title links stand both as /novel/{id}/ and as ?mode=ss_detail&nid={id};
    // read the second as the first.
    let normalized = html
        .replace("?mode=ss_detail&amp;nid=", "/novel/")
        .replace("?mode=ss_detail&nid=", "/novel/");
    let html = normalized.as_str();
    let mut novels = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("/novel/") {
        // A work link, not a URL written in a story: it stands in an href.
        let before = &rest[..at];
        let in_href = before
            .rfind("href=")
            .is_some_and(|href| before.len() - href < 48 && !before[href..].contains('>'));
        if !in_href {
            rest = &rest[at + 7..];
            continue;
        }
        let after = &rest[at + 7..];
        let id: String = after.chars().take_while(char::is_ascii_digit).collect();
        let tail = &after[id.len()..];
        // /novel/{id}/, /novel/{id} (a rewritten ss_detail link), quoted either way.
        // An episode link /novel/{id}/{n}.html is not a work.
        if id.is_empty()
            || !tail.starts_with("/\"")
                && !tail.starts_with("/'")
                && !tail.starts_with('"')
                && !tail.starts_with('\'')
        {
            rest = after;
            continue;
        }
        let Some(close) = tail.find('>') else { break };
        let inner = &tail[close + 1..];
        let title = text_of(inner.split("</a").next().unwrap_or(inner));
        rest = inner;
        if title.is_empty() || novels.iter().any(|n: &Value| n["workId"] == id.as_str()) {
            continue;
        }
        // What follows until the next work: the writer, the date, the story, the counts.
        let chunk_end = rest.find("/novel/").unwrap_or_else(|| rest.len().min(6000));
        let chunk = &rest[..chunk_end.min(rest.len())];
        let plain = text_of(chunk);
        let writer = chunk
            .split("uid=")
            .nth(1)
            .and_then(|part| part.split('>').nth(1))
            .map(|part| text_of(part.split("</a").next().unwrap_or(part)))
            .filter(|name| !name.is_empty());
        let updated = updated_in(&plain);
        let favorites = plain.split("お気に入り：").nth(1).and_then(number_in);
        novels.push(json!({
            "source": "hameln",
            "workId": id,
            "title": title,
            "writer": writer,
            "story": story_in(chunk),
            "fav": favorites,
            "novelUpdatedAt": updated,
        }));
    }
    let all_count = html
        .split("件)")
        .next()
        .and_then(|head| head.rsplit('(').next())
        .and_then(number_in)
        .unwrap_or_else(|| i64::try_from(novels.len()).unwrap_or(0));
    json!({
        "novels": novels,
        "allCount": all_count,
        "hasNextPage": has_next_page(html, page)
            || (novels.len() >= 20 && all_count > i64::from(page) * 20),
    })
}

/// The update date of a list chunk, its time kept: the date and the time
/// stand as two words, "2025/11/09 22:20", and are read together.
fn updated_in(plain: &str) -> Option<String> {
    let words: Vec<&str> = plain.split_whitespace().collect();
    words.iter().enumerate().find_map(|(at, word)| {
        if !word.contains('/') && !word.contains('年') {
            return None;
        }
        let with_time = words
            .get(at + 1)
            .filter(|next| next.contains(':'))
            .map(|next| format!("{word} {next}"));
        date_in(with_time.as_deref().unwrap_or(word))
    })
}

/// Whether a list goes on: a link to a page after this one, or a "next" link.
/// A "previous" link alone, on the last page, is not one.
fn has_next_page(html: &str, page: i32) -> bool {
    if html.contains("次へ") || html.contains("次のページ") {
        return true;
    }
    html.split("page=").skip(1).any(|rest| {
        rest.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse::<i32>()
            .is_ok_and(|next| next > page)
    })
}

/// The longest run of plain text in a list chunk is the story.
fn story_in(chunk: &str) -> Option<String> {
    chunk
        .split('<')
        .filter_map(|part| part.split('>').nth(1))
        .map(text_of)
        .filter(|text| text.chars().count() >= 40)
        .max_by_key(|text| text.chars().count())
}

/// An episode's page: its title, and the body in `div#honbun`.
#[must_use]
pub fn hameln_parse_episode(html: &str) -> Value {
    let title = html
        .split("<title>")
        .nth(1)
        .and_then(|part| part.split("</title>").next())
        .map(text_of)
        .map(|title| {
            title
                .split(" - ハーメルン")
                .next()
                .unwrap_or(&title)
                .trim()
                .to_owned()
        });
    let body = html
        .split("id=\"honbun\"")
        .nth(1)
        .and_then(|part| part.split_once('>').map(|(_, rest)| rest))
        .map_or_else(String::new, |rest| {
            let mut end = rest.len();
            for marker in ["id=\"atogaki\"", "id=\"footer\"", "class=\"footer\""] {
                if let Some(at) = rest.find(marker) {
                    // Back up to the tag that opens it.
                    end = end.min(rest[..at].rfind('<').unwrap_or(at));
                }
            }
            rest[..end].to_owned()
        });
    json!({ "title": title, "bodyHtml": body })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DETAIL: &str = r#"<div id="main"><table>
      <tr><td>タイトル</td><td>テスト作品</td></tr>
      <tr><td>作者</td><td><a href="?mode=user&uid=42">作者名</a></td></tr>
      <tr><td>あらすじ</td><td>あらすじ文</td></tr>
      <tr><td>原作</td><td><a href="?mode=search&genre=1">原作名</a></td></tr>
      <tr><td>タグ</td><td><a href="?mode=search&word=x">転生</a> <a href="?mode=search&word=y">オリ主</a></td></tr>
      <tr><td>話数</td><td>連載(連載中) 3話</td></tr>
      <tr><td>合計文字数</td><td>34,383文字</td></tr>
      <tr><td>総合評価</td><td>1,234pt</td></tr>
      <tr><td>最終投稿日</td><td>2025年11月09日(日) 22:20</td></tr>
    </table></div>"#;
    const TOC: &str = r#"<span itemprop="name">テスト作品</span><table><tbody>
      <tr><td><a href="./1.html">第一話</a></td><td><nobr>2025年11月01日(土) 10:00</nobr></td></tr>
      <tr><td colspan="2">章タイトル</td></tr>
      <tr><td><a href="./2.html">第二話</a></td><td><nobr>2025年11月09日(日) 22:20</nobr></td></tr>
    </tbody></table>"#;

    #[test]
    fn a_work_is_read_from_its_detail_and_contents() {
        let novel = hameln_parse_work(DETAIL, TOC, "123").unwrap();
        assert_eq!(novel["source"], "hameln");
        assert_eq!(novel["title"], "テスト作品");
        assert_eq!(novel["writer"], "作者名");
        assert_eq!(novel["end"], 1);
        assert_eq!(novel["generalAllNo"], 2);
        assert_eq!(novel["totalChars"], 34383);
        assert_eq!(novel["novelUpdatedAt"], "2025-11-09 22:20");
        assert_eq!(novel["keyword"], "原作名 転生 オリ主");
        let toc = hameln_parse_toc(TOC, "123");
        assert_eq!(toc[0]["subtitle"], "第一話");
        assert_eq!(toc[0]["url"], "https://syosetu.org/novel/123/1.html");
        assert_eq!(toc[1]["index"], 2);
    }

    #[test]
    fn a_list_and_an_episode_are_read() {
        let list = hameln_parse_list(
            r#"<h2>検索 (2件)</h2><a href="/novel/123/">作品A</a>
               <a href="?mode=user&uid=42">作者名</a> 2025/11/09 22:20
               <p>これはあらすじの文章で、四十文字以上ある長い説明文です。続きもここに書かれています。</p>
               通算UA：10,076｜お気に入り：48｜感想：0
               <a href="/novel/456/">作品B</a>"#,
            1,
        );
        assert_eq!(list["allCount"], 2);
        assert_eq!(list["novels"][0]["title"], "作品A");
        assert_eq!(list["novels"][0]["writer"], "作者名");
        assert_eq!(list["novels"][0]["fav"], 48);
        assert_eq!(list["novels"][0]["novelUpdatedAt"], "2025-11-09 22:20");
        assert_eq!(list["hasNextPage"], false);
        // Title links as ?mode=ss_detail&nid=, and a URL in a story is no work.
        let detail_links = hameln_parse_list(
            r#"<a href="?mode=ss_detail&nid=789">作品C</a>
               <p>前作はこちら https://syosetu.org/novel/999/ です</p>
               <a href="https://syosetu.org/novel/321/">作品D</a>"#,
            1,
        );
        assert_eq!(detail_links["novels"].as_array().unwrap().len(), 2);
        assert_eq!(detail_links["novels"][0]["workId"], "789");
        assert_eq!(detail_links["novels"][1]["workId"], "321");
        // The last page links back only; a page after this one is a next page.
        assert!(!has_next_page(r#"<a href="?page=1">前へ</a>"#, 2));
        assert!(has_next_page(r#"<a href="?page=3">3</a>"#, 2));
        // No contents page: a work is not called short or finished for that.
        let unknown = hameln_parse_work(
            "<table><tr><td>タイトル</td><td>作品</td></tr></table>",
            "",
            "123",
        )
        .unwrap();
        assert!(unknown["novelType"].is_null());
        assert!(unknown["end"].is_null());
        assert!(unknown["generalAllNo"].is_null());
        let episode = hameln_parse_episode(
            "<title>第一話 - ハーメルン</title><div id=\"honbun\"><p id=\"1\">本文</p></div><div id=\"footer\">x</div>",
        );
        assert_eq!(episode["title"], "第一話");
        assert!(episode["bodyHtml"].as_str().unwrap().contains("本文"));
        assert!(!episode["bodyHtml"].as_str().unwrap().contains("footer"));
    }
}
