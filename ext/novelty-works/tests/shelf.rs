//! What is asked of the sites, and what is not asked twice.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use futures_util::future::{FutureExt, LocalBoxFuture, join};
use novelty_works::db::queries;
use novelty_works::shelf::{Key, OFFLINE, Outside, Shelf};
use novelty_works::types::{RankingInput, Source};

/// A part of the contents, as the site gives it: a hundred entries to a
/// part, and the work has a hundred and fifty of them.
fn toc(first: i32, last: i32) -> String {
    let mut page = String::new();
    for index in first..=last {
        let title = if index == 1 {
            "始まり".to_owned()
        } else {
            format!("第{index}話")
        };
        let _ = write!(
            page,
            r#"<div class="p-eplist__sublist"><a href="/n1/{index}/" class="p-eplist__subtitle">{title}</a><div class="p-eplist__update">2026/01/01 00:00</div></div>"#
        );
    }
    page
}

/// A site that notes what it is asked, and does what is put off when it is told to.
#[derive(Clone, Default)]
struct Site {
    asked: Rc<RefCell<Vec<String>>>,
    down: Rc<RefCell<bool>>,
    kind: Rc<RefCell<&'static str>>,
    page_two_asks: Rc<RefCell<i32>>,
    waits: Rc<RefCell<i32>>,
    later: Rc<RefCell<Vec<LocalBoxFuture<'static, ()>>>>,
}

impl Site {
    fn shelf(&self) -> Shelf {
        let (site, later, waits) = (self.clone(), Rc::clone(&self.later), Rc::clone(&self.waits));
        Shelf::new(Outside {
            fetch: Box::new(move |address| {
                site.asked.borrow_mut().push(address.clone());
                let down = *site.down.borrow();
                let kind = *site.kind.borrow();
                let page_two_asks = if address.contains("?p=2") {
                    let mut asks = site.page_two_asks.borrow_mut();
                    *asks += 1;
                    *asks
                } else {
                    0
                };
                async move {
                    tokio::task::yield_now().await; // As far away as anything here is.
                    if down || (kind.ends_with("50down") && address.contains("?p=51")) {
                        return Err("HTTP 503".to_owned());
                    }
                    Ok(answer(&address, kind, page_two_asks))
                }
                .boxed_local()
            }),
            wait: Box::new(move |_| {
                *waits.borrow_mut() += 1;
                async {}.boxed_local()
            }),
            later: Box::new(move |task| later.borrow_mut().push(task)),
        })
    }

    /// What was asked since the last time, by the ends of the addresses.
    fn asked(&self) -> Vec<String> {
        let all = std::mem::take(&mut *self.asked.borrow_mut());
        all.iter()
            .map(|address| {
                if address.contains("novelapi") {
                    return "list".to_owned();
                }
                if let Some(page) = address.split("?p=").nth(1) {
                    return format!("?p={page}");
                }
                let last = address
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or("");
                if last.starts_with('n') && last[1..].chars().all(|c| c.is_ascii_digit()) {
                    String::new()
                } else {
                    format!("{last}/")
                }
            })
            .collect()
    }

    async fn settle(&self) {
        let tasks = std::mem::take(&mut *self.later.borrow_mut());
        for task in tasks {
            task.await;
        }
    }
}

/// A contents address: the work's own, or one of its pages. An episode
/// address ends in its number instead.
fn is_toc(address: &str) -> bool {
    if address.contains("?p=") {
        return true;
    }
    let mut parts = address.trim_end_matches('/').rsplit('/');
    matches!(parts.next(), Some(last) if last.starts_with('n') && last[1..].chars().all(|c| c.is_ascii_digit()))
}

