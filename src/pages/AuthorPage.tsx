import { computed, openUrl, signal } from "nsh";
import {
  Button,
  EmptyState,
  Entries,
  Entry,
  EntryTitle,
  flex1,
  Inset,
  Loading,
  middle,
  Notice,
  PageScroll,
  SectionHeader,
  SiteTabs,
  space,
  toast,
  Txt,
  View,
  type Layout,
} from "novelty-ui";
import * as data from "../data";
import { AppPage } from "../components/AppPage";
import { NovelTile } from "../components/NovelTile";
import { blogBy, blogPostBy, bookmarksBy, settings, worksBy } from "../store";

type Tab = "works" | "blog" | "bookmarks";

const stack = { gap: space.md } satisfies Layout;

/** A Narou writer: their works, activity reports and bookmarks. */
export function AuthorPage(props: { userId: number }) {
  const tab = signal<Tab>("works");
  const openKey = signal<string | null>(null);

  const works = computed(async () => {
    if (settings().isOfflineMode) throw new Error("オフライン");
    return await worksBy(props.userId);
  });
  const blog = computed(async () => {
    if (tab() !== "blog") return undefined;
    if (settings().isOfflineMode) throw new Error("オフライン");
    return await blogBy(props.userId);
  });
  const post = computed(async () => {
    const key = openKey();
    if (key === null) return undefined;
    if (settings().isOfflineMode) throw new Error("オフライン");
    return await blogPostBy(props.userId, key);
  });
  const bookmarks = computed(async () => {
    if (tab() !== "bookmarks") return undefined;
    if (settings().isOfflineMode) throw new Error("オフライン");
    return await bookmarksBy(props.userId);
  });

  const title = () => {
    const list = works();
    if (list && list.length > 0 && list[0].writer) return list[0].writer as string;
    return "作者の作品";
  };

  const errorOf = (error: unknown, fallback: string) =>
    error ? data.toAppError(error, fallback) : null;
  const worksError = () => errorOf(works.error(), "作者の作品を読み込めませんでした");
  const blogError = () => errorOf(blog.error(), "活動報告を読み込めませんでした");
  const postError = () => errorOf(post.error(), "活動報告を読み込めませんでした");
  const bookmarksError = () => errorOf(bookmarks.error(), "ブックマークを読み込めませんでした");

  const launch = (url: string) => {
    openUrl(url).catch(() => toast("リンクを開けませんでした", "error"));
  };
  const blogUrl = `https://mypage.syosetu.com/mypageblog/list/userid/${props.userId}/`;
  const bookmarksUrl = `https://mypage.syosetu.com/mypagefavnovel/list/userid/${props.userId}/`;

  const failed = (error: ReturnType<typeof worksError>, retry: () => void, url?: string) => (
    <EmptyState
      icon="warningCircle"
      title={error?.title ?? "エラーが発生しました"}
      description={error?.message ?? ""}
      action={
        <View style={stack}>
          <Button label="再試行" variant="secondary" onPress={retry} />
          <If when={url !== undefined}>
            <Button label="ブラウザで開く" variant="secondary" onPress={() => launch(url ?? "")} />
          </If>
        </View>
      }
    />
  );

  return (
    <AppPage title={title()}>
      <View style={flex1}>
        <SiteTabs
          label="作者のページ"
          value={tab()}
          onChange={({ value }) => {
            tab.set(value);
            openKey.set(null);
          }}
          options={[
            { value: "works", label: "作品" },
            { value: "blog", label: "活動報告" },
            { value: "bookmarks", label: "ブックマーク" },
          ]}
        />
        <If when={tab() === "works"}>
          <If when={works() === undefined && works.loading()}>
            <View style={middle}>
              <Loading />
            </View>
          </If>
          <If when={worksError() !== null}>{failed(worksError(), () => works.refetch())}</If>
          <If when={works() !== undefined && !worksError() && (works()?.length ?? 0) === 0}>
            <EmptyState icon="magnifyingGlass" title="作品が見つかりませんでした" />
          </If>
          <If when={(works()?.length ?? 0) > 0}>
            <Entries
              above="tabs"
              each={works() ?? []}
              keyOf={(n) => `${n.source}:${n.workId}`}
              header={<SectionHeader title={`${works()?.length ?? 0}作品`} />}
            >
              {/* They are all by the one the page is named after. */}
              {(n) => <NovelTile novel={n()} place="author" about="" rich />}
            </Entries>
          </If>
        </If>
        <If when={tab() === "blog" && openKey() === null}>
          <If when={blog() === undefined && blog.loading()}>
            <View style={middle}>
              <Loading />
            </View>
          </If>
          <If when={blogError() !== null}>{failed(blogError(), () => blog.refetch(), blogUrl)}</If>
          <If when={blog() !== undefined && !blogError() && (blog()?.entries.length ?? 0) === 0}>
            <EmptyState
              icon="magnifyingGlass"
              title="活動報告はありません"
              action={
                <Button
                  label="ブラウザで開く"
                  variant="secondary"
                  onPress={() => launch(blogUrl)}
                />
              }
            />
          </If>
          <If when={(blog()?.entries.length ?? 0) > 0}>
            <Entries
              above="tabs"
              each={blog()?.entries ?? []}
              keyOf={(entry) => entry.key}
              header={<SectionHeader title={`${blog()?.entries.length ?? 0}件`} />}
              footer={
                blog()?.truncated || blog()?.moreUnchecked ? (
                  <Inset>
                    <View style={stack}>
                      <Notice
                        text={
                          blog()?.moreUnchecked
                            ? "51ページ目以降を確認できませんでした。ブラウザでは続きを確認できます。"
                            : "一部のみ表示しています。続きはブラウザで見られます。"
                        }
                      />
                      <Button
                        label="ブラウザで続きを見る"
                        variant="secondary"
                        onPress={() => launch(blogUrl)}
                      />
                    </View>
                  </Inset>
                ) : null
              }
            >
              {(entry) => (
                <Entry
                  title={entry().title}
                  label={[entry().date, entry().title].filter((part) => part).join("。")}
                  note={entry().date}
                  onPress={() => openKey.set(entry().key)}
                >
                  <EntryTitle lines={2}>{entry().title}</EntryTitle>
                  <If when={entry().excerpt !== undefined && entry().excerpt !== null}>
                    <Txt kind="small" tone="muted" lines={3}>
                      {entry().excerpt ?? ""}
                    </Txt>
                  </If>
                </Entry>
              )}
            </Entries>
          </If>
        </If>
        <If when={tab() === "blog" && openKey() !== null}>
          <If when={post() === undefined && post.loading()}>
            <View style={middle}>
              <Loading />
            </View>
          </If>
          <If when={postError() !== null}>{failed(postError(), () => post.refetch(), blogUrl)}</If>
          <If when={post() !== undefined && !postError()}>
            <PageScroll above="tabs">
              <Inset>
                <View style={stack}>
                  <Button
                    label="一覧に戻る"
                    variant="secondary"
                    onPress={() => openKey.set(null)}
                  />
                  <Txt kind="headline">{post()?.title ?? ""}</Txt>
                  <Txt kind="small" tone="muted">
                    {post()?.date ?? ""}
                  </Txt>
                  <Txt>{post()?.body ?? ""}</Txt>
                </View>
              </Inset>
            </PageScroll>
          </If>
        </If>
        <If when={tab() === "bookmarks"}>
          <If when={bookmarks() === undefined && bookmarks.loading()}>
            <View style={middle}>
              <Loading />
            </View>
          </If>
          <If when={bookmarksError() !== null}>
            {failed(bookmarksError(), () => bookmarks.refetch(), bookmarksUrl)}
          </If>
          <If
            when={
              bookmarks() !== undefined &&
              !bookmarksError() &&
              (bookmarks()?.novels.length ?? 0) === 0
            }
          >
            <EmptyState
              icon="magnifyingGlass"
              title="ブックマークはありません"
              action={
                <Button
                  label="ブラウザで開く"
                  variant="secondary"
                  onPress={() => launch(bookmarksUrl)}
                />
              }
            />
          </If>
          <If when={(bookmarks()?.novels.length ?? 0) > 0}>
            <Entries
              above="tabs"
              each={bookmarks()?.novels ?? []}
              keyOf={(n) => `${n.source}:${n.workId}`}
              header={<SectionHeader title={`${bookmarks()?.novels.length ?? 0}作品`} />}
              footer={
                bookmarks()?.truncated || bookmarks()?.moreUnchecked ? (
                  <Inset>
                    <View style={stack}>
                      <Notice
                        text={
                          bookmarks()?.moreUnchecked
                            ? "51ページ目以降を確認できませんでした。ブラウザでは続きを確認できます。"
                            : "一部のみ表示しています。続きはブラウザで見られます。"
                        }
                      />
                      <Button
                        label="ブラウザで続きを見る"
                        variant="secondary"
                        onPress={() => launch(bookmarksUrl)}
                      />
                    </View>
                  </Inset>
                ) : null
              }
            >
              {(n) => <NovelTile novel={n()} place="author" rich />}
            </Entries>
          </If>
        </If>
      </View>
    </AppPage>
  );
}
