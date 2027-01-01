import { Clipboard, computed, reduceMotion, signal, untracked, type ListRef } from "nsh";
import {
  tagChip,
  band,
  BarAction,
  Button,
  divider,
  confirmAction,
  duration,
  EmptyState,
  Entries,
  Entry,
  IconButton,
  Inset,
  type Layout,
  Loading,
  Notice,
  paper,
  ReadButton,
  row,
  SectionHeader,
  SelectField,
  siteColor,
  showError,
  space,
  toast,
  Txt,
  View,
} from "novelty-ui";
import * as data from "../data";
import { AppPage } from "../components/AppPage";
import { SavingState } from "../components/SavingState";
import {
  addToLibrary,
  contentsUpTo,
  episodeKey,
  forgetEpisode,
  knowWork,
  libraryFolders,
  libraryWorks,
  moveWorksToFolder,
  leaveAt,
  leftHalfway,
  moreContents,
  nav,
  nextPlace,
  refreshWork,
  removeFromLibrary,
  saveEpisode,
  saveWork,
  savingOf,
  settings,
  stopSaving,
  titleKey,
  workOf,
  type Place,
} from "../store";

/** So many rows down, the place read to is not in sight from the top of the contents. */
const FAR = 10;

const styles = {
  actions: { ...row, gap: space.sm } satisfies Layout,
  start: { alignItems: "flex-start" } satisfies Layout,
  end: { alignItems: "flex-end" } satisfies Layout,
  middle: { alignItems: "center" } satisfies Layout,
  group: { gap: space.xs } satisfies Layout,
  read: { gap: space.sm } satisfies Layout,
};

const episodeTone = (next: boolean, passed: boolean): "accent" | "muted" | "default" => {
  if (next) return "accent";
  return passed ? "muted" : "default";
};

function EpisodeEntry(props: {
  episode: data.EpisodeMeta;
  rowKey: string;
  /** Before the one to read on from. */
  passed: boolean;
  next: boolean;
  /** Its text is on its way to be saved. */
  saving: boolean;
  /** It cannot be saved now. */
  offline: boolean;
  onDownload: () => void;
  onRemove: () => void;
  onRead: () => void;
}) {
  const saved = () => props.episode.isDownloaded === true;
  const title = () => data.episodeTitle(props.episode.index, props.episode.subtitle);
  return (
    <View testID={props.rowKey} style={paper()}>
      <Entry
        title={title()}
        label={`${title()}${props.next ? "、続きから" : ""}${saved() ? "、保存済み" : ""}`}
        note={props.next ? "続きから" : undefined}
        menu={[
          saved()
            ? { label: "保存済みの本文を削除", destructive: true, onSelect: props.onRemove }
            : { label: "保存", onSelect: props.onDownload },
          { label: "読む", onSelect: props.onRead },
        ]}
        action={
          saved() ? undefined : (
            <IconButton
              icon="downloadSimple"
              label={`${title()}を保存`}
              quiet
              disabled={props.saving || props.offline}
              onPress={props.onDownload}
            />
          )
        }
        onPress={props.onRead}
      >
        <Txt tone={episodeTone(props.next, props.passed)} strong={!props.passed} lines={2}>
          {`${props.next ? "● " : ""}${title()}`}
        </Txt>
      </Entry>
    </View>
  );
}

