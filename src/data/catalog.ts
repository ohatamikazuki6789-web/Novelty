//! Site catalog data and display helpers.

import type { Novel, Source } from "./types";

export const GENRES: Record<Source, { id: string; name: string }[]> = {
  narou: [
    { id: "101", name: "異世界〔恋愛〕" },
    { id: "102", name: "現実世界〔恋愛〕" },
    { id: "201", name: "ハイファンタジー〔ファンタジー〕" },
    { id: "202", name: "ローファンタジー〔ファンタジー〕" },
    { id: "301", name: "純文学〔文芸〕" },
    { id: "302", name: "ヒューマンドラマ〔文芸〕" },
    { id: "303", name: "歴史〔文芸〕" },
    { id: "304", name: "推理〔文芸〕" },
    { id: "305", name: "ホラー〔文芸〕" },
    { id: "306", name: "アクション〔文芸〕" },
    { id: "307", name: "コメディー〔文芸〕" },
    { id: "401", name: "VRゲーム〔SF〕" },
    { id: "402", name: "宇宙〔SF〕" },
    { id: "403", name: "空想科学〔SF〕" },
    { id: "404", name: "パニック〔SF〕" },
    { id: "9901", name: "童話〔その他〕" },
    { id: "9902", name: "詩〔その他〕" },
    { id: "9903", name: "エッセイ〔その他〕" },
    { id: "9904", name: "リプレイ〔その他〕" },
    { id: "9999", name: "その他〔その他〕" },
  ],
  // The R18 API has no genre; its works carry none.
  nocturne: [],
  moonlight: [],
  midnight: [],
  // No longer offered; kept so a work saved from there still stands.
  hameln: [],
  kakuyomu: [
    { id: "LOVE_STORY", name: "恋愛" },
    { id: "ROMANCE", name: "ラブコメ" },
    { id: "FANTASY", name: "ファンタジー" },
    { id: "ACTION", name: "アクション" },
    { id: "SF", name: "SF" },
    { id: "HISTORY", name: "歴史" },
    { id: "MYSTERY", name: "ミステリー" },
    { id: "HORROR", name: "ホラー" },
    { id: "DRAMA", name: "ドラマ" },
    { id: "CRITICISM", name: "批評" },
    { id: "NONFICTION", name: "ノンフィクション" },
    { id: "OTHERS", name: "その他" },
  ],
};

const R18_RANKING_TYPES = [
  { id: "d", label: "日間", path: "dailypoint" },
  { id: "w", label: "週間", path: "weeklypoint" },
  { id: "m", label: "月間", path: "monthlypoint" },
  { id: "q", label: "四半期", path: "quarterpoint" },
  { id: "all", label: "累計", path: "hyoka" },
];

export const RANKING_TYPES: Record<Source, { id: string; label: string; path: string }[]> = {
  narou: [
    { id: "d", label: "日間", path: "dailypoint" },
    { id: "w", label: "週間", path: "weeklypoint" },
    { id: "m", label: "月間", path: "monthlypoint" },
    { id: "q", label: "四半期", path: "quarterpoint" },
    { id: "all", label: "累計", path: "hyoka" },
  ],
  nocturne: R18_RANKING_TYPES,
  moonlight: R18_RANKING_TYPES,
  midnight: R18_RANKING_TYPES,
  hameln: [],
  kakuyomu: [
    { id: "daily", label: "日間", path: "daily" },
    { id: "weekly", label: "週間", path: "weekly" },
    { id: "monthly", label: "月間", path: "monthly" },
    { id: "yearly", label: "年間", path: "yearly" },
    { id: "entire", label: "累計", path: "entire" },
  ],
};

export const NOVEL_TYPES: Record<string, string> = {
  t: "短編",
  r: "連載中",
  er: "完結済連載作品",
  re: "すべての連載作品",
  ter: "短編と完結済連載作品",
};

export const NOVEL_ORDERS: Record<string, string> = {
  new: "新着更新順",
  favnovelcnt: "ブックマーク数の多い順",
  reviewcnt: "レビュー数の多い順",
  hyoka: "総合ポイントの高い順",
  hyokaasc: "総合ポイントの低い順",
  dailypoint: "日間ポイントの高い順",
  weeklypoint: "週間ポイントの高い順",
  monthlypoint: "月間ポイントの高い順",
  quarterpoint: "四半期ポイントの高い順",
  yearlypoint: "年間ポイントの高い順",
  impressioncnt: "感想の多い順",
  hyokacnt: "評価者数の多い順",
  hyokacntasc: "評価者数の少ない順",
  weekly: "週間ユニークユーザの多い順",
  lengthdesc: "作品本文の文字数が多い順",
  lengthasc: "作品本文の文字数が少ない順",
  generalfirstup: "初回掲載順",
  ncodeasc: "Nコード昇順",
  ncodedesc: "Nコード降順",
  old: "更新が古い順",
};

export function buildWorkUrl(source: Source, workId: string, siteUrl?: string | null): string {
  // Where the work actually stands, when that is not its site's main host.
  if (siteUrl) return siteUrl;
  if (source === "kakuyomu") return `https://kakuyomu.jp/works/${workId}`;
  if (source === "hameln") return `https://syosetu.org/novel/${workId}/`;
  const host =
    source === "nocturne" || source === "moonlight" || source === "midnight"
      ? "novel18.syosetu.com"
      : "ncode.syosetu.com";
  return `https://${host}/${workId.toLowerCase()}/`;
}

