import { openUrl, signal, WebView, type WebViewNavigation, type WebViewRef } from "nsh";
import {
  Button,
  flex1,
  Inset,
  type Layout,
  row,
  screen,
  space,
  toast,
  Txt,
  View,
} from "novelty-ui";
import { AppPage } from "../components/AppPage";
import { hamelnPage, nav } from "../store";

/** The same name the app asks the site with, so the check is passed as one browser. */
const USER_AGENT =
  "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";

/** The rankings, brought over together so each tab then opens. */
const RANKINGS = ["rank_day", "rank_week", "rank_month", "rank_year", "rank_total"].map(
  (mode) => `https://syosetu.org/?mode=${mode}`,
);

const bar = { ...row, gap: space.sm, flexWrap: "wrap" } satisfies Layout;

/**
 * Hameln in the app's own web view. The site's access check stops the
 * app's own asking, and the record of having passed it cannot leave the
 * web view, so once the person has passed it here, the pages are fetched
 * in the page and brought over; they stand in for asking the site for a
 * while, and the work can be read here meanwhile either way.
 */
export function HamelnWebPage(props: { url: string }) {
  const here = signal<WebViewNavigation | null>(null);
  const taking = signal(false);
  let web: WebViewRef | undefined;

  const take = async () => {
    if (taking() || !web) return;
    const view = web;
    taking.set(true);
    try {
      const at = here()?.url ?? props.url;
      const origin = new URL(at).origin;
      // This page, and the rankings when on the main host: each fetched
      // in the page, where the passed check is remembered. One at a
      // time, as a page is large and an answer is capped.
      // A work's page is read with its contents page, and the other way
      // round: bring both, whichever of them is showing.
      const work = /[?&]nid=(\d+)/.exec(at)?.[1] ?? /\/novel\/(\d+)\//.exec(at)?.[1];
      const pair =
        work === undefined
          ? []
          : [`${origin}/?mode=ss_detail&nid=${work}`, `${origin}/novel/${work}/`];
      const wanted = [
        ...new Set([at, ...pair, ...(origin === "https://syosetu.org" ? RANKINGS : [])]),
      ].filter((url) => url.startsWith(`${origin}/`));
      let taken = 0;
      for (const url of wanted) {
        const { value } = await view.evaluate(
          `(async () => {
             const answer = await fetch(${JSON.stringify(url)}, { credentials: "include" });
             return { ok: answer.ok, status: answer.status, html: await answer.text() };
           })()`,
          { timeout: 30000 },
        );
        const page = value as { ok: boolean; status: number; html: string };
        if (!page.ok) continue;
        try {
          hamelnPage(url, page.html);
          taken += 1;
        } catch {
          // The check page itself: not taken, and told of below if none was.
        }
      }
      if (taken === 0) {
        toast("まだアクセス確認のページです。確認を終えてからもう一度押してください", "error");
        return;
      }
      toast("取り込みました。戻って再試行してください");
      nav.pop();
    } catch {
      toast("取り込めませんでした。ページが見えてからもう一度押してください", "error");
    } finally {
      taking.set(false);
    }
  };

  return (
    <AppPage title="ハーメルン">
      <View style={screen()}>
        <Inset gap="sm">
          <Txt kind="small" tone="muted">
            アクセス確認が表示されたら、確認を終えてランキングや作品が見えるようになってから「取り込んで戻る」を押してください。取り込んだページは30分ほどアプリ内に残り、その間はランキングや作品を開けます。この画面のまま読むこともできます。
          </Txt>
          <View style={bar}>
            <Button
              label="取り込んで戻る"
              disabled={taking() || (here()?.loading ?? true)}
              onPress={() => void take()}
            />
            <Button
              label="戻る"
              variant="secondary"
              disabled={!here()?.canGoBack}
              onPress={() => web?.goBack()}
            />
            <Button label="再読み込み" variant="secondary" onPress={() => web?.reload()} />
            <Button
              label="ブラウザで開く"
              variant="secondary"
              onPress={() =>
                openUrl(here()?.url ?? props.url).catch(() =>
                  toast("リンクを開けませんでした", "error"),
                )
              }
            />
          </View>
          <Txt kind="small" tone="muted" lines={1}>
            {here()?.loading ? "読み込み中…" : (here()?.title ?? "")}
          </Txt>
        </Inset>
        <WebView
          ref={(node) => {
            web = node;
          }}
          src={props.url}
          userAgent={USER_AGENT}
          style={flex1}
          onNavigationStateChange={(n) => here.set(n)}
          onError={() => toast("ページを読み込めませんでした", "error")}
        />
      </View>
    </AppPage>
  );
}
