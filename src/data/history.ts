//! When a work was read, in words.

/** "たった今閲覧" / "8時間前閲覧" / "3日前閲覧", as Kakuyomu's my page tells it. */
export function viewedLabel(viewedAt: number | null | undefined, now = Date.now()): string {
  if (!viewedAt) return "";
  const minutes = Math.floor((now - viewedAt) / 60_000);
  if (minutes < 1) return "たった今閲覧";
  if (minutes < 60) return `${minutes}分前閲覧`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}時間前閲覧`;
  const days = Math.floor(hours / 24);
  if (days < 30) return `${days}日前閲覧`;
  const d = new Date(viewedAt);
  return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日閲覧`;
}

export function historyDateLabel(viewedAt: number, now: Date): string {
  const viewed = new Date(viewedAt);
  const viewedDay = new Date(viewed.getFullYear(), viewed.getMonth(), viewed.getDate());
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const diff = Math.round((today.getTime() - viewedDay.getTime()) / 86400000);
  switch (diff) {
    case 0:
      return "今日";
    case 1:
      return "昨日";
    case 2:
      return "2日前";
    case 3:
      return "3日前";
    case 4:
      return "4日前";
    case 5:
      return "5日前";
    case 6:
      return "6日前";
    case 7:
      return "1週間前";
    default:
      return `${viewedDay.getFullYear()}年${viewedDay.getMonth() + 1}月${viewedDay.getDate()}日`;
  }
}
