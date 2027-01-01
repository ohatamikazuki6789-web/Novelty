//! What the user is told of an error. Those of Rust are told apart by their words.

/** A normalized error the UI can show without leaking raw exception text. */
export interface AppError {
  title: string;
  message: string;
  detail?: string;
}

function rawDetail(e: unknown): string | undefined {
  if (e === null || e === undefined) return undefined;
  if (e instanceof Error) return e.message;
  if (typeof e === "string") return e;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

/** What failed, and what can be done about it. `title` says the first. */
export function toAppError(e: unknown, title = "エラーが発生しました"): AppError {
  const detail = rawDetail(e);
  const text = detail ?? "";
  // Whole sentences of Rust are for the user as they are.
  if (text.endsWith("。")) return { title, message: text };
  if (text.includes("オフライン") || text.includes("offline")) {
    return {
      title,
      message: "オフラインモードをオフにすると読み込めます。保存済みの話はこのまま読めます。",
    };
  }
  if (text.includes("作品が見つかりません")) {
    return { title, message: "作品が削除されたか、非公開になった可能性があります。" };
  }
  if (text.includes("読み込めませんでした") || text.includes("HTTP ")) {
    // The reason, short enough to read off a screenshot: which refusal it was.
    const reason =
      text.match(/Cloudflareのアクセス確認(?: \(HTTP \d+\))?/)?.[0] ??
      text.match(/HTTP \d+/)?.[0] ??
      text.match(/一覧を読み取れませんでした（0件）/)?.[0] ??
      text.match(/想定と違うページが返りました（0件）/)?.[0] ??
      (text.includes("アクセス確認") ? "アクセス確認" : undefined);
    return {
      title,
      message: reason
        ? `サイトに接続できませんでした（${reason}）。時間をおいてもう一度お試しください。`
        : "サイトに接続できませんでした。時間をおいてもう一度お試しください。",
      detail,
    };
  }
  return { title, message: "もう一度お試しください。", detail };
}

/** One-line user-facing message for a toast. */
export function errorMessage(e: unknown, title?: string): string {
  const error = toAppError(e, title);
  return `${error.title}。${error.message}`;
}
