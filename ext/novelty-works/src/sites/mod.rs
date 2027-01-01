//! Where the sites have what, and what their pages say.

pub mod bodies;
pub mod pages;

use serde_json::Value;

use crate::types::{RankingInput, SearchInput, Source};

/// A site no longer offered, told plainly where it is still asked for.
pub const ENDED: &str =
    "このサイトへの対応は終了しました。保存済みの情報と本文はそのまま読めます。";

/// The fields asked of Narou's API: every one the parser reads.
pub const NAROU_OF: &str = "t-n-u-w-s-bg-g-k-gf-gl-nt-e-ga-l-ti-i-ir-ibl-igl-izk-its-iti-gp-dp-wp-mp-qp-yp-f-imp-r-a-ah-sa-ka-nu-ua";

const NAROU_API: &str = "https://api.syosetu.com/novelapi/api/";
/// The R18 API: Nocturne, Moonlight and Midnight.
const NOCTURNE_API: &str = "https://api.syosetu.com/novel18api/api/";
/// The fields asked of the R18 API: the ones it has of [`NAROU_OF`], plus the site (`ng`).
pub const NOCTURNE_OF: &str = "t-n-w-s-ng-k-gf-gl-nt-e-ga-l-ti-i-ibl-igl-izk-its-iti-gp-dp-wp-mp-qp-yp-f-imp-r-a-ah-sa-ka-nu-ua";

const fn api_of(source: Source) -> &'static str {
    if source.r18() {
        NOCTURNE_API
    } else {
        NAROU_API
    }
}

const fn of_of(source: Source) -> &'static str {
    if source.r18() { NOCTURNE_OF } else { NAROU_OF }
}

/// Which R18 site a work stands on (`nocgenre`): Nocturne 1, Moonlight
/// 2 (for women) and 3 (BL) together as the one site it is, Midnight 4.
fn nocgenre_of(source: Source) -> Option<String> {
    match source {
        Source::Nocturne => Some("1".to_owned()),
        Source::Moonlight => Some("2-3".to_owned()),
        Source::Midnight => Some("4".to_owned()),
        _ => None,
    }
}
/// Works on one page of a list.
pub const PAGE: i32 = 20;
/// Narou's API starts no list past its 2000th work.
const NAROU_LAST_START: i32 = 2000;
/// Episodes on one page of Narou's table of contents.
const NAROU_PART: i32 = 100;

/// The part of a table of contents an episode is in; Kakuyomu gives all of it at once.
#[must_use]
pub const fn part_of(source: Source, episode: i32) -> i32 {
    match source {
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
            (episode + NAROU_PART - 1) / NAROU_PART
        }
        Source::Kakuyomu | Source::Hameln => 1, // Hameln: legacy only, never asked.
    }
}

fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(char::from(byte));
            }
            b' ' => out.push('+'),
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(char::from(HEX[usize::from(byte >> 4)]));
                out.push(char::from(HEX[usize::from(byte & 15)]));
            }
        }
    }
    out
}

fn address(base: &str, params: &[(&str, Option<String>)]) -> String {
    let query: Vec<String> = params
        .iter()
        .filter_map(|(name, value)| {
            let value = value.as_ref().filter(|value| !value.is_empty())?;
            Some(format!("{name}={}", encoded(value)))
        })
        .collect();
    format!("{base}?{}", query.join("&"))
}

fn on(yes: bool) -> Option<String> {
    yes.then(|| "1".to_owned())
}

fn narou_page(source: Source, page: i32) -> [(&'static str, Option<String>); 4] {
    [
        ("out", Some("json".to_owned())),
        ("of", Some(of_of(source).to_owned())),
        ("lim", Some(PAGE.to_string())),
        ("st", Some(((page - 1) * PAGE + 1).to_string())),
    ]
}

fn from_second(page: i32) -> Option<String> {
    (page > 1).then(|| page.to_string())
}

#[must_use]
pub fn work(source: Source, work_id: &str) -> String {
    match source {
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => address(
            api_of(source),
            &[
                ("ncode", Some(work_id.to_lowercase())),
                ("nocgenre", nocgenre_of(source)),
                ("out", Some("json".to_owned())),
                ("of", Some(of_of(source).to_owned())),
            ],
        ),
        Source::Kakuyomu => format!("https://kakuyomu.jp/works/{work_id}"),
        // Legacy only: a saved work is never asked for again.
        Source::Hameln => String::new(),
    }
}

/// Where a Syosetu work is read: the R18 sisters' pages are on the R18 host.
#[must_use]
pub const fn read_host(source: Source) -> &'static str {
    if source.r18() {
        "https://novel18.syosetu.com"
    } else {
        "https://ncode.syosetu.com"
    }
}