/** How a site is named on the screens. */
export const SOURCE_LABELS: Record<Source, string> = {
  narou: "なろう",
  kakuyomu: "カクヨム",
  nocturne: "ノクターン",
  moonlight: "ムーンライト",
  midnight: "ミッドナイト",
  hameln: "ハーメルン",
};

export function genreName(source: Source, genreId?: string | null): string {
  // R18 works have no genre to name.
  if (source !== "narou" && source !== "kakuyomu") return "";
  if (!genreId || genreId === "-1") return "不明";
  return GENRES[source].find((g) => g.id === genreId)?.name ?? "不明";
}

/** Each work once: a site's pages overlap when its order changes between two requests. */
export const uniqueWorks = (novels: Novel[]): Novel[] => [
  ...new Map(novels.map((n) => [`${n.source}:${n.workId}`, n])).values(),
];

/**
 * How many episodes are unread, wherever it is told. Counted by the episodes
 * there are, not by their numbers: numbers may skip. The database counts it
 * for a list; where the contents are at hand they are counted here, with the
 * part of them at hand the count is not known and null is told. A short
 * story is one.
 */
export const unreadCount = (
  novel: Novel,
  lastEpisodeId = novel.lastEpisodeId,
  indexes?: readonly number[],
): number | null => {
  // One rule, the same as the unread_count in queries.rs. Null is
  // "not known": no total told, or none or only part of the contents at
  // hand, where the rest cannot be told to stand after the place read
  // to. The numbers alone cannot tell it either: numbers may skip, so
  // total minus the place read to can be nothing while episodes stand
  // unread after it.
  if (novel.novelType === 2)
    return lastEpisodeId === null || lastEpisodeId === undefined || lastEpisodeId < 1 ? 1 : 0;
  const total = novel.generalAllNo ?? 0;
  if (total <= 0) return null;
  if (lastEpisodeId === null || lastEpisodeId === undefined) return total;
  if (indexes !== undefined) {
    const known = new Set(indexes);
    if (known.size < total) return null;
    return [...known].filter((index) => index > lastEpisodeId).length;
  }
  // The database's word stands, null and all: null there is "not known",
  // and turning it into a number here would tell a count nobody knows.
  if (novel.unreadCount !== undefined) return novel.unreadCount;
  // The database told nothing (a work only seen in a list): with a place
  // read to and no contents at hand, it is not known.
  return null;
};

/**
 * "第3話まで" for the place read to: where that episode stands among
 * the whole contents when the database could tell it (numbers may
 * skip, so the place is not the number), and the episode's own
 * number when it could not.
 */
export const readPlaceLabel = (novel: Novel): string => {
  const place = novel.lastEpisodePlace;
  if (place !== null && place !== undefined && place > 0) return `第${place}話まで`;
  const number = novel.lastEpisodeId;
  return number !== null && number !== undefined && number > 0 ? `第${number}話まで` : "";
};

/** Many writers number their episodes themselves. */
export const episodeTitle = (index: number, subtitle?: string | null): string =>
  /^(第[\d０-９〇一二三四五六七八九十百千]+|[\d０-９]+)話/.test(subtitle ?? "")
    ? (subtitle ?? "")
    : `第${index}話　${subtitle ?? ""}`.trim();

export function statusLabel(novel: Novel): string {
  if (novel.novelType === 2) return "短編";
  if (novel.end === 1) return "連載中";
  return "完結";
}

/** Tags as they are written, split on any space, each once. */
export const tagsOf = (keyword?: string | null): string[] => [
  ...new Set((keyword ?? "").split(/[\s\u3000]+/).filter((k) => k.length > 0)),
];

export function metaText(novel: Novel): string {
  const point = novel.allPoint;
  if (point === null || point === undefined) return "";
  const digits = String(point).replace(/\B(?=(\d{3})+$)/g, ",");
  return novel.source === "kakuyomu" ? `★${digits}` : `${digits}pt`;
}

/** "6日前" / "12月25日" / "2021年8月17日", as Kakuyomu's my page tells an update. */
export function updatedLabel(novel: Novel, now = Date.now()): string {
  const raw = novel.novelUpdatedAt;
  if (!raw) return "";
  const at = Date.parse(raw.replace(" ", "T"));
  if (Number.isNaN(at)) return "";
  const days = Math.floor((now - at) / 86_400_000);
  const d = new Date(at);
  let when: string;
  if (days <= 0) when = "今日";
  else if (days === 1) when = "昨日";
  else if (days < 30) when = `${days}日前`;
  else if (d.getFullYear() === new Date(now).getFullYear())
    when = `${d.getMonth() + 1}月${d.getDate()}日`;
  else when = `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`;
  return `${when} 更新`;
}

/** "607,373文字（読了目安 12時間34分）": about 500 chars a minute, as Narou reckons. */
export function charsLabel(novel: Novel): string {
  const chars = novel.totalChars;
  if (!chars) return "";
  const minutes = Math.round(chars / 500);
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  const aim = hours > 0 ? `${hours}時間${rest}分` : `${rest}分`;
  return `${chars.toLocaleString()}文字（読了目安 ${aim}）`;
}

/** "連載中 296話" / "完結済 242話" / "短編". */
export function serialLabel(novel: Novel): string {
  const total = novel.generalAllNo ?? 0;
  if (novel.novelType === 2 || (total <= 1 && novel.end !== 1)) return "短編";
  return `${novel.end === 1 ? "連載中" : "完結済"} ${total.toLocaleString()}話`;
}
