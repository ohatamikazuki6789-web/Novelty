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
type Parts = HashMap<(Key, i32), Loading<Vec<i32>>>;

/// What the shelf needs of the app around it.
pub struct Outside {
    /// The text at an address.
    pub fetch: Box<dyn Fn(String) -> LocalBoxFuture<'static, Result<String, String>>>,
    /// Waits a while, so a site is not asked page after page at once.
    pub wait: Box<dyn Fn(std::time::Duration) -> LocalBoxFuture<'static, ()>>,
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
    parts: RefCell<Parts>,
    /// Parts of tables of contents already had this run, with the episode
    /// numbers they brought: a part whose entries are only some of a page
    /// is asked for again, one had whole is not, and what a part brought
    /// tells an empty page from the end of the contents.
    parts_had: RefCell<HashMap<(Key, i32), Vec<i32>>>,
    /// When each work was last refreshed whole, in milliseconds: saving
    /// every episode need not ask again for a work just asked for.
    refreshed: RefCell<HashMap<Key, i64>>,
    /// Works whose episodes are being saved, or were not all, each with the number of its run.
    saving: RefCell<Vec<(u32, Saving)>>,
    /// Counts what was written, to tell a read that something changed in the meantime.
    writes: Cell<u32>,
    /// Which database is open: work begun before a restore must not write into it.
    epoch: Cell<u32>,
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

/// The episode numbers a part of the contents brought, in order.
fn brought_indexes(entries: &[Value]) -> Vec<i32> {
    entries
        .iter()
        .filter_map(|entry| entry["index"].as_i64())
        .filter_map(|index| i32::try_from(index).ok())
        .collect()
}

/// The end of the contents could not be told from a page the site
/// would not give: how many episodes stand, and that it is unconfirmed.
fn unconfirmed(had: usize) -> String {
    format!(
        "目次をすべて読み込めませんでした（{had}話取得・完了未確認）。時間をおいてもう一度お試しください"
    )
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
        Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
            (total.max(1) + 99) / 100
        }
        Source::Kakuyomu | Source::Hameln => 1, // Hameln: legacy only, never asked.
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

/// A work refreshed this recently is not asked for again before saving
/// every episode: the total it told is still the site's word, and asking
/// again only spends the site's patience.
const REFRESH_FRESH_MS: i64 = 5 * 60 * 1000;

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
            refreshed: RefCell::default(),
            saving: RefCell::default(),
            writes: Cell::new(0),
            epoch: Cell::new(0),
        }))
    }

    async fn fetch(&self, address: String) -> Result<String, String> {
        let text = (self.0.outside.fetch)(address.clone())
            .await
            .map_err(|e| unread("通信", &e))?;
        // The R18 sites' age check answers instead of the page when it is not passed:
        // say so, rather than read it as a work with no episodes.
        if address.starts_with("https://novel18.syosetu.com/")
            && text.contains("ageauth")
            && !text.contains("p-novel__text")
            && !text.contains("p-eplist__sublist")
        {
            return Err(unread("年齢確認", "年齢確認を通れませんでした"));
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
        self.0.refreshed.borrow_mut().clear();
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
            Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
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
            // Legacy only: what is saved stands; nothing is asked for again.
            Source::Hameln => (Err(sites::ENDED.to_owned()), Err(sites::ENDED.to_owned())),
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
                self.0
                    .parts_had
                    .borrow_mut()
                    .insert((key.clone(), 1), brought_indexes(&contents));
                self.0.refreshed.borrow_mut().insert(key.clone(), now_ms());
                self.remember(vec![novel]);
                self.changed(key);
                self.write_contents(key, contents, epoch).await
            }
        }
    }

    /// Settles how many episodes of a work stand unread, for the library
    /// and the history: with only part of the contents at hand that count
    /// cannot be told (numbers may skip), so the whole of the contents is
    /// asked for, a part at a time, until it can. A work whose count
    /// already stands, and whose word of itself is at hand, is not asked
    /// for again. When the site does not answer, the count stays not
    /// known and this fails, so it can be tried again later.
    ///
    /// # Errors
    /// When the site does not answer, or the contents cannot be had whole.
    pub async fn settle_unread(&self, key: &Key) -> Result<(), String> {
        let told = |work: &Work| {
            work.novel
                .as_ref()
                .and_then(|novel| novel.general_all_no)
                .filter(|total| *total > 0)
        };
        // Whether the unread count stands without asking: a short story
        // is one, a work not yet read has its total unread, and a work
        // read partway needs as many entries as it has episodes.
        let stands = |work: &Work| {
            is_short(work) == Some(true)
                || told(work).is_some_and(|total| {
                    work.last_read_episode.is_none()
                        || work.episodes.len() >= usize::try_from(total).unwrap_or(usize::MAX)
                })
        };
        let work = self.work(key).await?;
        let word_at_hand = work
            .novel
            .as_ref()
            .is_some_and(|novel| novel.novel_updated_at.is_some() && told(&work).is_some());
        if stands(&work) && word_at_hand {
            return Ok(());
        }
        // The work itself first, so the total is the site's word now and
        // not one told long ago; that also brings the first part.
        self.refresh(key).await?;
        let work = self.work(key).await?;
        if stands(&work) {
            return Ok(());
        }
        // A breath after the first part the refresh brought, as between
        // the parts that follow.
        (self.0.outside.wait)(std::time::Duration::from_millis(400)).await;
        self.all_contents(key, told(&work), true).await?;
        Ok(())
    }

    /// The parts of a work's contents already had this run.
    fn had_parts(&self, key: &Key) -> HashSet<i32> {
        self.0
            .parts_had
            .borrow()
            .keys()
            .filter(|(other, _)| other == key)
            .map(|(_, part)| *part)
            .collect()
    }

    /// What a part already had brought, if it was had this run.
    fn part_brought(&self, key: &Key, part: i32) -> Option<Vec<i32>> {
        self.0.parts_had.borrow().get(&(key.clone(), part)).cloned()
    }

    /// The part of the contents an episode is in, asked for once however many wait for it.
    /// The episode numbers the part brought: a full part of a hundred may not
    /// be the last, and only asking the next one tells.
    async fn part(&self, key: &Key, part: i32) -> Result<Vec<i32>, String> {
        let id = (key.clone(), part);
        let coming = self.0.parts.borrow().get(&id).cloned();
        let coming = coming.unwrap_or_else(|| {
            let (this, key) = (self.clone(), key.clone());
            let epoch = self.epoch();
            let asked = async move {
                let short = this.work(&key).await.ok().and_then(|work| is_short(&work));
                let found = match key.0 {
                    Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
                        this.syosetu_part(&key, part, short == Some(true)).await?
                    }
                    Source::Kakuyomu => {
                        let page = this.fetch(sites::work(key.0, &key.1)).await?;
                        this.kakuyomu_contents(&key, &page).await?
                    }
                    Source::Hameln => return Err(sites::ENDED.to_owned()),
                };
                let brought = brought_indexes(&found);
                this.write_contents(&key, found, epoch).await?;
                Ok(brought)
            };
            let asked = asked.boxed_local().shared();
            self.0.parts.borrow_mut().insert(id.clone(), asked.clone());
            asked
        });
        let result = coming.await;
        self.0.parts.borrow_mut().remove(&id);
        if let Ok(brought) = &result {
            self.0.parts_had.borrow_mut().insert(id, brought.clone());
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
        let had = self.had_parts(key);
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
            let had = self.had_parts(key);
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

    /// Whether the part after `part` is shown to bring nothing, twice
    /// over: one empty answer may be a page the site would not give. A
    /// part bringing the same episodes as `brought` is the site
    /// repeating itself, which tells nothing about the end.
    async fn next_absent(
        &self,
        key: &Key,
        part: i32,
        brought: &[i32],
        had: usize,
    ) -> Result<bool, String> {
        let next = match self.part_brought(key, part + 1) {
            Some(next) => next,
            None => self.part(key, part + 1).await?,
        };
        if next.is_empty() {
            return Ok(self.part(key, part + 1).await?.is_empty());
        }
        if next == brought {
            return Err(unconfirmed(had));
        }
        Ok(false)
    }

    /// One part of the contents with no total told, at `scan_part`: true
    /// once the end is shown, by the next part bringing nothing.
    async fn scan_step(
        &self,
        key: &Key,
        work: &Work,
        scan_part: &mut i32,
        prev_brought: &mut Option<Vec<i32>>,
        empty_retried: &mut HashSet<i32>,
    ) -> Result<bool, String> {
        let part = *scan_part;
        let brought = match self.part_brought(key, part) {
            Some(brought) => brought,
            None => self.part(key, part).await?,
        };
        if !brought.is_empty() && prev_brought.as_ref() == Some(&brought) {
            return Err(unconfirmed(episode_indexes(&work.episodes).len()));
        }
        if brought.len() >= 100 {
            *prev_brought = Some(brought);
            *scan_part = part + 1;
            return Ok(false);
        }
        if !brought.is_empty() {
            // Fewer than a full part is the end only once the next
            // part is shown to bring nothing.
            let had = episode_indexes(&work.episodes).len();
            if self.next_absent(key, part, &brought, had).await? {
                return Ok(true);
            }
            *prev_brought = Some(brought);
            *scan_part = part + 1;
            return Ok(false);
        }
        // An empty part: asked for once more, then the part after it is
        // checked. Episodes after it mean it was a page not given.
        if empty_retried.insert(part) && !self.part(key, part).await?.is_empty() {
            return Ok(false);
        }
        let had = episode_indexes(&work.episodes).len();
        if !self.next_absent(key, part, &brought, had).await? {
            return Err(unconfirmed(had));
        }
        Ok(true)
    }

    /// Every entry of a work's contents, however its episodes are numbered.
    ///
    /// `total` is what the work was last told to have, and may be stale or
    /// not told at all, so it is not the whole of the judgement: a part
    /// that brought a full hundred entries is followed by asking the next
    /// part. With no total told, fewer than a hundred is not taken for
    /// the end by itself: the next part is asked for and must bring
    /// nothing (twice) before the contents are whole, an empty part is
    /// asked for again and the part after it checked, and a part that
    /// brings the same episodes as the one before it is the site
    /// repeating itself, not an end that can be trusted. The other sites
    /// give the whole of it at once, so one part is the end there.
    async fn all_contents(
        &self,
        key: &Key,
        total: Option<i32>,
        paced: bool,
    ) -> Result<Vec<i32>, String> {
        // From the first part not yet had whole: a work whose first page
        // stands saved is not done at a hundred when it has a hundred and one.
        let syosetu = matches!(
            key.0,
            Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight
        );
        let mut total = total.filter(|total| *total > 0);
        let mut retried = false;
        let mut empty_retried: HashSet<i32> = HashSet::new();
        let mut end_had = false;
        // With no total told: the part being looked at, and the one before it.
        let mut scan_part = 1;
        let mut prev_brought: Option<Vec<i32>> = None;
        // Asked for in the background, a part at a time with a breath
        // between, as with the library's refreshing.
        let mut paced_once = false;
        loop {
            if paced && paced_once {
                (self.0.outside.wait)(std::time::Duration::from_millis(400)).await;
            }
            paced_once = true;
            let work = self.work(key).await?;
            let had = self.had_parts(key);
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
                // One empty answer may be a page the site would not give,
                // as with no total told: the end stands only once the
                // next part brings nothing twice over.
                let brought = if brought.is_empty() {
                    self.part(key, last + 1).await?
                } else {
                    brought
                };
                if brought.is_empty() {
                    end_had = true;
                } else {
                    // More than was told: from here the end is found by
                    // asking, not by the stale total.
                    total = None;
                    scan_part = last + 1;
                    prev_brought = None;
                }
                continue;
            }
            // No total told.
            if !syosetu {
                if work.episodes.is_empty() && !had.contains(&1) {
                    self.part(key, 1).await?;
                    continue;
                }
                break;
            }
            if self
                .scan_step(
                    key,
                    &work,
                    &mut scan_part,
                    &mut prev_brought,
                    &mut empty_retried,
                )
                .await?
            {
                break;
            }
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
            Source::Narou | Source::Nocturne | Source::Moonlight | Source::Midnight => {
                sites::syosetu_episode(key.0, &key.1, meta.index, short)
            }
            Source::Kakuyomu => meta
                .url
                .clone()
                .ok_or_else(|| unread("本文", "話のURLがありません"))?,
            // Legacy only: saved texts are read from the database, not asked for.
            Source::Hameln => return Err(sites::ENDED.to_owned()),
        };
        let html = self.fetch(address.clone()).await?;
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
            Err(e) => Some(e.clone()),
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
        // The work itself first: a total told long ago, or never told,
        // would end the save short of the episodes there are now and call
        // it done. A work refreshed just now has already told its total,
        // so it is not asked for again. And when the site does not answer
        // but the whole contents already stand known, what stands is
        // saved anyway, with what could not be had counted as failures,
        // rather than nothing being saved at all.
        let fresh = self
            .0
            .refreshed
            .borrow()
            .get(key)
            .is_some_and(|at| now_ms().saturating_sub(*at) < REFRESH_FRESH_MS);
        let refresh_error = if fresh {
            None
        } else {
            self.refresh(key).await.err()
        };
        let work = self.work(key).await?;
        let total = work
            .novel
            .as_ref()
            .and_then(|novel| novel.general_all_no)
            .filter(|total| *total > 0);
        if let Some(total) = total {
            self.saves(run, |it| it.total = total);
            tell();
        }
        if refresh_error.is_some() {
            let whole = is_short(&work) == Some(true)
                || total.is_some_and(|told| {
                    work.episodes.len() >= usize::try_from(told).unwrap_or(usize::MAX)
                });
            if !whole {
                return Err(format!(
                    "目次をすべて読み込めませんでした（{}話取得・完了未確認）。時間をおいてもう一度お試しください",
                    episode_indexes(&work.episodes).len()
                ));
            }
        }
        // The entries of the contents themselves, gaps in their numbers and
        // all: 1..=total would ask for episodes that are not there and miss
        // the ones after a gap.
        let episodes = self.all_contents(key, total, false).await?;
        let episodes = if episodes.is_empty() {
            // A short story stands alone and may have no contents to list.
            // A serial with none listed is a page not given, not a first
            // episode to save in its place and call the work done.
            if is_short(&work) == Some(true) {
                vec![1]
            } else {
                return Err(
                    "目次をすべて読み込めませんでした（0話取得・完了未確認）。時間をおいてもう一度お試しください"
                        .to_owned(),
                );
            }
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

    /// A Narou writer's activity reports, newest first. The pages are
    /// public; a writer may keep them private, and then it is said so.
    ///
    /// # Errors
    /// When the site does not answer, or the reports are private.
    pub async fn author_blog(&self, user_id: i64) -> Result<crate::types::AuthorBlogList, String> {
        // Read until a page brings nothing new; the cap only stops a
        // page that never ends, and then it is told, not cut quietly.
        // One page past the cap is asked only to tell whether there
        // is more: exactly the cap is not "only part shown". A breath
        // stands between pages, as with the library's refreshing.
        const LAST_PAGE: i32 = 50;
        let mut all: Vec<crate::types::AuthorBlog> = Vec::new();
        let mut truncated = false;
        let mut more_unchecked = false;
        for page in 1..=LAST_PAGE + 1 {
            if page > 1 {
                (self.0.outside.wait)(std::time::Duration::from_millis(400)).await;
            }
            let address = format!(
                "https://mypage.syosetu.com/mypageblog/list/userid/{user_id}/{}",
                if page > 1 {
                    format!("?p={page}")
                } else {
                    String::new()
                }
            );
            // The page past the cap is only a probe: its failure does
            // not lose the fifty pages already had, and whether there
            // is more is then not known, which is told as that, not
            // as more standing there.
            let html = match self.fetch(address).await {
                Ok(html) => html,
                Err(_) if page > LAST_PAGE => {
                    more_unchecked = true;
                    break;
                }
                Err(e) => return Err(e),
            };
            let found = crate::sites::pages::narou_parse_blog_list(&html);
            if found.is_empty() {
                if page == 1 && html.contains("非公開") {
                    return Err("活動報告は非公開に設定されているため表示できません。".to_owned());
                }
                break;
            }
            let fresh: Vec<_> = found
                .into_iter()
                .filter(|entry| !all.iter().any(|had| had.key == entry.key))
                .collect();
            if page > LAST_PAGE {
                truncated = !fresh.is_empty();
                break;
            }
            if fresh.is_empty() {
                break;
            }
            all.extend(fresh);
        }
        Ok(crate::types::AuthorBlogList {
            entries: all,
            truncated,
            more_unchecked,
        })
    }

    /// One activity report entry whole.
    ///
    /// # Errors
    /// When the site does not answer.
    pub async fn author_blog_post(
        &self,
        user_id: i64,
        key: &str,
    ) -> Result<crate::types::AuthorBlogPost, String> {
        let html = self
            .fetch(format!(
                "https://mypage.syosetu.com/mypageblog/view/userid/{user_id}/blogkey/{key}/"
            ))
            .await?;
        Ok(crate::sites::pages::narou_parse_blog_post(&html))
    }

    /// The works a Narou writer has bookmarked, in the bookmark page's
    /// order, each with everything a search card shows: the page gives
    /// the N-codes, the API the rest. A writer may keep the list private.
    ///
    /// # Errors
    /// When the site does not answer, or the list is private.
    pub async fn author_bookmarks(
        &self,
        user_id: i64,
    ) -> Result<crate::types::AuthorBookmarks, String> {
        // As the activity reports: one page past the cap is asked
        // only to tell whether there is more, with a breath between.
        const LAST_PAGE: i32 = 50;
        let mut codes: Vec<String> = Vec::new();
        let mut truncated = false;
        let mut more_unchecked = false;
        for page in 1..=LAST_PAGE + 1 {
            if page > 1 {
                (self.0.outside.wait)(std::time::Duration::from_millis(400)).await;
            }
            let address = format!(
                "https://mypage.syosetu.com/mypagefavnovel/list/userid/{user_id}/{}",
                if page > 1 {
                    format!("?p={page}")
                } else {
                    String::new()
                }
            );
            let html = match self.fetch(address).await {
                Ok(html) => html,
                Err(_) if page > LAST_PAGE => {
                    more_unchecked = true;
                    break;
                }
                Err(e) => return Err(e),
            };
            let found = crate::sites::pages::narou_parse_bookmarks(&html);
            if found.is_empty() {
                if page == 1 && html.contains("非公開") {
                    return Err(
                        "ブックマークは非公開に設定されているため表示できません。".to_owned()
                    );
                }
                break;
            }
            if page > LAST_PAGE {
                truncated = found.iter().any(|code| !codes.contains(code));
                break;
            }
            let before = codes.len();
            for code in found {
                if !codes.contains(&code) {
                    codes.push(code);
                }
            }
            if codes.len() == before {
                break;
            }
        }
        let mut by_code: std::collections::HashMap<String, Novel> =
            std::collections::HashMap::new();
        for (at, chunk) in codes.chunks(50).enumerate() {
            if at > 0 {
                (self.0.outside.wait)(std::time::Duration::from_millis(400)).await;
            }
            let text = self.fetch(sites::by_ncodes(chunk)).await?;
            let found = sites::read_narou_list(Source::Narou, &text)
                .map_err(|e| unread("ブックマーク", &e))?;
            for novel in self.remember(found.novels) {
                by_code.insert(novel.work_id.clone(), novel);
            }
        }
        Ok(crate::types::AuthorBookmarks {
            novels: codes
                .iter()
                .filter_map(|code| by_code.remove(code))
                .collect(),
            truncated,
            more_unchecked,
        })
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
