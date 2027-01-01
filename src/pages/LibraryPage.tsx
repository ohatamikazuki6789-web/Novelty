import { cleanup, computed, effect, signal } from "nsh";
import {
  Button,
  confirmAction,
  Disclosure,
  EmptyState,
  Entries,
  Field,
  IconButton,
  Inset,
  type Layout,
  ListGroup,
  ListItem,
  row,
  screen,
  Scroll,
  Sheet,
  showError,
  SiteTabs,
  space,
  toast,
  Txt,
  View,
} from "novelty-ui";
import * as data from "../data";
import { FilterPanel } from "../components/FilterPanel";
import { NovelTile } from "../components/NovelTile";
import { createSearch, SearchForm, SearchResults } from "../components/Search";
import {
  createFolder,
  deleteFolder,
  libraryFolders,
  libraryWorks,
  moveWorksToFolder,
  refreshWork,
  removeFromLibrary,
  renameFolder,
  settings,
} from "../store";

const wrap = { ...row, flexWrap: "wrap", gap: space.sm } satisfies Layout;
/** One line of chips, however many folders there are: it scrolls sideways. */
const chipRow = { ...row, gap: space.sm } satisfies Layout;
const keyOf = (n: data.Novel) => `${n.source}:${n.workId}`;

async function confirmRemove(novel: data.Novel, deleteDownloads: boolean) {
  const title = novel.title ?? novel.workId;
  const ok = await confirmAction({
    title: "ライブラリから削除",
    description: deleteDownloads
      ? `「${title}」をライブラリから削除し、保存済みの本文も削除します。`
      : `「${title}」をライブラリから削除します。保存済みの本文は残ります。`,
    confirmLabel: "削除",
    destructive: deleteDownloads,
  });
  if (!ok) return;
  try {
    await removeFromLibrary(novel, deleteDownloads);
    toast("ライブラリから削除しました");
  } catch (e) {
    await showError(data.toAppError(e, "ライブラリから削除できませんでした"));
  }
}

async function move(
  works: data.Novel[],
  folderId: number | null,
  folderName?: string,
): Promise<boolean> {
  try {
    await moveWorksToFolder(works, folderId);
    toast(folderName ? `フォルダ「${folderName}」へ移動しました` : "フォルダから外しました");
    return true;
  } catch (e) {
    await showError(data.toAppError(e, "フォルダへ移動できませんでした"));
    return false;
  }
}