export function DetailPage(props: {
  source: data.Source;
  workId: string;
  title: string;
  place: Place;
}) {
  const storyExpanded = signal(false);
  const offline = () => settings().isOfflineMode;
  // No entrance motion: sliding in from the bottom right with opacity left
  // the page below showing through as a ghost.

  const refresh = computed(async () => {
    const work = { source: props.source, workId: props.workId };
    if (untracked(offline)) return null;
    try {
      await refreshWork(work);
      return null;
    } catch (e) {
      return data.toAppError(e, "最新の作品情報を読み込めませんでした");
    }
  });
  /** The reader covers this page: what changes meanwhile is shown once, on the way back. */
  const covered = computed(() => nav.routes().at(-1)?.name === "reader");
  /** Again on the way back: an episode ahead may have been saved after the reader told of it. */
  const known = computed(async () => {
    if (!covered()) await knowWork(props);
  });
  let shown: data.Work | undefined;
  const detail = computed(() => {
    if (!covered() || !shown) shown = workOf(props);
    return shown;
  });

  const loadMoreEpisodes = async () => {
    if (untracked(offline)) return;
    try {
      await moreContents(props);
    } catch (e) {
      await showError(data.toAppError(e, "目次の続きを読み込めませんでした"));
    }
  };

  let list: ListRef | undefined;
  /** The contents up to the place read to are on their way. */
  const arriving = signal(false);
  const rowOf = (episode: number) => episodes().findIndex((e) => e.index === episode);
  /** From the head of the contents to where the user stopped, however far that is. */
  const goToPlace = async () => {
    const episode = place()?.episode ?? 1;
    if (rowOf(episode) < 0) {
      arriving.set(true);
      try {
        await contentsUpTo(props, episode);
      } catch (e) {
        await showError(data.toAppError(e, "目次の続きを読み込めませんでした"));
      } finally {
        arriving.set(false);
      }
    }
    const index = rowOf(episode);
    if (index < 0) return;
    // The rows of the last stretch alone: more pass by faster than they are drawn.
    list?.scrollToIndex({ index: Math.max(0, index - FAR), viewPosition: 0.3, animated: false });
    requestAnimationFrame(() =>
      list?.scrollToIndex({ index, viewPosition: 0.3, animated: !reduceMotion() }),
    );
  };

  const toggleLibrary = async () => {
    const d = detail();
    const work = novel();
    if (!d || !work) return;
    if (!d.inLibrary) {
      try {
        await addToLibrary(work);
        toast("ライブラリに追加しました");
      } catch (e) {
        await showError(data.toAppError(e, "ライブラリに追加できませんでした"));
      }
      return;
    }
    const ok = await confirmAction({
      title: "ライブラリから削除",
      description: `「${work.title ?? "タイトルなし"}」をライブラリから削除します。保存済みの本文は残ります。`,
      confirmLabel: "削除",
      destructive: true,
    });
    if (!ok) return;
    try {
      await removeFromLibrary(props, false);
      toast("ライブラリから削除しました");
    } catch (e) {
      await showError(data.toAppError(e, "ライブラリから削除できませんでした"));
    }
  };

  const saveAll = async () => {
    const work = novel();
    if (!work) return;
    if (untracked(offline)) {
      toast("オフラインモード中は保存できません", "error");
      return;
    }
    try {
      if (!(await saveWork(props))) return;
      const short = savingOf(props)?.error;
      if (short) await showError({ title: "保存できなかった話があります", message: short });
      if (!workOf(props)?.inLibrary) {
        const add = await confirmAction({
          title: "ライブラリに追加しますか？",
          description: `「${work.title ?? work.workId}」をライブラリに追加しておくと、すぐに開けます。`,
          confirmLabel: "追加",
        });
        if (add) await addToLibrary(work);
      }
    } catch (e) {
      await showError(data.toAppError(e, "保存できませんでした"));
    }
  };

  /** The episodes that are being saved one by one. */
  const savingOnes = signal<ReadonlySet<number>>(new Set());
  const saveOne = async (episode: number) => {
    if (untracked(offline)) {
      toast("オフラインモード中は保存できません", "error");
      return;
    }
    savingOnes.update((old) => new Set([...old, episode]));
    try {
      await saveEpisode(props, episode);
    } catch (e) {
      await showError(data.toAppError(e, "この話を保存できませんでした"));
    } finally {
      savingOnes.update((old) => new Set([...old].filter((it) => it !== episode)));
    }
  };

  const removeOne = async (episode: number) => {
    // Deleting what is saved here needs no site, offline or not.

    try {
      await forgetEpisode(props, episode);
    } catch (e) {
      await showError(data.toAppError(e, "削除できませんでした"));
    }
  };

  const copyInfo = () => {
    const n = novel();
    if (!n) return;
    const url = data.buildWorkUrl(n.source, n.workId, n.siteUrl);
    Clipboard.writeText(`${n.title ?? ""}\n${url}`)
      .then(() => toast("コピーしました"))
      .catch((e) => {
        void showError(data.toAppError(e, "コピーできませんでした"));
      });
  };

  const novel = () => detail()?.novel ?? null;
  const title = () => novel()?.title ?? props.title;
  const isShort = () => novel()?.novelType === 2;
  const totalEpisodes = () => novel()?.generalAllNo ?? 0;
  const episodes = () => detail()?.episodes ?? [];
  /** The first episode the contents lack; the start of them comes by itself. */
  const missing = () => (episodes().length === 0 && refreshPending() ? null : detail()?.missing);
  /** Where the user stopped; unset when nothing is read. */
  const place = computed(() => {
    nav.routes(); // Coming back from the reader, the place is another.
    const last = detail()?.lastReadEpisode;
    return last
      ? nextPlace(
          props,
          last,
          totalEpisodes(),
          episodes().map((e) => e.index),
        )
      : null;
  });
  const unread = () => {
    const d = detail();
    return d?.novel
      ? data.unreadCount(
          d.novel,
          d.lastReadEpisode,
          d.episodes.map((e) => e.index),
        )
      : 0;
  };
  /** The place read to is out of sight from the head of the contents. */
  const placeIsFar = () => {
    const index = rowOf(place()?.episode ?? 1);
    return place() !== null && (index < 0 || index >= FAR);
  };
  const isNext = (e: data.EpisodeMeta) => e.index === place()?.episode;
  const scrolled = signal(0);
  const progress = () => savingOf(props);
  const saving = () => progress() !== undefined && !progress()?.error;
  const refreshPending = () => refresh() === undefined && refresh.loading();
  const refreshError = () => refresh() ?? null;
  const detailError = () =>
    known.error() ? data.toAppError(known.error(), "作品情報を読み込めませんでした") : null;

  const read = (episode: number, place?: Place) =>
    nav.push({
      name: "reader",
      source: props.source,
      workId: props.workId,
      episode,
      place,
    });

  const notices = () => {
    const isPrivate = detail()?.novel?.isPrivate === true;
    if (!isPrivate && !refreshError()) return null;
    return (
      <View>
        {isPrivate ? (
          <Notice text="この作品は非公開になったか、削除されています。保存済みの情報を表示しています。" />
        ) : null}
        {refreshError() ? (
          <Notice
            text={
              novel() !== null
                ? "最新の作品情報を読み込めませんでした。保存済みの情報を表示しています。"
                : (refreshError()?.message ?? "")
            }
            onRetry={() => refresh.refetch()}
          />
        ) : null}
      </View>
    );
  };

  const byline = () => {
    const n = novel();
    if (!n) return null;
    return (
      <View style={styles.group}>
        {n.userId !== null && n.userId !== undefined ? (
          <View style={styles.start}>
            <Button
              label={n.writer ?? "作者"}
              variant="text"
              flush="start"
              onPress={() => nav.push({ name: "author", userId: n.userId as number })}
            />
          </View>
        ) : (
          <Txt tone="muted">{n.writer ?? ""}</Txt>
        )}
        <Txt kind="small" tone="muted">
          {[
            data.SOURCE_LABELS[n.source],
            data.statusLabel(n),
            isShort() ? "" : `全${totalEpisodes()}話`,
            data.genreName(n.source, n.genreId),
            data.metaText(n),
            data.charsLabel(n),
            refreshPending() ? "更新中…" : "",
          ]
            .filter((part) => part && part !== "不明")
            .join("　")}
        </Txt>
      </View>
    );
  };

  /** A short story that was read is read again from its start; one left on the way is read on. */
  const again = computed(() => {
    nav.routes();
    return isShort() && place() !== null && !leftHalfway(props);
  });
  const readLabel = () => {
    if (again()) return "もう一度読む";
    return place() ? "続きから読む" : "はじめから読む";
  };
  const readOn = () => {
    if (again()) leaveAt(props, 1, 0);
    read(isShort() ? 1 : (place()?.episode ?? 1), props.place);
  };
  /** The first episode not read, by the contents there are: numbers may skip. */
  const firstUnread = () => {
    const last = detail()?.lastReadEpisode;
    if (last === null || last === undefined) return episodes()[0]?.index ?? null;
    return episodes().find((e) => e.index > last)?.index ?? null;
  };
  const nextTitle = () => {
    const index = place()?.episode ?? 1;
    return data.episodeTitle(index, episodes().find((e) => e.index === index)?.subtitle);
  };

  const body = () => {
    const d = detail();
    const n = novel();
    if (!n) return null;
    return (
      <Inset gap="lg">
        <View style={styles.read}>
          <ReadButton
            label={readLabel()}
            episode={isShort() ? undefined : nextTitle()}
            onPress={readOn}
          />
          <If
            when={!isShort() && firstUnread() !== null && firstUnread() !== (place()?.episode ?? 1)}
          >
            <Button
              label={`第${firstUnread()}話から読む`}
              variant="secondary"
              onPress={() => read(firstUnread() ?? 1, props.place)}
            />
          </If>
          <View style={styles.actions}>
            {/* The one of more use is at the right, as in a dialog. */}
            <BarAction
              label={saving() ? "保存を停止" : "すべて保存"}
              icon={saving() ? "x" : "downloadSimple"}
              disabled={offline() && !saving()}
              onPress={() => {
                if (saving()) {
                  stopSaving(props);
                  toast("保存を停止しました。保存済みの話は残ります。");
                } else {
                  void saveAll();
                }
              }}
            />
            <BarAction
              label={d?.inLibrary === true ? "追加済み" : "ライブラリに追加"}
              icon={d?.inLibrary === true ? "heartFill" : "heart"}
              onPress={() => {
                void toggleLibrary();
              }}
            />
          </View>
        </View>
        {d?.inLibrary === true ? (
          <SelectField
            label="フォルダ"
            value={String(
              libraryWorks().find((n) => n.source === props.source && n.workId === props.workId)
                ?.folderId ?? "",
            )}
            onChange={({ value }) => {
              const folder = libraryFolders().find((f) => String(f.id) === value);
              void (async () => {
                try {
                  await moveWorksToFolder([props], folder ? folder.id : null);
                  toast(
                    folder ? `フォルダ「${folder.name}」へ移動しました` : "フォルダから外しました",
                  );
                } catch (e) {
                  await showError(data.toAppError(e, "フォルダへ移動できませんでした"));
                }
              })();
            }}
            items={[
              { value: "", title: "未分類" },
              ...libraryFolders().map((f) => ({ value: String(f.id), title: f.name })),
            ]}
          />
        ) : null}
        {offline() ? (
          <Txt kind="small" tone="muted">
            オフラインモード中は保存できません
          </Txt>
        ) : null}
        {progress() ? <SavingState of={progress()} /> : null}
        {n.story ? (
          <View style={styles.group}>
            <Txt kind="title">あらすじ</Txt>
            <Txt lines={isShort() || storyExpanded() ? undefined : 5}>{n.story}</Txt>
            {!isShort() ? (
              <View style={styles.end}>
                <Button
                  label={storyExpanded() ? "閉じる" : "続きを読む"}
                  variant="text"
                  flush="end"
                  onPress={() => storyExpanded.set(!storyExpanded())}
                />
              </View>
            ) : null}
          </View>
        ) : null}
        {n.keyword ? (
          <View style={styles.group}>
            <View style={divider()} />
            <Txt kind="title">タグ</Txt>
            <View style={{ flexDirection: "row", flexWrap: "wrap", gap: space.sm }}>
              <Each of={data.tagsOf(n.keyword)} key={(k) => k}>
                {(k) => (
                  <View style={tagChip()}>
                    <Txt kind="small" tone="muted">
                      {k()}
                    </Txt>
                  </View>
                )}
              </Each>
            </View>
          </View>
        ) : null}
      </Inset>
    );
  };

  /** Made anew for each header that shows it: one element is in one place only. */
  const headerRight = () => <IconButton icon="copy" label="作品情報をコピー" onPress={copyInfo} />;

  const ready = () => detailError() === null && novel() !== null;
  const initialLoading = () =>
    detailError() === null && !ready() && (known.loading() || refreshPending());

  return (
    <AppPage
      title={title()}
      // The page starts with its title; the bar repeats it once that is out of sight.
      headerTitle={
        <View
          accessibilityElementsHidden={scrolled() < 96}
          style={{
            opacity: scrolled() < 96 ? 0 : 1,
            transitionProperty: "opacity",
            transitionDuration: duration.fast,
          }}
        >
          <Txt kind="title" lines={1}>
            {title()}
          </Txt>
        </View>
      }
      headerRight={headerRight()}
    >
      <If when={detailError() !== null}>
        <EmptyState
          icon="warningCircle"
          title={detailError()?.title ?? "エラーが発生しました"}
          description={detailError()?.message ?? ""}
          action={
            <View style={{ ...row, gap: space.sm, flexWrap: "wrap", justifyContent: "center" }}>
              <Button label="再試行" variant="secondary" onPress={() => known.refetch()} />
              {props.source === "hameln" ? (
                <Button
                  label="アプリ内でハーメルンを開く"
                  onPress={() =>
                    nav.push({
                      name: "hameln-web",
                      url: `https://syosetu.org/?mode=ss_detail&nid=${props.workId}`,
                    })
                  }
                />
              ) : null}
            </View>
          }
        />
      </If>
      <If when={detailError() === null && !ready() && !initialLoading()}>
        <EmptyState
          icon="warningCircle"
          title={refreshError()?.title ?? "作品が見つかりませんでした"}
          description={
            refreshError()?.message ?? "作品が削除されたか、非公開になった可能性があります。"
          }
          action={
            refreshError() ? (
              <View style={{ ...row, gap: space.sm, flexWrap: "wrap", justifyContent: "center" }}>
                <Button label="再試行" variant="secondary" onPress={() => refresh.refetch()} />
                {props.source === "hameln" ? (
                  <Button
                    label="アプリ内でハーメルンを開く"
                    onPress={() =>
                      nav.push({
                        name: "hameln-web",
                        url: `https://syosetu.org/?mode=ss_detail&nid=${props.workId}`,
                      })
                    }
                  />
                ) : null}
              </View>
            ) : undefined
          }
        />
      </If>
      <If when={ready() || initialLoading()}>
        <Entries
          above="edge"
          each={isShort() ? [] : episodes()}
          keyOf={(e) => `${e.index}`}
          ref={(it: ListRef) => {
            list = it;
          }}
          onScroll={(e) => scrolled.set(e.offset.y)}
          header={
            <View>
              <View style={band(siteColor(props.source))} />
              <Inset gap="xs">
                {/* There from the first frame, before the page has loaded: the title lands here. */}
                <View testID={titleKey(props, props.place)}>
                  <Txt kind="headline" lines={5}>
                    {title()}
                  </Txt>
                </View>
                <View>{byline()}</View>
              </Inset>
              <View style={divider()} />
              <View>
                {notices()}
                {body()}
              </View>
              {initialLoading() ? <Loading /> : null}
              {ready() && !isShort() ? (
                <View>
                  <SectionHeader title="目次">
                    <If when={unread() === null}>
                      <Txt kind="small" tone="muted">
                        未読数は不明です
                      </Txt>
                    </If>
                    <If when={(unread() ?? 0) > 0}>
                      <Txt kind="small" tone="accent" strong>
                        {`未読 ${unread()}話`}
                      </Txt>
                    </If>
                    {placeIsFar() ? (
                      <Button
                        label={arriving() ? "読み込み中…" : "続きの話へ"}
                        variant="text"
                        flush="end"
                        disabled={arriving()}
                        onPress={() => {
                          void goToPlace();
                        }}
                      />
                    ) : null}
                  </SectionHeader>
                </View>
              ) : null}
            </View>
          }
          footer={
            missing() ? (
              <Inset>
                <View style={styles.middle}>
                  <Button
                    label="続きの目次を表示"
                    variant="secondary"
                    onPress={() => {
                      void loadMoreEpisodes();
                    }}
                  />
                </View>
              </Inset>
            ) : null
          }
        >
          {(e) => (
            <View>
              <EpisodeEntry
                episode={e()}
                rowKey={episodeKey(props, e().index)}
                passed={e().index < (place()?.episode ?? 1)}
                next={isNext(e())}
                saving={savingOnes().has(e().index)}
                offline={offline()}
                onDownload={() => {
                  void saveOne(e().index);
                }}
                onRemove={() => {
                  void removeOne(e().index);
                }}
                onRead={() => read(e().index)}
              />
            </View>
          )}
        </Entries>
      </If>
    </AppPage>
  );
}