fn answer(address: &str, kind: &str, page_two_asks: i32) -> String {
    if address.contains("mypageblog/list") {
        let page = address
            .split("?p=")
            .nth(1)
            .and_then(|rest| rest.parse::<i32>().ok())
            .unwrap_or(1);
        let last = if kind == "blog51" { 51 } else { 50 };
        if page > last {
            return String::new();
        }
        return format!(
            r#"<div>2026年01月01日 <a href="https://mypage.syosetu.com/mypageblog/view/userid/1/blogkey/{page}/">題{page}</a></div>"#
        );
    }
    if address.contains("mypagefavnovel/list") {
        let page = address
            .split("?p=")
            .nth(1)
            .and_then(|rest| rest.parse::<i32>().ok())
            .unwrap_or(1);
        let last = if kind == "bookmarks51" { 51 } else { 50 };
        if page > last {
            return String::new();
        }
        return format!(
            r#"<a href="https://ncode.syosetu.com/n{}/">題{page}</a>"#,
            1000 + page
        );
    }
    if kind.starts_with("bookmarks") && address.contains("novelapi") && address.contains("ncode=") {
        // The works asked for by code, each as itself.
        let codes = address
            .split("ncode=")
            .nth(1)
            .and_then(|rest| rest.split('&').next())
            .unwrap_or_default();
        let mut out = format!(r#"[{{"allcount":{}}}"#, codes.split('-').count());
        for code in codes.split('-') {
            let _ = write!(
                out,
                r#",{{"ncode":"{}","title":"作","story":"あらすじ","general_all_no":1}}"#,
                code.to_uppercase()
            );
        }
        out.push(']');
        return out;
    }
    if address.contains("novelapi") {
        // The work asked for by code is itself; a ranking's first is n1.
        let code = address
            .split("ncode=")
            .nth(1)
            .and_then(|rest| rest.split('&').next())
            .filter(|code| !code.contains('-'))
            .map_or_else(|| "N1".to_owned(), str::to_uppercase);
        // No total told, for the works whose end must be found by asking.
        if kind == "stale-total" {
            return format!(
                r#"[{{"allcount":1}},{{"ncode":"{code}","title":"作","story":"あらすじ","general_all_no":100,"novelupdated_at":"2026-01-01 00:00:00"}}]"#
            );
        }
        if !kind.is_empty() && kind != "normal" {
            return format!(
                r#"[{{"allcount":1}},{{"ncode":"{code}","title":"作","story":"あらすじ","novel_type":1,"novelupdated_at":"2026-01-01 00:00:00"}}]"#
            );
        }
        return format!(
            r#"[{{"allcount":1}},{{"ncode":"{code}","title":"作","story":"あらすじ","general_all_no":150,"novelupdated_at":"2026-01-01 00:00:00"}}]"#
        );
    }
    let page = address
        .split("?p=")
        .nth(1)
        .and_then(|rest| rest.parse::<i32>().ok())
        .unwrap_or(1);
    if kind == "stale-total" && (page >= 3 || (page == 2 && page_two_asks <= 1)) {
        return String::new();
    }
    match (kind, page) {
        // An empty page with episodes after it; fifty episodes and no
        // total told, where the next page brings nothing.
        ("empty-middle", 3) => return toc(101, 150),
        ("short", 1) => return toc(1, 50),
        ("empty-middle", 2 | 4..) | ("short", 2..) => return String::new(),
        // A serial whose contents list nothing at all.
        ("empty", _) if is_toc(address) => {
            return String::new();
        }
        _ => {}
    }
    if address.contains("?p=2") {
        return toc(101, 150);
    }
    if is_toc(address) {
        return toc(1, 100);
    }
    r#"<div class="p-novel__text"><p>本文<ruby>漢字<rt>かんじ</rt></ruby></p></div>"#.to_owned()
}

fn work() -> Key {
    (Source::Narou, "n1".to_owned())
}

// One test: the database is the process's.
#[tokio::test]
async fn a_work_is_asked_for_once_and_kept() {
    novelty_works::db::open_in_memory().await.unwrap();
    let site = Site::default();
    let shelf = site.shelf();
    let key = work();
    let ranking = RankingInput {
        path: "dailypoint".to_owned(),
        ..RankingInput::default()
    };

    // A work seen in a list is known before its page is asked for, and is not in the database.
    let listed = shelf.ranking(&ranking, 1).await.unwrap();
    assert_eq!(listed.novels[0].work_id, "n1");
    assert!(!listed.has_more);
    shelf.ranking(&ranking, 1).await.unwrap();
    assert_eq!(site.asked(), ["list"]);
    let seen = shelf.work(&key).await.unwrap();
    assert_eq!(
        seen.novel.as_ref().unwrap().story.as_deref(),
        Some("あらすじ")
    );
    assert!(seen.episodes.is_empty() && !seen.in_library);

    shelf.refresh(&key).await.unwrap();
    assert_eq!(site.asked(), ["list", ""]);
    let started = shelf.work(&key).await.unwrap();
    assert_eq!((started.episodes[0].index, started.missing), (1, Some(101)));

    // Looked ahead, an episode is at hand and not saved; read, it is saved without being asked for.
    shelf.ahead(&key, 1).await;
    assert_eq!(site.asked(), ["1/"]);
    assert!(shelf.ready(&key, 1).is_some() && shelf.ready(&key, 2).is_none());
    assert!(shelf.saved(false).await.unwrap().is_empty());
    let text = shelf.text(&key, 1, false).await.unwrap();
    assert!(text.spoken().contains("本文漢字（かんじ）"));
    site.settle().await;
    assert_eq!(site.asked(), Vec::<String>::new());
    assert_eq!(shelf.saved(false).await.unwrap()[0].success_count, 1);
    assert!(shelf.work(&key).await.unwrap().episodes[0].is_downloaded);
    let written = queries::novel("narou", "n1").await.unwrap();
    assert!(written.contains(r#""isDownloaded":true"#)); // Not in memory alone.

    // Two that are past the saved contents ask for the next part once between them.
    let _ = join(shelf.text(&key, 101, false), shelf.text(&key, 102, false)).await;
    let mut asked = site.asked();
    asked.sort();
    assert_eq!(asked, ["101/", "102/", "?p=2"]);
    site.settle().await;

    // Another shelf has nothing at hand: what was read is in the database, and nothing else is.
    let site = Site::default();
    let shelf = site.shelf();
    assert!(shelf.text(&key, 101, true).await.is_ok());
    assert_eq!(shelf.text(&key, 7, true).await.unwrap_err(), OFFLINE);
    assert_eq!(site.asked(), Vec::<String>::new());

    // What failed is asked for again, and a save says that it failed.
    *site.down.borrow_mut() = true;
    assert!(
        shelf
            .text(&key, 8, false)
            .await
            .unwrap_err()
            .contains("HTTP 503")
    );
    assert!(!shelf.save(&key, 8).await.unwrap());
    *site.down.borrow_mut() = false;
    site.asked();
    assert!(shelf.save(&key, 8).await.unwrap());
    assert!(site.asked().contains(&"8/".to_owned()));

    // The library and the history.
    shelf.add(&key).await.unwrap();
    shelf.read(&key, 8).await.unwrap();
    let now = shelf.work(&key).await.unwrap();
    assert!(now.in_library && now.last_read_episode == Some(8));
    assert_eq!(shelf.library().await.unwrap()[0].last_episode_id, Some(8));
    shelf.forget(&key, 8).await.unwrap();
    assert!(shelf.ready(&key, 8).is_none());
    assert_eq!(shelf.text(&key, 8, true).await.unwrap_err(), OFFLINE);

    // Every episode of a work, until it is stopped after its third.
    let told = RefCell::new(Vec::new());
    let stop_at_three = || {
        let saving = shelf.saving();
        told.borrow_mut().push(saving.first().map(|it| it.current));
        if saving.iter().any(|it| it.current == 3) {
            shelf.stop_saving(&key);
        }
    };
    assert!(!shelf.save_all(&key, stop_at_three).await.unwrap());
    // Told at the start, told again once the work itself has been asked
    // for and its total stands confirmed, then as each episode is saved.
    assert_eq!(
        *told.borrow(),
        [Some(0), Some(0), Some(1), Some(2), Some(3), None]
    );
    assert!(shelf.saving().is_empty());

    // One that fails stays, with why, until it is tried again. The work
    // was refreshed just now, so saving every episode does not ask for
    // it again; with the site down, what already stands saved is kept
    // and the rest are counted as failures, not a quiet success.
    *site.down.borrow_mut() = true;
    site.asked();
    assert!(shelf.save_all(&key, || ()).await.unwrap());
    let asked = site.asked();
    assert!(
        !asked.iter().any(|end| end == "list" || end.is_empty()),
        "asked again for the work itself: {asked:?}"
    );
    let error = shelf.saving()[0].error.clone().unwrap();
    assert!(error.contains("話を保存できませんでした"), "{error}");
    *site.down.borrow_mut() = false;

    unknown_totals(&site, &shelf).await;
    settling_unread(&site, &shelf).await;
}

/// Saving every episode when no total was told: the end is shown by
/// the next page bringing nothing, never taken from a short page.
async fn unknown_totals(site: &Site, shelf: &Shelf) {
    // No total told and an empty page with episodes after it: not the
    // end, and not saved short and called done.
    *site.kind.borrow_mut() = "empty-middle";
    let key = (Source::Narou, "n2".to_owned());
    shelf.refresh(&key).await.unwrap();
    let failed = shelf.save_all(&key, || ()).await.unwrap_err();
    assert!(failed.contains("100話取得・完了未確認"), "{failed}");

    // No total told and fifty episodes: the next page bringing nothing
    // (twice) is the end, and all fifty are saved.
    *site.kind.borrow_mut() = "short";
    let key = (Source::Narou, "n3".to_owned());
    shelf.refresh(&key).await.unwrap();
    assert!(shelf.save_all(&key, || ()).await.unwrap());
    assert!(shelf.saving().iter().all(|it| it.work_id != "n3"));
    assert!(shelf.text(&key, 50, true).await.is_ok());

    // A serial whose contents list nothing is not a first episode
    // saved in their place.
    *site.kind.borrow_mut() = "empty";
    let key = (Source::Narou, "n4".to_owned());
    shelf.refresh(&key).await.unwrap();
    let failed = shelf.save_all(&key, || ()).await.unwrap_err();
    assert!(failed.contains("0話取得・完了未確認"), "{failed}");

    // A told total of a hundred, a first page that fills it, and a
    // second page that comes back empty once before bringing the rest:
    // one empty answer is not the end, and all hundred and fifty save.
    *site.kind.borrow_mut() = "stale-total";
    *site.page_two_asks.borrow_mut() = 0;
    let key = (Source::Narou, "n5".to_owned());
    shelf.refresh(&key).await.unwrap();
    assert!(shelf.save_all(&key, || ()).await.unwrap());
    assert!(shelf.text(&key, 150, true).await.is_ok());
}

#[tokio::test]
async fn author_blog_tells_part_shown_only_past_the_cap() {
    // Exactly fifty pages: the fifty-first brings nothing, so all
    // of it is shown and it is not told as only part.
    let site = Site::default();
    *site.kind.borrow_mut() = "blog50";
    let list = site.shelf().author_blog(1).await.unwrap();
    assert_eq!(list.entries.len(), 50);
    assert!(!list.truncated && !list.more_unchecked);
    assert_eq!(*site.waits.borrow(), 50);

    // Fifty-one pages: the fifty-first is asked only to tell that
    // there is more, and its entries are not shown past the cap.
    let site = Site::default();
    *site.kind.borrow_mut() = "blog51";
    let list = site.shelf().author_blog(1).await.unwrap();
    assert_eq!(list.entries.len(), 50);
    assert!(list.truncated);
    assert!(!list.more_unchecked);
    assert_eq!(*site.waits.borrow(), 50);

    // Exactly fifty pages and the fifty-first cannot be asked:
    // whether there is more is not known, which is not told as
    // more standing there, and the fifty pages are kept.
    let site = Site::default();
    *site.kind.borrow_mut() = "blog50down";
    let list = site.shelf().author_blog(1).await.unwrap();
    assert_eq!(list.entries.len(), 50);
    assert!(!list.truncated);
    assert!(list.more_unchecked);
}

#[tokio::test]
async fn author_bookmarks_tells_part_shown_only_past_the_cap() {
    // Exactly fifty pages: the fifty-first brings nothing.
    let site = Site::default();
    *site.kind.borrow_mut() = "bookmarks50";
    let list = site.shelf().author_bookmarks(1).await.unwrap();
    assert_eq!(list.novels.len(), 50);
    assert!(!list.truncated && !list.more_unchecked);

    // Fifty-one pages: more stands past the cap.
    let site = Site::default();
    *site.kind.borrow_mut() = "bookmarks51";
    let list = site.shelf().author_bookmarks(1).await.unwrap();
    assert_eq!(list.novels.len(), 50);
    assert!(list.truncated && !list.more_unchecked);

    // The fifty-first cannot be asked: not known, not more.
    let site = Site::default();
    *site.kind.borrow_mut() = "bookmarks50down";
    let list = site.shelf().author_bookmarks(1).await.unwrap();
    assert_eq!(list.novels.len(), 50);
    assert!(!list.truncated && list.more_unchecked);
}

/// A work read partway with only the first part of its contents at
/// hand has no unread count that can be told; settling asks for the
/// whole of the contents, and then it stands. What the site would not
/// give stays not known, and can be asked for again.
async fn settling_unread(site: &Site, shelf: &Shelf) {
    *site.kind.borrow_mut() = "normal";
    let key = (Source::Narou, "n6".to_owned());
    shelf.refresh(&key).await.unwrap();
    shelf.add(&key).await.unwrap();
    shelf.read(&key, 2).await.unwrap();
    // A hundred and fifty episodes, the first hundred at hand, read
    // to the second: not known, in the library and the history alike.
    let listed = shelf.library().await.unwrap();
    let work = listed.iter().find(|it| it.work_id == "n6").unwrap();
    assert_eq!(work.unread_count, None);
    site.asked();
    shelf.settle_unread(&key).await.unwrap();
    // The work itself, then the part of the contents not yet had.
    assert_eq!(site.asked(), ["list", "", "?p=2"]);
    let listed = shelf.library().await.unwrap();
    let work = listed.iter().find(|it| it.work_id == "n6").unwrap();
    assert_eq!(work.unread_count, Some(148));
    let history = shelf.history().await.unwrap();
    let work = history.iter().find(|it| it.work_id == "n6").unwrap();
    assert_eq!(work.unread_count, Some(148));
    // Settled, it is not asked for again.
    shelf.settle_unread(&key).await.unwrap();
    assert_eq!(site.asked(), Vec::<String>::new());

    // With the site down the count stays not known; asked again when
    // it answers, it stands.
    let key = (Source::Narou, "n7".to_owned());
    shelf.refresh(&key).await.unwrap();
    shelf.add(&key).await.unwrap();
    shelf.read(&key, 2).await.unwrap();
    *site.down.borrow_mut() = true;
    assert!(shelf.settle_unread(&key).await.is_err());
    let listed = shelf.library().await.unwrap();
    let work = listed.iter().find(|it| it.work_id == "n7").unwrap();
    assert_eq!(work.unread_count, None);
    *site.down.borrow_mut() = false;
    shelf.settle_unread(&key).await.unwrap();
    let listed = shelf.library().await.unwrap();
    let work = listed.iter().find(|it| it.work_id == "n7").unwrap();
    assert_eq!(work.unread_count, Some(148));
}
