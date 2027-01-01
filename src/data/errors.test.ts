import { expect, test } from "nsh/test";
import { errorMessage, toAppError } from "./errors";

test("an error says what failed, and then what can be done about it", () => {
  const told = (e: unknown) => {
    const { title, message, detail } = toAppError(e, "復元できませんでした");
    expect(title).toBe("復元できませんでした");
    return [message, detail];
  };
  // What Rust wrote for the user stands as it is.
  expect(told("Noveltyのバックアップファイルではありません。")).toEqual([
    "Noveltyのバックアップファイルではありません。",
    undefined,
  ]);
  expect(told("オフライン")[0]).toContain("オフラインモードをオフにすると");
  expect(told("作品が見つかりませんでした")[0]).toContain("非公開");
  // The rest keeps its words for a report, and the reason shows on screen.
  expect(told(new Error("読み込めませんでした: 目次: HTTP 503"))).toEqual([
    "サイトに接続できませんでした（HTTP 503）。時間をおいてもう一度お試しください。",
    "読み込めませんでした: 目次: HTTP 503",
  ]);
  expect(told("読み込めませんでした: 通信: Cloudflareのアクセス確認 (HTTP 403)")[0]).toContain(
    "Cloudflareのアクセス確認 (HTTP 403)",
  );
  expect(told("読み込めませんでした: ランキング: 一覧を読み取れませんでした（0件）")[0]).toContain(
    "一覧を読み取れませんでした（0件）",
  );
  expect(told("disk I/O error")).toEqual(["もう一度お試しください。", "disk I/O error"]);
  expect(errorMessage("disk I/O error", "設定を保存できませんでした")).toBe(
    "設定を保存できませんでした。もう一度お試しください。",
  );
});
