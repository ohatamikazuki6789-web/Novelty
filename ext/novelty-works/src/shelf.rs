//! The works at hand: from memory, else from the database, else from the site.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::content::{Element, char_count, from_hybrid};
use crate::db::{enter, queries};
use futures_util::future::{FutureExt, LocalBoxFuture, Shared, join};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::recent::Recent;
use crate::sites::{self, part_of};
use crate::types::{
    EpisodeMeta, Listed, Novel, RankingInput, SavedWork, Saving, SearchInput, Source, Work,
};

pub const OFFLINE: &str = "オフライン";
pub const NOT_FOUND: &str = "作品が見つかりませんでした";

/// A work by its site and its id there.
pub type Key = (Source, String);
type Loading<T> = Shared<LocalBoxFuture<'static, Result<T, String>>>;
type Texts = Recent<(Key, i32), Loading<Rc<Text>>>;

/// What the shelf needs of the app around it.
pub struct Outside {
    /// The text at an address.
    pub fetch: Box<dyn Fn(String) -> LocalBoxFuture<'static, Result<String, String>>>,
    /// Goes on with something nobody waits for.
    pub later: Box<dyn Fn(LocalBoxFuture<'static, ()>)>,
}

/// The text of an episode.
#[derive(Debug, Default)]
pub struct Text {
    pub hybrid: String,
    /// The site did not answer, and this is what was saved before.
    pub outdated: bool,
    revised: Option<String>,
    /// When this text was had from the site, in milliseconds: a saved text
    /// whose site tells no revision is asked for again once it is old.
    fetched_at: Option<i64>,
    title: Option<String>,
    url: Option<String>,
    saved: Cell<bool>,
}

impl Text {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hybrid.is_empty() || self.hybrid == "[]" || self.hybrid == EMPTY
    }

    /// How many characters the body has, ruby readings aside.
    #[must_use]
    pub fn char_count(&self) -> usize {
        char_count(&self.hybrid)
    }

    /// As it is read out: ruby after its base, as in 漢字（かんじ）.
    #[must_use]
    pub fn spoken(&self) -> String {
        let elements = from_hybrid(&self.hybrid).unwrap_or_default();
        elements
            .into_iter()
            .map(|element| match element {
                Element::Text(text) | Element::Kenten { base: text, .. } => text,
                Element::Ruby { base, ruby } if ruby.is_empty() => base,
                Element::Ruby { base, ruby } => format!("{base}（{ruby}）"),
                Element::NewLine => "\n".to_owned(),
            })
            .collect()
    }
}

const EMPTY: &str = r#"{"txt":"","rb":[]}"#;

/// A handle: clones are the same shelf.
#[derive(Clone)]
pub struct Shelf(Rc<Inner>);

struct Inner {
    outside: Outside,
    works: RefCell<Recent<Key, Rc<Work>>>,
    /// As the sites gave them, for those the database may not have yet.
    listed: RefCell<Recent<Key, Rc<Value>>>,
    /// Those the database is known to have.
    stored: RefCell<HashSet<Key>>,
    texts: RefCell<Texts>,
    rankings: RefCell<Recent<(RankingInput, i32), Rc<Listed>>>,
    /// Parts of tables of contents on their way: neighbors ask for the same one.
    parts: RefCell<HashMap<(Key, i32), Loading<usize>>>,
    /// Parts of tables of contents already had this run, whole: a part whose
    /// entries are only some of a page is asked for again, one had whole is not.
    parts_had: RefCell<HashSet<(Key, i32)>>,
    /// Works whose episodes are being saved, or were not all, each with the number of its run.
    saving: RefCell<Vec<(u32, Saving)>>,
    /// Counts what was written, to tell a read that something changed in the meantime.
    writes: Cell<u32>,
    /// Which database is open: work begun before a restore must not write into it.
    epoch: Cell<u32>,
    /// Hameln pages the in-app web view fetched once the user had passed
    /// the site's access check there, by address, with when each was had.
    /// The check's cookie never leaves the web view (it is `HttpOnly` and
    /// no API gives it out, and the native fetch keeps another store),
    /// so the page itself is brought over and kept in memory a while.
    hameln_pages: RefCell<HashMap<String, (i64, String)>>,
}

/// How long a page brought over from the web view stands in for asking
/// the site: about as long as the access check itself is remembered.
const HAMELN_PAGE_MS: i64 = 30 * 60 * 1000;

fn hameln_address(address: &str) -> bool {
    address.starts_with("https://syosetu.org/") || address.starts_with("https://h.syosetu.org/")
}

fn access_check_page(html: &str) -> bool {
    html.contains("Just a moment")
        || html.contains("cf-chl")
        || html.contains("challenge-platform")
        || html.contains("Attention Required")
}

