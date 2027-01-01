import { announce, computed, signal } from "nsh";
import { BackHandler } from "nsh/mobile";
import {
  Button,
  CheckGroup,
  Disclosure,
  CheckRow,
  EmptyState,
  Entries,
  Field,
  flex1,
  IconButton,
  Inset,
  type Layout,
  Loading,
  middle,
  Scroll,
  SectionHeader,
  SelectField,
  Sheet,
  Tabs,
  TitleBar,
  Txt,
  View,
} from "novelty-ui";
import * as data from "../data";
import { nav, search, searchLibrary, settings, type Place } from "../store";
import { NovelTile } from "./NovelTile";

const shrink = { flexShrink: 1 } satisfies Layout;
const centered = { alignItems: "center" } satisfies Layout;

export type SearchScope = "site" | "library";

/** A search on a tab: its form in a sheet, its results in place of the tab's list. */
export function createSearch(active: () => boolean, scope: SearchScope = "site") {
  const source = signal<data.Source>("narou");
  const word = signal("");
  const notword = signal("");
  const title = signal(false);
  const ex = signal(false);
  const keyword = signal(false);
  const wname = signal(false);
  const genreIds = signal<string[]>([]);
  const novelType = signal("");
  const order = signal("new");
  const serialStatus = signal("");
  const charRange = signal("");
  const charMin = signal("");
  const charMax = signal("");
  const formOpen = signal(false);
  const shown = signal(false);
  const items = signal<data.Novel[]>([]);
  const allCount = signal(0);
  const page = signal(1);
  const loading = signal(false);
  const error = signal<data.AppError | null>(null);
  let generation = 0;

  // Free entry (in characters) wins over the preset when either bound is given.
  const charCountRange = () => {
    const bound = (text: string) =>
      text
        .replace(/[０-９]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0xfee0))
        .replace(/[^0-9]/g, "");
    let low = bound(charMin());
    let high = bound(charMax());
    if (low === "" && high === "") return charRange() === "" ? null : charRange();
    if (low !== "" && high !== "" && Number(low) > Number(high)) [low, high] = [high, low];
    return `${low}-${high}`;
  };

  const run = (reset: boolean) => {
    formOpen.set(false);
    shown.set(true);
    if (scope === "site" && settings().isOfflineMode) {
      error.set({
        title: "オフラインモード中は検索できません",
        message: "オフラインモードをオフにすると検索できます。",
      });
      return;
    }
    if (scope === "library" && !reset) return;
    if (reset) {
      items.set([]);
      allCount.set(0);
    }
    const nextPage = reset ? 1 : page();
    generation += 1;
    const current = generation;
    loading.set(true);
    error.set(null);
    const answer: Promise<data.Listed> =
      scope === "library"
        ? searchLibrary(word()).then((novels) => ({
            novels,
            hasMore: false,
            allCount: novels.length,
          }))
        : search(
            {
              source: source(),
              word: word(),
              notword: notword(),
              title: title(),
              ex: ex(),
              keyword: keyword(),
              wname: wname(),
              genreId: genreIds().length === 0 ? null : genreIds().join("-"),
              type: novelType() === "" ? null : novelType(),
              order: order(),
              serialStatus: serialStatus() === "" ? null : serialStatus(),
              totalCharacterCountRange: charCountRange(),
            },
            nextPage,
          );
    answer
      .then((res) => {
        if (generation !== current) return;
        items.set(reset ? res.novels : [...items(), ...res.novels]);
        allCount.set(res.allCount);
        page.set(nextPage + 1);
        if (reset) announce(`${res.allCount}件の作品が見つかりました`);
      })
      .catch((e) => {
        if (generation === current) {
          error.set(
            data.toAppError(
              e,
              scope === "library" ? "ライブラリを検索できませんでした" : "検索できませんでした",
            ),
          );
        }
      })
      .finally(() => {
        if (generation === current) loading.set(false);
      });
  };

  const switchSource = (src: data.Source) => {
    if (src === source()) return;
    source.set(src);
    if (src === "hameln") {
      title.set(false);
      ex.set(false);
      keyword.set(false);
      wname.set(false);
      genreIds.set([]);
      novelType.set("");
      order.set("new");
      serialStatus.set("");
      charRange.set("");
      charMin.set("");
      charMax.set("");
      notword.set("");
    } else if (src !== "kakuyomu") {
      serialStatus.set("");
      genreIds.set([]);
    } else {
      title.set(false);
      ex.set(false);
      keyword.set(false);
      wname.set(false);
      genreIds.set([]);
      novelType.set("");
      order.set("new");
    }
  };

  const close = () => {
    generation += 1;
    loading.set(false);
    shown.set(false);
  };
  // Back goes from the results to the tab's own list, as from a page.
  BackHandler.on("press", () => {
    if (!shown() || !active() || nav.routes().length > 1) return false;
    close();
    return true;
  });

  return {
    scope,
    source,
    switchSource,
    word,
    notword,
    title,
    ex,
    keyword,
    wname,
    genreIds,
    novelType,
    order,
    serialStatus,
    charRange,
    charMin,
    charMax,
    formOpen,
    shown,
    items,
    allCount,
    loading,
    error,
    run,
    close,
    /** Asks what to look for on `site`, when a site is searched. */
    ask: (site?: data.Source) => {
      if (site) switchSource(site);
      formOpen.set(true);
    },
  };
}