#[must_use]
pub fn syosetu_part(source: Source, work_id: &str, part: i32) -> String {
    let start = format!("{}/{}/", read_host(source), work_id.to_lowercase());
    if part <= 1 {
        start
    } else {
        format!("{start}?p={part}")
    }
}

#[must_use]
pub fn syosetu_episode(source: Source, work_id: &str, episode: i32, short: bool) -> String {
    let start = syosetu_part(source, work_id, 1);
    if short {
        start
    } else {
        format!("{start}{episode}/")
    }
}

#[must_use]
pub fn author(user_id: i64) -> String {
    address(
        NAROU_API,
        &[
            ("userid", Some(user_id.to_string())),
            ("out", Some("json".to_owned())),
            ("of", Some(NAROU_OF.to_owned())),
            ("lim", Some("500".to_owned())), // The most the API gives.
        ],
    )
}

/// Works by their N-codes at once (the API takes them hyphen-joined),
/// with every field a list shows.
#[must_use]
pub fn by_ncodes(codes: &[String]) -> String {
    address(
        NAROU_API,
        &[
            ("ncode", Some(codes.join("-"))),
            ("out", Some("json".to_owned())),
            ("of", Some(NAROU_OF.to_owned())),
            ("lim", Some("500".to_owned())),
        ],
    )
}

#[must_use]
pub fn search(query: &SearchInput, page: i32) -> String {
    let lower = |text: &Option<String>| text.as_ref().map(|text| text.to_lowercase());
    match query.source {
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
            let mut params = vec![
                ("word", query.word.clone()),
                ("notword", query.notword.clone()),
                ("title", on(query.title)),
                ("ex", on(query.ex)),
                ("keyword", on(query.keyword)),
                ("wname", on(query.wname)),
                // The R18 API has no genre; the site stands in its place.
                (
                    "genre",
                    (query.source == Source::Narou)
                        .then(|| query.genre_id.clone())
                        .flatten(),
                ),
                ("nocgenre", nocgenre_of(query.source)),
                ("type", query.kind.clone()),
                ("order", query.order.clone()),
                ("length", query.total_character_count_range.clone()),
            ];
            params.extend(narou_page(query.source, page));
            address(api_of(query.source), &params)
        }
        Source::Hameln => String::new(),
        Source::Kakuyomu => address(
            "https://kakuyomu.jp/search",
            &[
                ("q", query.word.clone()),
                // Kakuyomu takes several genres comma-separated; the form joins with "-".
                (
                    "genre_name",
                    lower(&query.genre_id).map(|genre| genre.replace('-', ",")),
                ),
                ("serial_status", query.serial_status.clone()),
                (
                    "total_character_count_range",
                    query.total_character_count_range.clone(),
                ),
                ("page", from_second(page)),
            ],
        ),
    }
}

#[must_use]
pub fn ranking(query: &RankingInput, page: i32) -> String {
    match query.source {
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
            let mut params = vec![("order", Some(query.path.clone()))];
            params.extend(narou_page(query.source, page));
            params.push(("type", query.only_ongoing.then(|| "r".to_owned())));
            params.push((
                "genre",
                (query.source == Source::Narou)
                    .then(|| query.genre_id.clone())
                    .flatten(),
            ));
            params.push(("nocgenre", nocgenre_of(query.source)));
            address(api_of(query.source), &params)
        }
        Source::Hameln => String::new(),
        Source::Kakuyomu => {
            let genre = query
                .genre_id
                .as_ref()
                .map_or_else(|| "all".to_owned(), |genre| genre.to_lowercase());
            address(
                &format!("https://kakuyomu.jp/rankings/{genre}/{}", query.path),
                &[
                    ("work_variation", Some("long".to_owned())),
                    ("page", from_second(page)),
                ],
            )
        }
    }
}

/// Whether a ranking of Narou's goes on after a page with so many works.
#[must_use]
pub const fn narou_goes_on(works: usize, page: i32) -> bool {
    works >= PAGE as usize && page * PAGE < NAROU_LAST_START
}