export function LibraryPage(props: { active: boolean; onOpenExplore?: () => void }) {
  const sourceFilter = signal<data.Source | "">("");
  const onlyOngoing = signal(false);
  const genreId = signal("");
  const filterOpen = signal(false);
  /** "" is every folder, "none" is unfiled, else a folder's id. */
  const folderFilter = signal("");
  const folderOpen = signal(false);
  const folderName = signal("");
  const editingFolder = signal<number | null>(null);
  const selecting = signal(false);
  const moveOpen = signal(false);
  const selected = signal<ReadonlySet<string>>(new Set());
  const search = createSearch(() => props.active, "library");
  // Fill in episode counts / update dates, a few at a time, without
  // hammering the sites. Every stale work is done, not only the first
  // twenty, and one added later is judged again when it appears.
  const refreshing = new Set<string>();
  const refreshedKeys = new Set<string>();
  /** Failures wait longer each time: a site turning us away is not asked again at once. */
  const failures = new Map<string, { count: number; until: number }>();
  /** The waits set for failures, so none outlives the page or a hand refresh. */
  const retryTimers = new Set<ReturnType<typeof setTimeout>>();
  const clearRetryTimers = () => {
    for (const timer of retryTimers) clearTimeout(timer);
    retryTimers.clear();
  };
  cleanup(clearRetryTimers);
  const refreshTick = signal(0);
  const bumpRefresh = () => refreshTick.set(refreshTick() + 1);
  /**
   * One chain for each site, shared by every batch: a batch that starts
   * while another is still going waits its turn for that site instead of
   * asking alongside it. Sites go in parallel with each other, no more.
   */
  const siteChains = new Map<string, Promise<void>>();
  const runRefresh = async (stale: data.Novel[]) => {
    // One at a time for each site, with a breath between: five at once
    // against one site is how a rate limit is earned.
    const bySite = new Map<string, data.Novel[]>();
    for (const n of stale) bySite.set(n.source, [...(bySite.get(n.source) ?? []), n]);
    await Promise.all(
      [...bySite.entries()].map(async ([source, works]) => {
        const run = async () => {
          for (const n of works) {
            try {
              await refreshWork(n);
              refreshedKeys.add(keyOf(n));
              failures.delete(keyOf(n));
            } catch {
              const count = (failures.get(keyOf(n))?.count ?? 0) + 1;
              const wait = Math.min(30 * 60_000, 30_000 * 2 ** (count - 1));
              failures.set(keyOf(n), { count, until: Date.now() + wait });
              const timer = setTimeout(() => {
                retryTimers.delete(timer);
                bumpRefresh();
              }, wait);
              retryTimers.add(timer);
            } finally {
              refreshing.delete(keyOf(n));
            }
            await new Promise((resolve) => {
              setTimeout(resolve, 400);
            });
          }
        };
        const chained = (siteChains.get(source) ?? Promise.resolve()).then(run, run);
        siteChains.set(source, chained);
        try {
          await chained;
        } finally {
          if (siteChains.get(source) === chained) siteChains.delete(source);
        }
      }),
    );
  };
  effect(() => {
    refreshTick();
    if (!props.active || settings().isOfflineMode) return;
    const now = Date.now();
    const stale = libraryWorks().filter(
      (n) =>
        n.source !== "hameln" &&
        (!n.novelUpdatedAt || !n.generalAllNo) &&
        !refreshing.has(keyOf(n)) &&
        !refreshedKeys.has(keyOf(n)) &&
        (failures.get(keyOf(n))?.until ?? 0) <= now,
    );
    if (stale.length === 0) return;
    for (const n of stale) refreshing.add(keyOf(n));
    void runRefresh(stale);
  });
  /** By hand: forget what was done and what failed, and ask again. */
  const refreshStale = () => {
    if (settings().isOfflineMode) {
      toast("オフラインモードでは更新できません");
      return;
    }
    refreshedKeys.clear();
    failures.clear();
    clearRetryTimers();
    bumpRefresh();
    toast("作品情報を更新しています");
  };

  /** The works of the site tab now open: folder counts are counted inside it. */
  const inTab = computed(() =>
    libraryWorks().filter((n) => sourceFilter() === "" || n.source === sourceFilter()),
  );
  const inFolder = (n: data.Novel, folder: string) => {
    if (folder === "") return true;
    if (folder === "none") return n.folderId === null || n.folderId === undefined;
    return n.folderId === Number(folder);
  };
  const countIn = (folder: string) => inTab().filter((n) => inFolder(n, folder)).length;

  const shown = computed(() => {
    const [source, genre, folder] = [sourceFilter(), genreId(), folderFilter()];
    return libraryWorks().filter(
      (n) =>
        (source === "" || n.source === source) &&
        (!onlyOngoing() || n.end === 1) &&
        (genre === "" || n.genreId === genre) &&
        inFolder(n, folder),
    );
  });

  const genres = computed(() => data.GENRES[sourceFilter() || "narou"]);

  /** What is chosen belongs to the tab and folder it was chosen in. */
  const clearSelection = () => {
    selected.set(new Set());
    moveOpen.set(false);
  };

  const setSource = (value: data.Source | "") => {
    sourceFilter.set(value);
    genreId.set("");
    clearSelection();
  };

  const setFolder = (value: string) => {
    folderFilter.set(value);
    clearSelection();
  };

  const submitFolder = async () => {
    const name = folderName().trim();
    if (name === "") return;
    try {
      if (editingFolder() !== null) {
        await renameFolder(editingFolder() as number, name);
        toast("フォルダの名前を変えました");
      } else {
        await createFolder(name);
        toast(`フォルダ「${name}」を作りました`);
      }
      folderName.set("");
      editingFolder.set(null);
    } catch (e) {
      await showError(data.toAppError(e, "フォルダを保存できませんでした"));
    }
  };

  const confirmDeleteFolder = async (folder: data.Folder) => {
    const ok = await confirmAction({
      title: "フォルダを削除",
      description: `フォルダ「${folder.name}」を削除します。中の作品はライブラリに残り、未分類に戻ります。`,
      confirmLabel: "削除",
      destructive: true,
    });
    if (!ok) return;
    try {
      await deleteFolder(folder.id);
      if (folderFilter() === String(folder.id)) setFolder("");
      if (editingFolder() === folder.id) {
        editingFolder.set(null);
        folderName.set("");
      }
      toast("フォルダを削除しました");
    } catch (e) {
      await showError(data.toAppError(e, "フォルダを削除できませんでした"));
    }
  };

  const toggleSelected = (novel: data.Novel) => {
    const next = new Set(selected());
    if (next.has(keyOf(novel))) next.delete(keyOf(novel));
    else next.add(keyOf(novel));
    selected.set(next);
  };
  const selectedWorks = () => shown().filter((n) => selected().has(keyOf(n)));
  const moveSelected = async (folderId: number | null, folderName?: string) => {
    if (selected().size === 0) return;
    // Only a move that happened clears the choice: a failed one can be retried.
    if (await move(selectedWorks(), folderId, folderName)) {
      clearSelection();
      selecting.set(false);
    }
  };

  const emptyDescription = () => {
    if (libraryWorks().length === 0) return "「見つける」で探した作品を追加できます。";
    if (folderFilter() !== "")
      return "このフォルダには、このサイトタブの作品がありません。フォルダやサイトタブを変えてみてください。";
    return "絞り込みの条件を変えてみてください。";
  };

  const folderChip = (value: string, label: string) => (
    <Button
      label={`${label} ${countIn(value)}`}
      variant={folderFilter() === value ? "primary" : "secondary"}
      onPress={() => setFolder(value)}
    />
  );

  const entry = (novel: data.Novel) => {
    const unread = () => data.unreadCount(novel);
    const unreadLabel = () => {
      const count = unread();
      if (count === null) return "未読 不明";
      return count > 0 ? `未読 ${count.toLocaleString()}話` : undefined;
    };
    const folders = libraryFolders();
    return (
      <NovelTile
        novel={novel}
        place="library"
        unread={unreadLabel()}
        done={unread() === 0 && (novel.lastEpisodeId ?? 0) > 0}
        meta={[data.serialLabel(novel), data.updatedLabel(novel)].filter(Boolean).join(" ・ ")}
        onPress={selecting() ? () => toggleSelected(novel) : undefined}
        menu={
          selecting()
            ? undefined
            : [
                ...folders
                  .filter((f) => f.id !== novel.folderId)
                  .map((f) => ({
                    label: `フォルダ「${f.name}」へ移動`,
                    onSelect: () => {
                      void move([novel], f.id, f.name);
                    },
                  })),
                ...(novel.folderId !== null && novel.folderId !== undefined
                  ? [
                      {
                        label: "フォルダから外す",
                        onSelect: () => {
                          void move([novel], null);
                        },
                      },
                    ]
                  : []),
                ...(folders.length === 0
                  ? [
                      {
                        label: "フォルダを作る",
                        onSelect: () => folderOpen.set(true),
                      },
                    ]
                  : []),
                {
                  label: "ライブラリから削除",
                  onSelect: () => {
                    void confirmRemove(novel, false);
                  },
                },
                {
                  label: "保存済みの本文も削除",
                  destructive: true,
                  onSelect: () => {
                    void confirmRemove(novel, true);
                  },
                },
              ]
        }
      >
        <If when={selecting()}>
          <Txt kind="small" tone={selected().has(keyOf(novel)) ? "accent" : "muted"} strong>
            {selected().has(keyOf(novel)) ? "選択中" : "タップで選択"}
          </Txt>
        </If>
      </NovelTile>
    );
  };

  return (
    <View style={screen()}>
      <SearchForm search={search} />
      <If when={search.shown()}>
        <SearchResults search={search} place="library" />
      </If>
      <If when={!search.shown()}>
        <View style={screen()}>
          <SiteTabs
            label="サイトで絞り込み"
            value={sourceFilter()}
            onChange={({ value }) => setSource(value)}
            options={[
              { value: "", label: "すべて" },
              { value: "narou", label: "なろう" },
              { value: "kakuyomu", label: "カクヨム" },
              { value: "nocturne", label: "ノクターン" },
              { value: "moonlight", label: "ムーンライト" },
              { value: "midnight", label: "ミッドナイト" },
            ]}
          >
            <IconButton icon="magnifyingGlass" label="検索" onPress={() => search.ask()} />
            <IconButton
              icon="folder"
              label="フォルダ"
              on={folderOpen() || folderFilter() !== ""}
              expanded={folderOpen()}
              onPress={() => folderOpen.set(!folderOpen())}
            />
            <IconButton
              icon="checkSquare"
              label="選択して移動"
              on={selecting()}
              onPress={() => {
                selecting.set(!selecting());
                selected.set(new Set());
              }}
            />
            <IconButton
              icon="slidersHorizontal"
              label="絞り込み"
              // Lit while the list is narrowed, open or not.
              on={filterOpen() || onlyOngoing() || genreId() !== ""}
              expanded={filterOpen()}
              onPress={() => filterOpen.set(!filterOpen())}
            />
          </SiteTabs>
          <Inset>
            <Scroll horizontal>
              <View style={chipRow}>
                {folderChip("", "すべて")}
                {libraryFolders().map((f) => folderChip(String(f.id), f.name))}
                {folderChip("none", "未分類")}
              </View>
            </Scroll>
            <View style={chipRow}>
              <Button label="作品情報を更新" variant="text" onPress={refreshStale} />
            </View>
            <If when={selecting()}>
              <View style={chipRow}>
                <Txt strong>{`${selected().size}件選択中`}</Txt>
                <Button
                  label="移動先を選ぶ"
                  variant="secondary"
                  disabled={selected().size === 0}
                  onPress={() => moveOpen.set(true)}
                />
                <Button
                  label="完了"
                  variant="text"
                  onPress={() => {
                    selecting.set(false);
                    clearSelection();
                  }}
                />
              </View>
            </If>
          </Inset>
          <Sheet
            title={`${selected().size}件の移動先`}
            open={moveOpen()}
            onClose={() => moveOpen.set(false)}
          >
            <Inset>
              <ListGroup title="フォルダ">
                {libraryFolders().map((f) => (
                  <ListItem
                    title={`「${f.name}」へ移動`}
                    onPress={() => {
                      void moveSelected(f.id, f.name);
                    }}
                  />
                ))}
                <ListItem
                  title="フォルダから外す"
                  onPress={() => {
                    void moveSelected(null);
                  }}
                />
              </ListGroup>
              <If when={libraryFolders().length === 0}>
                <Txt kind="small" tone="muted">
                  フォルダがまだありません。フォルダのボタンから作れます。
                </Txt>
              </If>
            </Inset>
          </Sheet>
          <Entries
            above="tabs"
            each={shown()}
            keyOf={(n) => `${n.source}:${n.workId}`}
            header={
              <View>
                <FilterPanel
                  open={filterOpen()}
                  onClose={() => filterOpen.set(false)}
                  onlyOngoing={onlyOngoing()}
                  genreId={genreId()}
                  genres={genres()}
                  onChange={(ongoing, genre) => {
                    onlyOngoing.set(ongoing);
                    genreId.set(genre);
                  }}
                />
                <Disclosure open={folderOpen()}>
                  <View>
                    <ListGroup title="フォルダ">
                      <Inset>
                        <Field
                          label={editingFolder() !== null ? "フォルダの名前" : "新しいフォルダ"}
                          value={folderName()}
                          onChange={({ value }) => folderName.set(value)}
                          placeholder="例：読書中"
                          onSubmit={() => {
                            void submitFolder();
                          }}
                        />
                        <View style={wrap}>
                          <Button
                            label={editingFolder() !== null ? "名前を変える" : "フォルダを作る"}
                            icon="folderPlus"
                            onPress={() => {
                              void submitFolder();
                            }}
                          />
                          <If when={editingFolder() !== null}>
                            <Button
                              label="やめる"
                              variant="text"
                              onPress={() => {
                                editingFolder.set(null);
                                folderName.set("");
                              }}
                            />
                          </If>
                        </View>
                        {libraryFolders().map((f) => (
                          <View style={wrap}>
                            <Txt strong>{`${f.name}（${countIn(String(f.id))}件）`}</Txt>
                            <Button
                              label="名前変更"
                              variant="text"
                              onPress={() => {
                                editingFolder.set(f.id);
                                folderName.set(f.name);
                              }}
                            />
                            <Button
                              label="削除"
                              variant="text"
                              onPress={() => {
                                void confirmDeleteFolder(f);
                              }}
                            />
                          </View>
                        ))}
                        <Txt kind="small" tone="muted">
                          フォルダはサイトをまたいで共通です。件数は開いているサイトタブの中の数です。作品の移動は各作品のメニューか、選択して移動からできます。
                        </Txt>
                      </Inset>
                    </ListGroup>
                  </View>
                </Disclosure>
                <If when={shown().length === 0}>
                  <EmptyState
                    icon="books"
                    title={
                      libraryWorks().length === 0
                        ? "ライブラリに作品がありません"
                        : "条件に一致する作品がありません"
                    }
                    description={emptyDescription()}
                    action={
                      libraryWorks().length === 0 && props.onOpenExplore ? (
                        <Button
                          label="見つける"
                          variant="secondary"
                          onPress={props.onOpenExplore}
                        />
                      ) : undefined
                    }
                  />
                </If>
              </View>
            }
          >
            {(n) => entry(n())}
          </Entries>
        </View>
      </If>
    </View>
  );
}