fn parsed<T: DeserializeOwned>(json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

fn unread(what: &str, e: &str) -> String {
    format!("読み込めませんでした: {what}: {e}")
}

fn is_short(work: &Work) -> Option<bool> {
    work.novel.as_ref().map(|novel| novel.novel_type == Some(2))
}

fn meta_of(work: &Work, episode: i32) -> Option<&EpisodeMeta> {
    work.episodes.iter().find(|meta| meta.index == episode)
}

/// The episode numbers the contents actually have, in order, each once:
/// numbering may skip, and the skipped numbers are not episodes.
fn episode_indexes(episodes: &[EpisodeMeta]) -> Vec<i32> {
    let mut indexes: Vec<i32> = episodes.iter().map(|meta| meta.index).collect();
    indexes.sort_unstable();
    indexes.dedup();
    indexes
}

/// How many parts a work's contents stand in, by how many episodes it has:
/// a Syosetu part is a hundred entries, however they are numbered, and the
/// other sites give the whole of it at once.
fn parts_of(source: Source, total: i32) -> i32 {
    match source {
        Source::Narou | Source::Nocturne => (total.max(1) + 99) / 100,
        Source::Kakuyomu | Source::Hameln => 1,
    }
}

/// The first part of the contents not yet had whole. A part is had whole when
/// it was asked for this run, or when a hundred of its entries stand saved:
/// some of a page saved is not the page, for the work may have grown into it.
/// None when every part is had, or as many entries stand as the work has.
fn next_part(
    source: Source,
    episodes: &[EpisodeMeta],
    had: &HashSet<i32>,
    total: i32,
) -> Option<i32> {
    if total > 0 && episodes.len() >= usize::try_from(total).unwrap_or(usize::MAX) {
        return None;
    }
    (1..=parts_of(source, total)).find(|part| {
        !had.contains(part)
            && episodes
                .iter()
                .filter(|meta| part_of(source, meta.index) == *part)
                .count()
                < 100
    })
}

/// A saved text with no revision mark from its site is asked for again
/// online once it is this old, so a revision there is not missed for good.
const RECHECK_AFTER_MS: i64 = 24 * 60 * 60 * 1000;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Whether a text is the one the contents now tell of.
fn is_current(meta: &EpisodeMeta, text: &Text) -> bool {
    meta.revised.as_ref().map_or_else(
        // No mark to compare: fresh enough, or just had, stands.
        || {
            text.fetched_at
                .is_some_and(|at| now_ms().saturating_sub(at) < RECHECK_AFTER_MS)
        },
        |revised| text.revised.as_ref() == Some(revised),
    )
}

impl Shelf {
    #[must_use]
    pub fn new(outside: Outside) -> Self {
        Self(Rc::new(Inner {
            outside,
            works: RefCell::new(Recent::new(32)),
            listed: RefCell::new(Recent::new(400)),
            stored: RefCell::default(),
            texts: RefCell::new(Recent::new(64)),
            rankings: RefCell::new(Recent::new(100)),
            parts: RefCell::default(),
            parts_had: RefCell::default(),
            saving: RefCell::default(),
            writes: Cell::new(0),
            epoch: Cell::new(0),
            hameln_pages: RefCell::default(),
        }))
    }

    /// A Hameln page the web view fetched after the access check there.
    /// Only that site's addresses, and not the check page itself.
    /// # Errors
    /// When the address is not Hameln's, or the page is the check page.
    pub fn take_hameln_page(&self, address: String, html: String) -> Result<(), String> {
        if !hameln_address(&address) {
            return Err("ハーメルンのページではありません".to_owned());
        }
        if html.len() > 2 * 1024 * 1024 || access_check_page(&html) {
            return Err("アクセス確認のページのままです".to_owned());
        }
        let mut pages = self.0.hameln_pages.borrow_mut();
        pages.retain(|_, (at, _)| now_ms().saturating_sub(*at) < HAMELN_PAGE_MS);
        pages.insert(address, (now_ms(), html));
        Ok(())
    }

    async fn fetch(&self, address: String) -> Result<String, String> {
        if hameln_address(&address) {
            let pages = self.0.hameln_pages.borrow();
            if let Some((at, html)) = pages.get(&address)
                && now_ms().saturating_sub(*at) < HAMELN_PAGE_MS
            {
                return Ok(html.clone());
            }
        }
        let text = (self.0.outside.fetch)(address.clone())
            .await
            .map_err(|e| unread("通信", &e))?;
        // Nocturne's age check answers instead of the page when it is not passed:
        // say so, rather than read it as a work with no episodes.
        if hameln_address(&address) && access_check_page(&text) {
            return Err(unread(
                "アクセス確認",
                "Cloudflareのアクセス確認に止められました",
            ));
        }
        if address.starts_with("https://novel18.syosetu.com/")
            && text.contains("ageauth")
            && !text.contains("p-novel__text")
            && !text.contains("p-eplist__sublist")
        {
            return Err(unread("年齢確認", "ノクターンの年齢確認を通れませんでした"));
        }
        Ok(text)
    }

    fn changed(&self, key: &Key) {
        self.0.writes.set(self.0.writes.get().wrapping_add(1));
        self.0.works.borrow_mut().forget(|other| other == key);
    }

    /// What was written of a work is changed in the one at hand: a long one is slow to read again.
    fn note(&self, key: &Key, change: impl FnOnce(&mut Work)) {
        let at_hand = self.0.works.borrow_mut().get(key);
        self.changed(key);
        if let Some(mut work) = at_hand {
            change(Rc::make_mut(&mut work));
            self.0.works.borrow_mut().put(key.clone(), work);
        }
    }

    fn epoch(&self) -> u32 {
        self.0.epoch.get()
    }

    fn same_epoch(&self, epoch: u32) -> bool {
        self.epoch() == epoch
    }

    /// Another database is open: nothing at hand is of it, and nothing begun
    /// before it may write into it.
    pub fn clear(&self) {
        self.quiesce();
    }

    /// Stops what is being saved and forgets all at hand, before the database
    /// under it is swapped: a save still on its way finds its epoch gone and
    /// writes nothing into the restored database.
    pub fn quiesce(&self) {
        self.0.epoch.set(self.0.epoch.get().wrapping_add(1));
        self.0.writes.set(self.0.writes.get().wrapping_add(1));
        self.0.saving.borrow_mut().clear();
        self.0.parts.borrow_mut().clear();
        self.0.parts_had.borrow_mut().clear();
        self.0.works.borrow_mut().forget(|_| true);
        self.0.listed.borrow_mut().forget(|_| true);
        self.0.rankings.borrow_mut().forget(|_| true);
        self.0.stored.borrow_mut().clear();
        self.0.texts.borrow_mut().forget(|_| true);
    }

    fn remember(&self, novels: Vec<Value>) -> Vec<Novel> {
        novels
            .into_iter()
            .filter_map(|raw| {
                let novel: Novel = serde_json::from_value(raw.clone()).ok()?;
                let key = (novel.source, novel.work_id.clone());
                self.0.listed.borrow_mut().put(key, Rc::new(raw));
                Some(novel)
            })
            .collect()
    }

    // ------------------------------------------------------------------ works

    /// What is known of a work. One that was only seen in a list has no episodes yet.
    ///
    /// # Errors
    /// When the database cannot be read.
    pub async fn work(&self, key: &Key) -> Result<Rc<Work>, String> {
        let at_hand = self.0.works.borrow_mut().get(key);
        if let Some(work) = at_hand {
            return Ok(work);
        }
        let writes = self.0.writes.get();
        let mut work: Work = parsed(&queries::novel(key.0.id(), &key.1).await?)?;
        (work.source, work.work_id) = key.clone();
        if work.novel.is_none() {
            let listed = self.0.listed.borrow_mut().get(key);
            work.novel = listed.and_then(|raw| serde_json::from_value((*raw).clone()).ok());
        } else {
            self.0.stored.borrow_mut().insert(key.clone());
        }
        // What is missing is entries, not numbers: a gap in the numbering is
        // the site's, and the contents are whole once as many stand as the
        // work has. The number told is where the next entry stands.
        let all = work.novel.as_ref().and_then(|novel| novel.general_all_no);
        let known = i32::try_from(work.episodes.len()).unwrap_or(i32::MAX);
        work.missing = (is_short(&work) == Some(false) && all.is_some_and(|all| known < all))
            .then_some(known + 1);
        let work = Rc::new(work);
        if self.0.writes.get() == writes {
            self.0.works.borrow_mut().put(key.clone(), Rc::clone(&work));
        }
        Ok(work)
    }

    /// Puts a work that was only seen in a list into the database.
    async fn settle(&self, key: &Key) -> Result<(), String> {
        self.work(key).await?;
        if self.0.stored.borrow().contains(key) {
            return Ok(());
        }
        let listed = self.0.listed.borrow_mut().get(key);
        if let Some(raw) = listed {
            queries::upsert_novel(&raw.to_string()).await?;
            self.0.stored.borrow_mut().insert(key.clone());
            self.changed(key);
        }
        Ok(())
    }

    async fn syosetu_part(&self, key: &Key, part: i32, short: bool) -> Result<Vec<Value>, String> {
        let address = sites::syosetu_part(key.0, &key.1, part);
        if short {
            return Ok(vec![serde_json::json!({ "index": 1, "url": address })]);
        }
        let html = self.fetch(address).await?;
        Ok(
            match crate::sites::pages::narou_parse_episodes_on(&html, sites::read_host(key.0)) {
                Value::Array(episodes) => episodes,
                _ => Vec::new(),
            },
        )
    }

    /// A Hameln page and the host it stood on, the R-18 host when the main
    /// one does not have the work.
    async fn hameln_page(
        &self,
        path: &str,
        marker: &str,
    ) -> Result<(String, &'static str), String> {
        let main = self.fetch(format!("https://syosetu.org{path}")).await;
        match main {
            Ok(html) if html.contains(marker) => Ok((html, "https://syosetu.org")),
            Ok(_) | Err(_) => self
                .fetch(format!("https://h.syosetu.org{path}"))
                .await
                .map(|html| (html, "https://h.syosetu.org")),
        }
    }

    /// The contents of a Hameln work. Not having them is an error, never a
    /// short work of one episode: what is already known stands.
    async fn hameln_contents(&self, key: &Key) -> Result<Vec<Value>, String> {
        let (html, _) = self
            .hameln_page(&format!("/novel/{}/", key.1), "honbun")
            .await?;
        let episodes = match crate::sites::pages::hameln_parse_toc(&html, &key.1) {
            Value::Array(episodes) => episodes,
            _ => Vec::new(),
        };
        if episodes.is_empty() {
            return Err(unread("目次", "目次を読み込めませんでした"));
        }
        Ok(episodes)
    }

    async fn kakuyomu_contents(&self, key: &Key, page: &str) -> Result<Vec<Value>, String> {
        let first = crate::sites::pages::kakuyomu_parse_first_episode(page, &key.1)
            .map_err(|e| unread("目次", &e))?;
        let address = sites::work(key.0, &key.1);
        let html = self
            .fetch(format!("{address}/episodes/{first}/episode_sidebar"))
            .await?;
        Ok(match crate::sites::pages::kakuyomu_parse_toc(&html) {
            Value::Array(episodes) => episodes,
            _ => Vec::new(),
        })
    }

    async fn write_contents(
        &self,
        key: &Key,
        episodes: Vec<Value>,
        epoch: u32,
    ) -> Result<(), String> {
        let place = enter().await;
        if !self.same_epoch(epoch) || !place.current() {
            return Ok(());
        }
        if !episodes.is_empty() {
            let json = Value::Array(episodes).to_string();
            queries::set_toc(key.0.id(), &key.1, &json).await?;
        }
        self.changed(key);
        Ok(())
    }

    /// Asks the site for a work and the start of its contents, both at once where it can.
    ///
    /// # Errors
    /// When the site does not answer. A work it no longer has is marked so.
    pub async fn refresh(&self, key: &Key) -> Result<(), String> {
        let epoch = self.epoch();
        let (info, contents) = match key.0 {
            Source::Narou | Source::Nocturne => {
                let short = self.work(key).await.ok().and_then(|work| is_short(&work));
                let info = async {
                    let text = self.fetch(sites::work(key.0, &key.1)).await?;
                    let found =
                        sites::read_narou_list(key.0, &text).map_err(|e| unread("作品", &e))?;
                    found
                        .novels
                        .into_iter()
                        .next()
                        .ok_or_else(|| NOT_FOUND.to_owned())
                };
                if let Some(short) = short {
                    join(info, self.syosetu_part(key, 1, short)).await
                } else {
                    let info = info.await;
                    let short = info.as_ref().is_ok_and(|novel| novel["novelType"] == 2);
                    let contents = self.syosetu_part(key, 1, short).await;
                    (info, contents)
                }
            }
            Source::Kakuyomu => {
                let page = self.fetch(sites::work(key.0, &key.1)).await?;
                let info = crate::sites::pages::kakuyomu_parse_work(&page, &key.1)
                    .map_err(|e| unread("作品", &e));
                (info, self.kakuyomu_contents(key, &page).await)
            }
            Source::Hameln => {
                let (detail, host) = self
                    .hameln_page(&format!("/?mode=ss_detail&nid={}", key.1), "タイトル")
                    .await?;
                // The contents failing is the refresh failing: a work whose
                // contents were not had is not registered as short or whole.
                let (contents_page, contents_host) = self
                    .hameln_page(&format!("/novel/{}/", key.1), "honbun")
                    .await?;
                let host = if contents_host == "https://h.syosetu.org" {
                    contents_host
                } else {
                    host
                };
                let mut info =
                    crate::sites::pages::hameln_parse_work(&detail, &contents_page, &key.1)
                        .map_err(|e| unread("作品", &e));
                if let Ok(novel) = &mut info {
                    // Where the work actually stands, for sharing it as it is.
                    novel["siteUrl"] = Value::String(format!("{host}/novel/{}/", key.1));
                }
                let contents = match crate::sites::pages::hameln_parse_toc(&contents_page, &key.1) {
                    Value::Array(episodes) if !episodes.is_empty() => Ok(episodes),
                    _ => Err(unread("目次", "目次を読み込めませんでした")),
                };
                (info, contents)
            }
        };
        match info {
            Err(e) if e == NOT_FOUND => {
                let place = enter().await;
                if !self.same_epoch(epoch) || !place.current() {
                    return Ok(());
                }
                queries::mark_private(key.0.id(), &key.1).await?;
                self.changed(key);
                Ok(())
            }
            Err(e) => Err(e),
            Ok(novel) => {
                // Contents not had: nothing is written over what is known.
                let contents = contents?;
                let place = enter().await;
                if !self.same_epoch(epoch) || !place.current() {
                    return Ok(());
                }
                queries::upsert_novel(&novel.to_string()).await?;
                self.0.parts_had.borrow_mut().insert((key.clone(), 1));
                self.remember(vec![novel]);
                self.changed(key);
                self.write_contents(key, contents, epoch).await
            }
        }
    }

    /// The part of the contents an episode is in, asked for once however many wait for it.
    /// How many entries the part brought: a full part of a hundred may not
    /// be the last, and only asking the next one tells.
    async fn part(&self, key: &Key, part: i32) -> Result<usize, String> {
        let id = (key.clone(), part);
        let coming = self.0.parts.borrow().get(&id).cloned();
        let coming = coming.unwrap_or_else(|| {
            let (this, key) = (self.clone(), key.clone());
            let epoch = self.epoch();
            let asked = async move {
                let short = this.work(&key).await.ok().and_then(|work| is_short(&work));
                let found = match key.0 {
                    Source::Narou | Source::Nocturne => {
                        this.syosetu_part(&key, part, short == Some(true)).await?
                    }
                    Source::Kakuyomu => {
                        let page = this.fetch(sites::work(key.0, &key.1)).await?;
                        this.kakuyomu_contents(&key, &page).await?
                    }
                    Source::Hameln => this.hameln_contents(&key).await?,
                };
                let brought = found.len();
                this.write_contents(&key, found, epoch).await?;
                Ok(brought)
            };
            let asked = asked.boxed_local().shared();
            self.0.parts.borrow_mut().insert(id.clone(), asked.clone());
            asked
        });
        let result = coming.await;
        self.0.parts.borrow_mut().remove(&id);
        if result.is_ok() {
            self.0.parts_had.borrow_mut().insert(id);
        }
        result
    }

    /// The next part of a work's contents.
    ///
    /// # Errors
    /// When the site does not answer.
    pub async fn more(&self, key: &Key) -> Result<(), String> {
        let work = self.work(key).await?;
        let total = work
            .novel
            .as_ref()
            .and_then(|novel| novel.general_all_no)
            .unwrap_or_else(|| i32::try_from(work.episodes.len()).unwrap_or(0) + 100);
        let had: HashSet<i32> = self
            .0
            .parts_had
            .borrow()
            .iter()
            .filter(|(other, _)| other == key)
            .map(|(_, part)| *part)
            .collect();
        match next_part(key.0, &work.episodes, &had, total) {
            Some(part) => self.part(key, part).await.map(|_| ()),
            None => Ok(()),
        }
    }

    /// All of a work's contents up to an episode.
    ///
    /// # Errors
    /// When the site does not answer.
    pub async fn contents(&self, key: &Key, up_to: i32) -> Result<(), String> {
        // Episode numbers may skip: parts are asked for, in order, until the
        // episode is among the entries or every part has been had. A part
        // that adds nothing does not end it while another is still unhad.
        loop {
            let work = self.work(key).await?;
            if work.episodes.iter().any(|meta| meta.index == up_to) {
                return Ok(());
            }
            let total = work
                .novel
                .as_ref()
                .and_then(|novel| novel.general_all_no)
                .unwrap_or_else(|| i32::try_from(work.episodes.len()).unwrap_or(0) + 100);
            let had: HashSet<i32> = self
                .0
                .parts_had
                .borrow()
                .iter()
                .filter(|(other, _)| other == key)
                .map(|(_, part)| *part)
                .collect();
            // Past the part the episode stands in, nothing more tells of it.
            let Some(part) = next_part(key.0, &work.episodes, &had, total)
                .filter(|part| *part <= part_of(key.0, up_to.max(1)))
            else {
                return Ok(());
            };
            self.part(key, part).await?;
        }
    }

    /// A part on the way to a told total. A part that is not the last and
    /// brought nothing, with none of its entries standing either, was an
    /// empty page, not the end: it is asked for once more, and then said
    /// so instead of saving short quietly.
    async fn part_toward(
        &self,
        key: &Key,
        part: i32,
        before: usize,
        told: i32,
        empty_retried: &mut HashSet<i32>,
    ) -> Result<(), String> {
        self.part(key, part).await?;
        let after = self.work(key).await?;
        let stands = after
            .episodes
            .iter()
            .any(|meta| part_of(key.0, meta.index) == part);
        if part >= parts_of(key.0, told)
            || after.episodes.len() != before
            || stands
            || after.episodes.len() >= usize::try_from(told).unwrap_or(usize::MAX)
            || !empty_retried.insert(part)
        {
            return Ok(());
        }
        self.part(key, part).await?;
        let again = self.work(key).await?;
        if again.episodes.len() == before
            && !again
                .episodes
                .iter()
                .any(|meta| part_of(key.0, meta.index) == part)
        {
            return Err(format!(
                "目次の一部を読み込めませんでした（{} / {}話）。時間をおいてもう一度お試しください",
                again.episodes.len(),
                told
            ));
        }
        Ok(())
    }

    /// Every entry of a work's contents, however its episodes are numbered.
    ///
    /// `total` is what the work was last told to have, and may be stale or
    /// not told at all, so it is not the whole of the judgement: a part
    /// that brought a full hundred entries is followed by asking the next
    /// part, and the contents are whole only once a part brings fewer, or
    /// none. With no total told, parts are asked for in order until one
    /// brings fewer than a hundred. The other sites give the whole of it
    /// at once, so one part is the end there.
    async fn all_contents(&self, key: &Key, total: Option<i32>) -> Result<Vec<i32>, String> {
        // From the first part not yet had whole, not from the first part: a
        // work whose first page stands saved is not done at a hundred when
        // it has a hundred and one. A part that adds nothing is had, and the
        // next unhad one is asked for while any remains.
        let syosetu = matches!(key.0, Source::Narou | Source::Nocturne);
        let mut total = total.filter(|total| *total > 0);
        let mut retried = false;
        let mut empty_retried: HashSet<i32> = HashSet::new();
        // The last part has been asked for and brought fewer than a full
        // hundred, or none: there is no part after it.
        let mut end_had = false;
        loop {
            let work = self.work(key).await?;
            let had: HashSet<i32> = self
                .0
                .parts_had
                .borrow()
                .iter()
                .filter(|(other, _)| other == key)
                .map(|(_, part)| *part)
                .collect();
            if let Some(told) = total {
                if work.episodes.len() < usize::try_from(told).unwrap_or(usize::MAX) {
                    let Some(part) = next_part(key.0, &work.episodes, &had, told) else {
                        // Every part had, yet entries are missing: the work has grown
                        // since, or the site would not give them. Ask once more, so
                        // a site that is down is an error and not a quiet short save.
                        if retried {
                            break;
                        }
                        retried = true;
                        self.part(key, 1).await?;
                        continue;
                    };
                    let before = work.episodes.len();
                    self.part_toward(key, part, before, told, &mut empty_retried)
                        .await?;
                    continue;
                }
                // As many entries stand as were told. If the last of them
                // fills its part, the work may have grown past what was
                // told: the next part is asked for before this is whole.
                if !syosetu || end_had {
                    break;
                }
                let last = work
                    .episodes
                    .iter()
                    .map(|meta| part_of(key.0, meta.index))
                    .max()
                    .unwrap_or(1);
                let in_last = work
                    .episodes
                    .iter()
                    .filter(|meta| part_of(key.0, meta.index) == last)
                    .count();
                if in_last < 100 {
                    break;
                }
                let brought = self.part(key, last + 1).await?;
                if brought == 0 {
                    end_had = true;
                } else {
                    // More than was told: from here the end is found by
                    // asking, not by the stale total.
                    total = None;
                    end_had = brought < 100;
                }
                continue;
            }
            // No total told: parts in order until one brings fewer than a
            // full hundred. A part already had this run whose entries stand
            // fewer than a hundred is that end, with nothing more to ask.
            if !syosetu {
                if work.episodes.is_empty() && !had.contains(&1) {
                    self.part(key, 1).await?;
                    continue;
                }
                break;
            }
            if end_had {
                break;
            }
            let furthest = i32::try_from(had.len()).unwrap_or(i32::MAX - 1) + 1;
            let part = (1..=furthest).find(|part| !had.contains(part)).unwrap_or(1);
            if part > 1 {
                let before = part - 1;
                let in_before = work
                    .episodes
                    .iter()
                    .filter(|meta| part_of(key.0, meta.index) == before)
                    .count();
                if in_before < 100 && !work.episodes.is_empty() {
                    break;
                }
            }
            let brought = self.part(key, part).await?;
            end_had = brought < 100;
        }
        let indexes = episode_indexes(&self.work(key).await?.episodes);
        // Saving every episode means every one: short of the total is a
        // failure told plainly, never a quiet success.
        if let Some(told) = total
            && indexes.len() < usize::try_from(told).unwrap_or(usize::MAX)
        {
            return Err(format!(
                "目次をすべて読み込めませんでした（{} / {}話）。時間をおいてもう一度お試しください",
                indexes.len(),
                told
            ));
        }
        Ok(indexes)
    }

    // ------------------------------------------------------------------ texts

    async fn ask(&self, key: &Key, meta: &EpisodeMeta, short: bool) -> Result<Text, String> {
        let address = match key.0 {
            Source::Narou | Source::Nocturne => {
                sites::syosetu_episode(key.0, &key.1, meta.index, short)
            }
            Source::Kakuyomu => meta
                .url
                .clone()
                .ok_or_else(|| unread("本文", "話のURLがありません"))?,
            Source::Hameln => meta.url.clone().unwrap_or_else(|| {
                format!("https://syosetu.org/novel/{}/{}.html", key.1, meta.index)
            }),
        };
        let first = self.fetch(address.clone()).await;
        // An R-18 work stands on the h. host: the main one answers without the
        // text, or not at all. Either way the other host is asked, and only
        // when both fail is the first error the one reported.
        let html = if key.0 == Source::Hameln
            && address.starts_with("https://syosetu.org/")
            && first.as_ref().map_or(true, |html| !html.contains("honbun"))
        {
            let other = address.replacen("https://syosetu.org", "https://h.syosetu.org", 1);
            match self.fetch(other).await {
                Ok(html) if html.contains("honbun") || first.is_err() => html,
                _ => first?,
            }
        } else {
            first?
        };
        let (hybrid, title) = sites::read_episode(key.0, short, &html);
        Ok(Text {
            hybrid,
            title,
            url: Some(address),
            revised: meta.revised.clone().or_else(|| meta.update.clone()),
            fetched_at: Some(now_ms()),
            ..Text::default()
        })
    }

    async fn saved_text(key: &Key, episode: i32) -> Option<Text> {
        let json = queries::get_episode(key.0.id(), &key.1, i64::from(episode))
            .await
            .ok()?;
        let row: Value = parsed(&json).ok()?;
        let text = Text {
            hybrid: row["content"].as_str()?.to_owned(),
            revised: row["revisedAt"].as_str().map(str::to_owned),
            fetched_at: row["fetchedAt"].as_i64(),
            saved: Cell::new(true),
            ..Text::default()
        };
        (!text.is_empty()).then_some(text)
    }

    /// The text of an episode: at hand, saved, or asked for.
    async fn at_hand(&self, key: &Key, episode: i32, offline: bool) -> Result<Rc<Text>, String> {
        let mut work = self.work(key).await.unwrap_or_default();
        if !offline && work.novel.is_some() && meta_of(&work, episode).is_none() {
            // The number alone still finds most texts.
            if self.part(key, part_of(key.0, episode)).await.is_ok() {
                work = self.work(key).await.unwrap_or(work);
            }
        }
        let short = is_short(&work) == Some(true);
        let meta = meta_of(&work, episode)
            .cloned()
            .unwrap_or_else(|| EpisodeMeta {
                index: episode,
                ..EpisodeMeta::default()
            });
        let current = |text: &Text| is_current(&meta, text);
        let id = (key.clone(), episode);
        let coming = self.0.texts.borrow_mut().get(&id);
        if let Some(coming) = coming
            && let Ok(text) = coming.await
            && (offline || current(&text))
        {
            return Ok(text);
        }
        let (this, key, wanted) = (self.clone(), key.clone(), meta.clone());
        let loading = async move {
            let saved = Self::saved_text(&key, episode).await;
            let up_to_date = saved.as_ref().is_some_and(|text| is_current(&wanted, text));
            if offline || up_to_date {
                return saved.map(Rc::new).ok_or_else(|| OFFLINE.to_owned());
            }
            match (this.ask(&key, &wanted, short).await, saved) {
                (Ok(text), _) => Ok(Rc::new(text)),
                (Err(_), Some(text)) => Ok(Rc::new(Text {
                    outdated: true,
                    ..text
                })),
                (Err(e), None) => Err(e),
            }
        };
        let loading = loading.boxed_local().shared();
        self.0.texts.borrow_mut().put(id.clone(), loading.clone());
        let result = loading.await;
        if result.is_err() {
            self.0.texts.borrow_mut().forget(|other| *other == id);
        }
        result
    }

    async fn write_text(
        &self,
        key: &Key,
        episode: i32,
        text: &Text,
        epoch: u32,
    ) -> Result<(), String> {
        // Held across the whole write: a restore waits for this, and one
        // begun before a restore that reaches here after it writes nothing.
        let place = enter().await;
        if !self.same_epoch(epoch) || !place.current() {
            return Ok(()); // Begun before a restore: not into that database.
        }
        if text.saved.replace(true) {
            return Ok(());
        }
        let written = async {
            self.settle(key).await?;
            queries::save_episode(
                key.0.id(),
                &key.1,
                i64::from(episode),
                &text.hybrid,
                text.revised.as_deref(),
                text.title.as_deref(),
                text.url.as_deref(),
                None,
            )
            .await
        }
        .await;
        if written.is_err() {
            text.saved.set(false);
            self.changed(key);
            return written;
        }
        // One that is not in the contents yet is, from now on.
        let listed = self.0.works.borrow_mut().get(key);
        if listed.is_some_and(|work| meta_of(&work, episode).is_none()) {
            self.changed(key);
        }
        self.note(key, |work| {
            if let Some(meta) = work.episodes.iter_mut().find(|meta| meta.index == episode) {
                meta.is_downloaded = true;
                if meta.revised.is_none() {
                    meta.revised.clone_from(&text.revised);
                }
            }
        });
        written
    }

    /// The text of an episode that is read. It is saved while it is read.
    ///
    /// # Errors
    /// When it is neither saved nor to be had from the site.
    pub async fn text(&self, key: &Key, episode: i32, offline: bool) -> Result<Rc<Text>, String> {
        let text = self.at_hand(key, episode, offline).await?;
        if !text.saved.get() && !text.is_empty() {
            let epoch = self.epoch();
            let (this, key, text) = (self.clone(), key.clone(), Rc::clone(&text));
            (self.0.outside.later)(
                async move {
                    if let Err(e) = this.write_text(&key, episode, &text, epoch).await {
                        eprintln!("an episode was not saved: {e}");
                    }
                }
                .boxed_local(),
            );
        }
        Ok(text)
    }

    /// Gets an episode ready that is likely to be read next. It is in memory alone: a work that
    /// was only looked at is not one with saved episodes.
    pub async fn ahead(&self, key: &Key, episode: i32) {
        let _ = self.at_hand(key, episode, false).await; // Asked for again when it is read.
    }

    /// Saves an episode; false when the site does not give it.
    ///
    /// # Errors
    /// When the database cannot be written.
    pub async fn save(&self, key: &Key, episode: i32) -> Result<bool, String> {
        self.save_in_epoch(key, episode, self.epoch()).await
    }

    async fn save_in_epoch(&self, key: &Key, episode: i32, epoch: u32) -> Result<bool, String> {
        if !self.same_epoch(epoch) {
            return Ok(false);
        }
        match self.at_hand(key, episode, false).await {
            Ok(text) if !text.outdated && self.same_epoch(epoch) => {
                self.write_text(key, episode, &text, epoch).await?;
                Ok(self.same_epoch(epoch))
            }
            _ => Ok(false),
        }
    }

    /// The text of an episode if it is at hand now, to be set and drawn.
    #[must_use]
    pub fn ready(&self, key: &Key, episode: i32) -> Option<Rc<Text>> {
        let coming = self.0.texts.borrow_mut().get(&(key.clone(), episode))?;
        coming.peek()?.as_ref().ok().cloned()
    }

    /// Deletes the saved text of an episode.
    ///
    /// # Errors
    /// When the database cannot be written.
    pub async fn forget(&self, key: &Key, episode: i32) -> Result<(), String> {
        queries::delete_episode_content(key.0.id(), &key.1, i64::from(episode)).await?;
        let id = (key.clone(), episode);
        self.0.texts.borrow_mut().forget(|other| *other == id);
        self.changed(key);
        Ok(())
    }

    // -------------------------------------------------- every episode of a work

    /// The works whose episodes are being saved, or were not all.
    #[must_use]
    pub fn saving(&self) -> Vec<Saving> {
        let saving = self.0.saving.borrow();
        saving.iter().map(|(_, it)| it.clone()).collect()
    }

    /// Changes a run of saving; false once it was stopped.
    fn saves(&self, run: u32, change: impl FnOnce(&mut Saving)) -> bool {
        let mut saving = self.0.saving.borrow_mut();
        let it = saving.iter_mut().find(|(other, _)| *other == run);
        it.map(|(_, it)| change(it)).is_some()
    }

    pub fn stop_saving(&self, key: &Key) {
        let mut saving = self.0.saving.borrow_mut();
        saving.retain(|(_, it)| (it.source, &it.work_id) != (key.0, &key.1));
    }

    /// Saves every episode of a work, one after another, until it is stopped. `tell` is called
    /// whenever `saving` is another. False when it was stopped.
    ///
    /// # Errors
    /// When the contents cannot be had, or the database cannot be written.
    pub async fn save_all(&self, key: &Key, tell: impl Fn()) -> Result<bool, String> {
        let novel = self.work(key).await?.novel.clone().unwrap_or_default();
        let total = novel.general_all_no.unwrap_or(1);
        self.stop_saving(key); // What is left of the last time.
        let run = self.0.writes.get().wrapping_add(1);
        self.0.writes.set(run);
        self.0.saving.borrow_mut().push((
            run,
            Saving {
                source: key.0,
                work_id: key.1.clone(),
                title: novel.title.unwrap_or_else(|| key.1.clone()),
                current: 0,
                total,
                error: None,
            },
        ));
        tell();
        let ended = self.save_each(key, run, &tell).await;
        let to_its_end = self.saves(run, |_| ());
        let error = match &ended {
            Ok(0) => None,
            Ok(failures) => Some(format!("{failures}話を保存できませんでした")),
            Err(_) => Some("保存できませんでした".to_owned()),
        };
        if error.is_some() {
            self.saves(run, |it| it.error = error);
        } else {
            self.0
                .saving
                .borrow_mut()
                .retain(|(other, _)| *other != run);
        }
        tell();
        ended.map(|_| to_its_end)
    }

    /// How many the site did not give.
    async fn save_each(&self, key: &Key, run: u32, tell: &impl Fn()) -> Result<i32, String> {
        let epoch = self.epoch();
        // The work itself first, always: a total told long ago, or never
        // told, would end the save short of the episodes there are now
        // and call it done. What the site says now is what is saved.
        self.refresh(key).await?;
        let total = self
            .work(key)
            .await?
            .novel
            .as_ref()
            .and_then(|novel| novel.general_all_no)
            .filter(|total| *total > 0);
        if let Some(total) = total {
            self.saves(run, |it| it.total = total);
            tell();
        }
        // The entries of the contents themselves, gaps in their numbers and
        // all: 1..=total would ask for episodes that are not there and miss
        // the ones after a gap.
        let episodes = self.all_contents(key, total).await?;
        let episodes = if episodes.is_empty() {
            vec![1]
        } else {
            episodes
        };
        self.saves(run, |it| {
            it.total = i32::try_from(episodes.len()).unwrap_or(it.total);
        });
        let mut failures = 0;
        for episode in episodes {
            if !self.saves(run, |_| ()) || !self.same_epoch(epoch) {
                break;
            }
            if !self.save_in_epoch(key, episode, epoch).await? {
                failures += 1;
            } else if self.saves(run, |it| it.current += 1) {
                tell();
            }
        }
        Ok(failures)
    }

    /// Gets an episode ready that is likely to be read next, while something else goes on.
    pub fn ahead_later(&self, key: Key, episode: i32) {
        let this = self.clone();
        (self.0.outside.later)(async move { this.ahead(&key, episode).await }.boxed_local());
    }

    // ------------------------------------------------- the library and history

    /// # Errors
    /// When the database cannot be read.
    pub async fn library(&self) -> Result<Vec<Novel>, String> {
        parsed(&queries::library().await?)
    }

    /// The library works whose title, writer or story contains `word`, newest first.
    ///
    /// # Errors
    /// When the database cannot be read.
    pub async fn search_library(&self, word: &str) -> Result<Vec<Novel>, String> {
        parsed(&queries::search_library(word).await?)
    }

    /// # Errors
    /// When the database cannot be written.
    pub async fn add(&self, key: &Key) -> Result<(), String> {
        self.settle(key).await?;
        queries::add_library(key.0.id(), &key.1).await?;
        self.changed(key);
        Ok(())
    }

    /// # Errors
    /// When the database cannot be written.
    pub async fn remove(&self, key: &Key, with_saved: bool) -> Result<(), String> {
        queries::remove_library(key.0.id(), &key.1, with_saved).await?;
        if with_saved {
            self.0.texts.borrow_mut().forget(|(other, _)| other == key);
        }
        self.changed(key);
        Ok(())
    }

    /// # Errors
    /// When the database cannot be read.
    pub async fn folders(&self) -> Result<Vec<crate::types::Folder>, String> {
        parsed(&queries::folders().await?)
    }

    /// # Errors
    /// When the database cannot be written.
    pub async fn create_folder(&self, name: &str) -> Result<(), String> {
        queries::create_folder(name).await
    }

    /// # Errors
    /// When the database cannot be written.
    pub async fn rename_folder(&self, id: i64, name: &str) -> Result<(), String> {
        queries::rename_folder(id, name).await
    }

    /// # Errors
    /// When the database cannot be written.
    pub async fn delete_folder(&self, id: i64) -> Result<(), String> {
        queries::delete_folder(id).await
    }

    /// # Errors
    /// When the database cannot be written.
    pub async fn move_to_folder(
        &self,
        works: &[crate::types::WorkRef],
        folder_id: Option<i64>,
    ) -> Result<(), String> {
        let works: Vec<(String, String)> = works
            .iter()
            .map(|w| (w.source.id().to_owned(), w.work_id.clone()))
            .collect();
        queries::move_to_folder(&works, folder_id).await
    }

    /// # Errors
    /// When the database cannot be read.
    pub async fn history(&self) -> Result<Vec<Novel>, String> {
        parsed(&queries::history().await?)
    }

    /// Notes that an episode is read.
    ///
    /// # Errors
    /// When the database cannot be written.
    pub async fn read(&self, key: &Key, episode: i32) -> Result<(), String> {
        self.settle(key).await?;
        queries::add_history(key.0.id(), &key.1, i64::from(episode)).await?;
        self.note(key, |work| work.last_read_episode = Some(episode));
        Ok(())
    }

    /// # Errors
    /// When the database cannot be written.
    pub async fn unread(&self, key: &Key) -> Result<(), String> {
        queries::delete_history(key.0.id(), &key.1).await?;
        self.changed(key);
        Ok(())
    }

    /// The works with saved episodes: all of them, or some.
    ///
    /// # Errors
    /// When the database cannot be read.
    pub async fn saved(&self, all: bool) -> Result<Vec<SavedWork>, String> {
        parsed(&queries::download_summaries(if all { 2 } else { 1 }).await?)
    }

    // ------------------------------------------------------------------ lists

    fn works_of(&self, found: sites::Listed) -> Listed {
        Listed {
            has_more: found.has_more,
            all_count: found.all_count,
            novels: self.remember(found.novels),
        }
    }

    /// The first pages of a ranking, each asked for once.
    ///
    /// # Errors
    /// When the site does not answer.
    pub async fn ranking(&self, input: &RankingInput, pages: i32) -> Result<Listed, String> {
        let mut all = Listed {
            has_more: true,
            ..Listed::default()
        };
        let mut seen = HashSet::new();
        for page in 1..=pages {
            if !all.has_more {
                break;
            }
            let id = (input.clone(), page);
            let at_hand = self.0.rankings.borrow_mut().get(&id);
            let works = if let Some(works) = at_hand {
                works
            } else {
                let text = self.fetch(sites::ranking(input, page)).await?;
                let found = sites::read_ranking(input, page, &text)
                    .map_err(|e| unread("ランキング", &e))?;
                let works = Rc::new(self.works_of(found));
                self.0.rankings.borrow_mut().put(id, Rc::clone(&works));
                works
            };
            all.has_more = works.has_more;
            // A work may move to the next page while the list is read.
            let fresh = works
                .novels
                .iter()
                .filter(|novel| seen.insert(novel.work_id.clone()));
            all.novels.extend(fresh.cloned());
        }
        Ok(all)
    }

    /// # Errors
    /// When the site does not answer.
    pub async fn search(&self, query: &SearchInput, page: i32) -> Result<Listed, String> {
        let text = self.fetch(sites::search(query, page)).await?;
        sites::read_search(query.source, page, &text)
            .map(|found| self.works_of(found))
            .map_err(|e| unread("検索", &e))
    }

    /// The works of a writer on Narou.
    ///
    /// # Errors
    /// When the site does not answer.
    pub async fn author(&self, user_id: i64) -> Result<Vec<Novel>, String> {
        let text = self.fetch(sites::author(user_id)).await?;
        sites::read_narou_list(Source::Narou, &text)
            .map(|found| self.remember(found.novels))
            .map_err(|e| unread("作者", &e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_goes_by_the_contents_not_the_numbers() {
        let meta = |index| EpisodeMeta {
            index,
            ..EpisodeMeta::default()
        };
        // A gap: episode 2 is not there, episode 3 is, and is saved.
        assert_eq!(episode_indexes(&[meta(3), meta(1), meta(3)]), [1, 3]);
    }

    #[test]
    fn contents_are_asked_for_from_the_first_part_not_had() {
        let metas = |indexes: &[i32]| {
            indexes
                .iter()
                .map(|&index| EpisodeMeta {
                    index,
                    ..EpisodeMeta::default()
                })
                .collect::<Vec<_>>()
        };
        let range = |from: i32, to: i32| metas(&(from..=to).collect::<Vec<_>>());
        let none = HashSet::new();
        // A hundred saved of a hundred and one: the second part is next.
        assert_eq!(
            next_part(Source::Narou, &range(1, 100), &none, 101),
            Some(2)
        );
        // Two pages saved of two hundred and fifty: the third is next.
        assert_eq!(
            next_part(Source::Narou, &range(1, 200), &none, 250),
            Some(3)
        );
        // A gap in the numbering: as many entries as the work has is whole.
        assert_eq!(next_part(Source::Narou, &metas(&[1, 3]), &none, 2), None);
        // A gap inside a page had whole: the next part, not the gap.
        let mut gapped = range(1, 99);
        gapped.extend(metas(&[201]));
        assert_eq!(
            next_part(Source::Narou, &gapped, &HashSet::from([1]), 101),
            Some(2)
        );
        // A part that added nothing is had; the one after it is asked for.
        assert_eq!(
            next_part(Source::Narou, &range(1, 100), &HashSet::from([2]), 250),
            Some(3)
        );
        // Some of a page is not the page: it is asked for again as it grows.
        assert_eq!(
            next_part(Source::Narou, &range(1, 150), &none, 200),
            Some(2)
        );
    }

    #[test]
    fn a_hameln_page_from_the_web_view_stands_in_for_asking() {
        let shelf = Shelf::new(Outside {
            fetch: Box::new(|_| async { Err("HTTP 403".to_owned()) }.boxed_local()),
            later: Box::new(|_| {}),
        });
        let address = "https://syosetu.org/?mode=rank_day".to_owned();
        // The check page itself, and another site's page, are refused.
        assert!(
            shelf
                .take_hameln_page(
                    address.clone(),
                    "<title>Just a moment...</title>".to_owned()
                )
                .is_err()
        );
        assert!(
            shelf
                .take_hameln_page(
                    "https://example.com/".to_owned(),
                    "<html></html>".to_owned()
                )
                .is_err()
        );
        shelf
            .take_hameln_page(address.clone(), "<html>ranking</html>".to_owned())
            .unwrap();
        let pages = shelf.0.hameln_pages.borrow();
        assert_eq!(pages[&address].1, "<html>ranking</html>");
    }

    #[test]
    fn a_text_with_no_revision_mark_is_rechecked_when_old() {
        let meta = EpisodeMeta::default();
        let fresh = Text {
            fetched_at: Some(now_ms()),
            ..Text::default()
        };
        let old = Text {
            fetched_at: Some(now_ms() - RECHECK_AFTER_MS - 1),
            ..Text::default()
        };
        assert!(is_current(&meta, &fresh));
        assert!(!is_current(&meta, &old));
        assert!(!is_current(&meta, &Text::default()));
    }
}