/// The works of a list, as the database takes them, and what else the site says of it.
#[derive(Debug, Default)]
pub struct Listed {
    pub novels: Vec<Value>,
    pub all_count: i32,
    pub has_more: bool,
}

fn listed(mut parsed: Value) -> Listed {
    let novels = match parsed.get_mut("novels").map(Value::take) {
        Some(Value::Array(novels)) => novels,
        _ => Vec::new(),
    };
    Listed {
        novels,
        all_count: parsed["allCount"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(0),
        has_more: parsed["hasNextPage"].as_bool().unwrap_or(false),
    }
}

/// # Errors
/// When the page is not what it was.
pub fn read_narou_list(source: Source, text: &str) -> Result<Listed, String> {
    pages::narou_parse_api_as(text, source.id()).map(listed)
}

/// # Errors
/// When the page is not what it was.
pub fn read_search(source: Source, _page: i32, text: &str) -> Result<Listed, String> {
    match source {
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
            read_narou_list(source, text)
        }
        Source::Kakuyomu => pages::kakuyomu_parse_search(text).map(listed),
        Source::Hameln => Err(ENDED.to_owned()),
    }
}

/// # Errors
/// When the page is not what it was.
pub fn read_ranking(query: &RankingInput, page: i32, text: &str) -> Result<Listed, String> {
    match query.source {
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
            read_narou_list(query.source, text).map(|mut found| {
                found.has_more = narou_goes_on(found.novels.len(), page);
                found
            })
        }
        Source::Hameln => Err(ENDED.to_owned()),
        Source::Kakuyomu => {
            pages::kakuyomu_parse_ranking(text)
                .map(listed)
                .map(|mut found| {
                    // Kakuyomu's rankings know no "still running".
                    found
                        .novels
                        .retain(|novel| !query.only_ongoing || novel["end"] == 1);
                    found
                })
        }
    }
}