type Search = ReturnType<typeof createSearch>;

export function SearchForm(props: { search: Search }) {
  const {
    scope,
    source,
    switchSource,
    word,
    notword,
    title,
    ex,
    keyword,
    wname,
    genreIds,
    novelType,
    order,
    serialStatus,
    charRange,
    charMin,
    charMax,
    formOpen,
    run,
  } = props.search;
  const genreOpen = signal(false);
  const toggleGenre = (id: string, checked: boolean) =>
    genreIds.set(checked ? [...genreIds(), id] : genreIds().filter((g) => g !== id));

  const typeItems = () => [
    { value: "", title: "指定なし" },
    ...Object.entries(data.NOVEL_TYPES).map(([value, label]) => ({ value, title: label })),
  ];

  const orderItems = () =>
    Object.entries(data.NOVEL_ORDERS).map(([value, label]) => ({ value, title: label }));

  const serialItems = [
    { value: "", title: "指定なし" },
    { value: "running", title: "連載中" },
    { value: "completed", title: "完結" },
  ];

  const charItems = [
    { value: "", title: "指定なし" },
    { value: "-10000", title: "〜1万字" },
    { value: "10000-30000", title: "1万〜3万字" },
    { value: "30000-50000", title: "3万〜5万字" },
    { value: "50000-100000", title: "5万〜10万字" },
    { value: "100000-200000", title: "10万〜20万字" },
    { value: "200000-300000", title: "20万〜30万字" },
    { value: "300000-500000", title: "30万〜50万字" },
    { value: "500000-1000000", title: "50万〜100万字" },
    { value: "1000000-", title: "100万字〜" },
  ];

  return (
    <Sheet
      title={scope === "library" ? "ライブラリを検索" : "検索"}
      open={formOpen()}
      onClose={() => formOpen.set(false)}
      footer={<Button label="検索する" icon="magnifyingGlass" onPress={() => run(true)} />}
    >
      {scope === "site" ? (
        <Tabs
          label="検索するサイト"
          value={source()}
          onChange={({ value }) => switchSource(value)}
          options={[
            { value: "narou", label: "なろう" },
            { value: "kakuyomu", label: "カクヨム" },
            { value: "nocturne", label: "ノクターン" },
            { value: "hameln", label: "ハーメルン" },
          ]}
        />
      ) : null}
      <Scroll style={shrink}>
        <Inset>
          <Field
            label="検索キーワード"
            value={word()}
            onChange={({ value }) => word.set(value)}
            placeholder={
              scope === "library" ? "タイトル、作者名、あらすじ" : "タイトル、作者名など"
            }
            search
            onSubmit={() => run(true)}
          />
          {scope === "site" && source() !== "kakuyomu" && source() !== "hameln" ? (
            <CheckGroup label="検索対象">
              <CheckRow
                label="タイトル"
                checked={title()}
                onChange={({ checked }) => title.set(checked)}
              />
              <CheckRow
                label="あらすじ"
                checked={ex()}
                onChange={({ checked }) => ex.set(checked)}
              />
              <CheckRow
                label="キーワード"
                checked={keyword()}
                onChange={({ checked }) => keyword.set(checked)}
              />
              <CheckRow
                label="作者名"
                checked={wname()}
                onChange={({ checked }) => wname.set(checked)}
              />
            </CheckGroup>
          ) : null}
          {scope === "site" && source() === "hameln" ? (
            <Txt kind="small" tone="muted">
              ハーメルンはキーワード検索のみ対応しています。ジャンル（原作カテゴリ）と文字数での絞り込みはできません。
            </Txt>
          ) : null}
          {scope === "site" && source() !== "hameln" ? (
            <>
              {source() !== "nocturne" ? (
                <>
                  <Button
                    label={
                      genreIds().length === 0
                        ? "ジャンル（複数選択可）"
                        : `ジャンル（${genreIds().length}件選択中）`
                    }
                    variant="secondary"
                    onPress={() => genreOpen.set(!genreOpen())}
                  />
                  <Disclosure open={genreOpen()}>
                    <CheckGroup label="ジャンル">
                      <Each of={data.GENRES[source()]} key={(g) => g.id}>
                        {(g) => (
                          <CheckRow
                            label={g().name}
                            checked={genreIds().includes(g().id)}
                            onChange={({ checked }) => toggleGenre(g().id, checked)}
                          />
                        )}
                      </Each>
                      {genreIds().length > 0 ? (
                        <Button
                          label="ジャンルの選択をすべて解除"
                          variant="secondary"
                          onPress={() => genreIds.set([])}
                        />
                      ) : null}
                    </CheckGroup>
                  </Disclosure>
                </>
              ) : null}
              <SelectField
                label="文字数"
                value={charRange()}
                onChange={({ value }) => charRange.set(value)}
                items={charItems}
              />
              <Field
                label="文字数の下限（字）"
                value={charMin()}
                onChange={({ value }) => {
                  charMin.set(value);
                  if (value !== "") charRange.set("");
                }}
                placeholder="自由入力。例：50000"
              />
              <Field
                label="文字数の上限（字）"
                value={charMax()}
                onChange={({ value }) => {
                  charMax.set(value);
                  if (value !== "") charRange.set("");
                }}
                placeholder="自由入力。例：200000"
              />
              {source() !== "kakuyomu" ? (
                <>
                  <SelectField
                    label="作品の種類"
                    value={novelType()}
                    onChange={({ value }) => novelType.set(value)}
                    items={typeItems()}
                  />
                  <SelectField
                    label="並び順"
                    value={order()}
                    onChange={({ value }) => order.set(value)}
                    items={orderItems()}
                  />
                  <Field
                    label="除外キーワード"
                    value={notword()}
                    onChange={({ value }) => notword.set(value)}
                    placeholder="スペース区切りで入力"
                  />
                </>
              ) : (
                <>
                  <SelectField
                    label="連載状況"
                    value={serialStatus()}
                    onChange={({ value }) => serialStatus.set(value)}
                    items={serialItems}
                  />
                </>
              )}
            </>
          ) : null}
        </Inset>
      </Scroll>
    </Sheet>
  );
}

