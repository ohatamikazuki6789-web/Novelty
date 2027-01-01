//! What TSX gets, by the names it has there.

use nsh_core::prelude::*;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize, PropEnum)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Narou,
    Kakuyomu,
    Nocturne,
    Moonlight,
    Midnight,
    /// No longer offered; kept so a work saved from there still stands
    /// in the library, readable from what is saved and removable.
    Hameln,
}

impl Source {
    /// As it is in the database.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Narou => "narou",
            Self::Kakuyomu => "kakuyomu",
            Self::Nocturne => "nocturne",
            Self::Moonlight => "moonlight",
            Self::Midnight => "midnight",
            Self::Hameln => "hameln",
        }
    }

    /// A Syosetu site: Narou or one of its R18 sisters. They share an API shape and pages.
    #[must_use]
    pub const fn syosetu(self) -> bool {
        matches!(
            self,
            Self::Narou | Self::Nocturne | Self::Moonlight | Self::Midnight
        )
    }

    /// An R18 sister site, read through the R18 API and the R18 host.
    #[must_use]
    pub const fn r18(self) -> bool {
        matches!(self, Self::Nocturne | Self::Moonlight | Self::Midnight)
    }
}

/// The database has 0 and 1, the sites have neither.
fn flag<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(from)? {
        Value::Bool(yes) => yes,
        Value::Number(n) => n.as_i64() == Some(1),
        _ => false,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct Novel {
    pub source: Source,
    pub work_id: String,
    pub title: Option<String>,
    pub writer: Option<String>,
    pub user_id: Option<f64>,
    pub story: Option<String>,
    pub novel_type: Option<i32>,
    pub end: Option<i32>,
    pub genre_id: Option<String>,
    pub keyword: Option<String>,
    pub all_point: Option<f64>,
    pub global_point: Option<f64>,
    pub daily_point: Option<f64>,
    pub weekly_point: Option<f64>,
    pub monthly_point: Option<f64>,
    pub quarter_point: Option<f64>,
    pub general_all_no: Option<i32>,
    pub total_chars: Option<i64>,
    /// Where the work actually stands, when that is not its site's main host.
    pub site_url: Option<String>,
    pub added_at: Option<f64>,
    /// The folder of the library it stands in, when it is in one.
    pub folder_id: Option<i32>,
    pub last_episode_id: Option<i32>,
    /// Episodes after the last read one, counted by the contents there are:
    /// numbers may skip, so it is not the total less that number.
    pub unread_count: Option<i32>,
    /// Where the last read episode stands among the whole contents,
    /// when the whole of them is at hand: numbers may skip, so the
    /// place is not the number. Unset when it cannot be told.
    pub last_episode_place: Option<i32>,
    pub viewed_at: Option<f64>,
    pub updated_at: Option<f64>,
    pub novel_updated_at: Option<String>,
    #[serde(deserialize_with = "flag")]
    #[prop(default)]
    pub is_private: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct EpisodeMeta {
    pub index: i32,
    pub subtitle: Option<String>,
    pub url: Option<String>,
    pub update: Option<String>,
    pub revised: Option<String>,
    #[prop(default)]
    pub is_downloaded: bool,
}

/// A work, as far as it is known.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct Work {
    pub source: Source,
    pub work_id: String,
    pub novel: Option<Novel>,
    pub episodes: Vec<EpisodeMeta>,
    /// The first episode the contents at hand lack, when the site has more of them.
    pub missing: Option<i32>,
    pub in_library: bool,
    pub last_read_episode: Option<i32>,
}

/// A work with saved episodes.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedWork {
    pub source: Source,
    pub work_id: String,
    pub success_count: i32,
    pub total_episodes: i32,
    pub novel: Novel,
}

/// The works with saved episodes: those with some, and those with every one.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
pub struct Saved {
    pub some: Vec<SavedWork>,
    pub all: Vec<SavedWork>,
}

/// A work whose episodes are being saved, or were not all.
#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
pub struct Saving {
    pub source: Source,
    pub work_id: String,
    pub title: String,
    /// So many of `total` are saved.
    pub current: i32,
    pub total: i32,
    /// Why it ended before all were; unset while it goes on.
    pub error: Option<String>,
}

/// A folder the library is parted into, across the sites.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, JsObject)]
#[serde(default)]
pub struct Folder {
    pub id: i32,
    pub name: String,
}

/// A work named by its site and its id there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkRef {
    pub source: Source,
    pub work_id: String,
}

/// What is another than before. A part that is unset is as it was.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
pub struct Changes {
    /// The works of the library.
    pub library: Option<Vec<Novel>>,
    /// The folders of the library.
    pub folders: Option<Vec<Folder>>,
    /// The works that were read, the last one first.
    pub history: Option<Vec<Novel>>,
    pub saved: Option<Saved>,
    pub saving: Option<Vec<Saving>>,
    /// Each in the place of what was known of it.
    pub works: Vec<Work>,
    /// Why not all of it was done, when some of it may have been.
    pub error: Option<String>,
    /// The user stopped it on the way.
    pub stopped: bool,
}

/// How much is kept.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    pub novels: f64,
    pub library: f64,
    pub history: f64,
    pub contents: f64,
    pub content_bytes: f64,
}

/// The works a site lists.
#[derive(Clone, Debug, Default, PartialEq, JsObject)]
pub struct Listed {
    pub novels: Vec<Novel>,
    pub has_more: bool,
    pub all_count: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, JsObject)]
#[allow(clippy::struct_excessive_bools)] // Each is a box to tick.
pub struct SearchInput {
    #[prop(default)]
    pub source: Source,
    pub word: Option<String>,
    pub notword: Option<String>,
    #[prop(default)]
    pub title: bool,
    #[prop(default)]
    pub ex: bool,
    #[prop(default)]
    pub keyword: bool,
    #[prop(default)]
    pub wname: bool,
    pub genre_id: Option<String>,
    #[prop(rename = "type")]
    pub kind: Option<String>,
    pub order: Option<String>,
    pub serial_status: Option<String>,
    pub total_character_count_range: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, JsObject)]
pub struct RankingInput {
    #[prop(default)]
    pub source: Source,
    /// What the site calls the ranking.
    pub path: String,
    #[prop(default)]
    pub only_ongoing: bool,
    pub genre_id: Option<String>,
}

/// One entry of a Narou writer's activity report list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct AuthorBlog {
    pub key: String,
    pub title: String,
    pub date: String,
    pub excerpt: Option<String>,
}

/// A writer's activity reports, and whether more stand past what was read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct AuthorBlogList {
    pub entries: Vec<AuthorBlog>,
    /// More stands past the cap, told by asking one page past it.
    pub truncated: bool,
    /// That one page could not be asked, so whether more stands is
    /// not known: not the same as more standing there.
    pub more_unchecked: bool,
}

/// A writer's bookmarks, and whether more stand past what was read.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsObject)]
#[allow(clippy::derive_partial_eq_without_eq)] // A Novel is not Eq.
#[serde(rename_all = "camelCase", default)]
pub struct AuthorBookmarks {
    pub novels: Vec<Novel>,
    /// More stands past the cap, told by asking one page past it.
    pub truncated: bool,
    /// That one page could not be asked, so whether more stands is
    /// not known: not the same as more standing there.
    pub more_unchecked: bool,
}

/// The whole of one activity report entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, JsObject)]
#[serde(rename_all = "camelCase", default)]
pub struct AuthorBlogPost {
    pub title: String,
    pub date: String,
    pub body: String,
}