/// The body of an episode's page: its text, and the title it has there.
#[must_use]
pub fn read_episode(source: Source, short: bool, html: &str) -> (String, Option<String>) {
    let (page, elements) = match source {
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
            let page = pages::narou_parse_episode(html, short);
            let body = page["bodyHtml"].as_str().unwrap_or_default();
            let elements = bodies::parse_narou_content(body);
            (page, elements)
        }
        // Legacy only: saved texts are read from the database, not asked for.
        Source::Hameln => (Value::Null, Vec::new()),
        Source::Kakuyomu => {
            let page = pages::kakuyomu_parse_episode(html);
            let body = page["bodyHtml"].as_str().unwrap_or_default();
            let elements = bodies::parse_kakuyomu_content(body);
            (page, elements)
        }
    };
    let title = page["title"].as_str().map(str::to_owned);
    (crate::content::to_hybrid(&elements), title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_site_is_asked_for_its_filters() {
        let narou = RankingInput {
            path: "dailypoint".to_owned(),
            only_ongoing: true,
            genre_id: Some("201".to_owned()),
            ..RankingInput::default()
        };
        let asked = ranking(&narou, 2);
        for part in ["order=dailypoint", "type=r", "genre=201", "st=21", "-k-"] {
            assert!(asked.contains(part), "{part} in {asked}");
        }
        let kakuyomu = RankingInput {
            source: Source::Kakuyomu,
            path: "weekly".to_owned(),
            genre_id: Some("LOVE_STORY".to_owned()),
            ..RankingInput::default()
        };
        assert_eq!(
            ranking(&kakuyomu, 1),
            "https://kakuyomu.jp/rankings/love_story/weekly?work_variation=long"
        );
        let words = SearchInput {
            word: Some("異世界 転生".to_owned()),
            ..SearchInput::default()
        };
        assert!(
            search(&words, 1).contains("word=%E7%95%B0%E4%B8%96%E7%95%8C+%E8%BB%A2%E7%94%9F&out")
        );
        let length = SearchInput {
            total_character_count_range: Some("50000-200000".to_owned()),
            ..SearchInput::default()
        };
        assert!(search(&length, 1).contains("length=50000-200000"));
        let genres = SearchInput {
            genre_id: Some("201-202".to_owned()),
            ..SearchInput::default()
        };
        assert!(search(&genres, 1).contains("genre=201-202"));
        let kakuyomu_genres = SearchInput {
            source: Source::Kakuyomu,
            genre_id: Some("FANTASY-ACTION".to_owned()),
            ..SearchInput::default()
        };
        assert!(search(&kakuyomu_genres, 1).contains("genre_name=fantasy%2Caction"));
        let kakuyomu_length = SearchInput {
            source: Source::Kakuyomu,
            total_character_count_range: Some("-10000".to_owned()),
            ..SearchInput::default()
        };
        assert!(search(&kakuyomu_length, 1).contains("total_character_count_range=-10000"));
        let nocturne = SearchInput {
            source: Source::Nocturne,
            word: Some("異世界".to_owned()),
            genre_id: Some("201".to_owned()),
            total_character_count_range: Some("50000-200000".to_owned()),
            ..SearchInput::default()
        };
        let asked = search(&nocturne, 1);
        assert!(
            asked.starts_with("https://api.syosetu.com/novel18api/api/?"),
            "{asked}"
        );
        for part in ["nocgenre=1", "length=50000-200000", "-ng-"] {
            assert!(asked.contains(part), "{part} in {asked}");
        }
        assert!(!asked.contains("genre=201"), "{asked}");
        let nocturne_ranking = RankingInput {
            source: Source::Nocturne,
            path: "weeklypoint".to_owned(),
            only_ongoing: true,
            ..RankingInput::default()
        };
        let asked = ranking(&nocturne_ranking, 1);
        assert!(asked.contains("novel18api"), "{asked}");
        assert!(asked.contains("order=weeklypoint"), "{asked}");
        assert!(asked.contains("nocgenre=1"), "{asked}");
        assert!(work(Source::Nocturne, "N1AB").contains("novel18api/api/?ncode=n1ab&nocgenre=1"));
        let listed = read_search(
            Source::Nocturne,
            1,
            r#"[{"allcount":1},{"title":"T","ncode":"N1AB","noveltype":1,"end":1,"general_all_no":3}]"#,
        )
        .unwrap();
        assert_eq!(listed.novels[0]["source"], "nocturne");
        assert_eq!(listed.novels[0]["workId"], "n1ab");
        // Moonlight is its two halves together; Midnight is 4 alone.
        let moonlight = SearchInput {
            source: Source::Moonlight,
            ..SearchInput::default()
        };
        assert!(search(&moonlight, 1).contains("nocgenre=2-3"));
        let midnight_ranking = RankingInput {
            source: Source::Midnight,
            path: "dailypoint".to_owned(),
            ..RankingInput::default()
        };
        let asked = ranking(&midnight_ranking, 1);
        assert!(asked.contains("novel18api"), "{asked}");
        assert!(asked.contains("nocgenre=4"), "{asked}");
        assert!(work(Source::Moonlight, "N1AB").contains("nocgenre=2-3"));
        assert!(work(Source::Midnight, "N1AB").contains("nocgenre=4"));
    }

    #[test]
    fn a_part_of_the_contents_is_a_hundred_episodes_of_narou() {
        assert_eq!(
            [1, 100, 101].map(|episode| part_of(Source::Narou, episode)),
            [1, 1, 2]
        );
        assert_eq!(part_of(Source::Kakuyomu, 500), 1);
        assert_eq!(
            syosetu_part(Source::Narou, "N1AB", 1),
            "https://ncode.syosetu.com/n1ab/"
        );
        assert_eq!(
            syosetu_part(Source::Narou, "n1ab", 3),
            "https://ncode.syosetu.com/n1ab/?p=3"
        );
        assert_eq!(
            syosetu_episode(Source::Narou, "n1ab", 7, true),
            "https://ncode.syosetu.com/n1ab/"
        );
        assert_eq!(part_of(Source::Nocturne, 101), 2);
        assert_eq!(part_of(Source::Moonlight, 101), 2);
        assert_eq!(part_of(Source::Midnight, 101), 2);
        assert_eq!(
            syosetu_episode(Source::Moonlight, "n1ab", 7, false),
            "https://novel18.syosetu.com/n1ab/7/"
        );
        assert_eq!(
            syosetu_episode(Source::Midnight, "n1ab", 7, false),
            "https://novel18.syosetu.com/n1ab/7/"
        );
        assert_eq!(
            syosetu_episode(Source::Nocturne, "n1ab", 7, false),
            "https://novel18.syosetu.com/n1ab/7/"
        );
        assert!(narou_goes_on(20, 99) && !narou_goes_on(20, 100) && !narou_goes_on(19, 1));
    }
}