export function SearchResults(props: { search: Search; place: Place }) {
  const { word, items, allCount, loading, error, run, close, formOpen } = props.search;
  const works = computed(() => data.uniqueWorks(items()));
  return (
    <View style={flex1}>
      <TitleBar title={word() ? `「${word()}」の検索結果` : "検索結果"}>
        <IconButton
          icon="slidersHorizontal"
          label="検索条件を変更"
          onPress={() => formOpen.set(true)}
        />
        <IconButton icon="x" label="検索を閉じる" onPress={close} />
      </TitleBar>
      <If when={error() !== null}>
        <EmptyState
          icon="warningCircle"
          title={error()?.title ?? ""}
          description={error()?.message}
          action={<Button label="再試行" variant="secondary" onPress={() => run(true)} />}
        />
      </If>
      <If when={loading() && items().length === 0}>
        <View style={middle}>
          <Loading />
        </View>
      </If>
      <If when={error() === null && !loading() && items().length === 0}>
        <EmptyState
          icon="magnifyingGlass"
          title="作品が見つかりませんでした"
          description="検索条件を変えてみてください。"
        />
      </If>
      <If when={error() === null && items().length > 0}>
        <Entries
          above="tabs"
          each={works()}
          keyOf={(n) => `${n.source}:${n.workId}`}
          header={<SectionHeader title={`${allCount()}件`} />}
          footer={
            items().length < allCount() ? (
              <Inset>
                <View style={centered}>
                  <Button
                    label={loading() ? "読み込み中…" : "もっと見る"}
                    variant="secondary"
                    onPress={() => run(false)}
                    disabled={loading()}
                  />
                </View>
              </Inset>
            ) : null
          }
        >
          {(n) => <NovelTile novel={n()} place={props.place} rich />}
        </Entries>
      </If>
    </View>
  );
}
