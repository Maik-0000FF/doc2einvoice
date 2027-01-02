<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The start page: a rail on the left, with a row back to what is open; on
  // the right a title, a line of hint, a section of tiles for each way to
  // begin, and a section of the files opened last. Tiles and rail come from
  // the one table of actions (app/actions.ts); what an action does, the
  // window says with `onaction`, and where it stands, with `states`; what is
  // done with the list, it says with `recent`. Escape goes back, as the row
  // back does, while no dialog or menu takes it.
  import { scrollArea } from './base/scroll-area.ts';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import { tick } from 'svelte';

  import {
    APP_ACTIONS,
    type AppAction,
    type AppActionStates,
    canStart,
    RECENT_ACTION,
    RECENT_KIND_LABEL,
    START_RAIL,
    START_TILES,
  } from '#lib/app/actions.ts';
  import { formatAgo, nowInSeconds } from '#lib/i18n/format.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { previewImageUrl } from '#lib/ipc/page-image.ts';
  import type { RecentEntry } from '#lib/ipc/bindings/RecentEntry.ts';

  import Button from './base/Button.svelte';
  import FileList from './base/FileList.svelte';
  import FileRow from './base/FileRow.svelte';
  import Menu from './base/Menu.svelte';
  import { isDialogOpen } from './base/overlay.ts';
  import type { MenuEntry } from './base/menu.ts';
  import Note from './base/Note.svelte';
  import PageTitle from './base/PageTitle.svelte';
  import Rail from './base/Rail.svelte';
  import type { RailEntry } from './base/rail.ts';
  import SectionHeading from './base/SectionHeading.svelte';
  import Tile from './base/Tile.svelte';
  import { KEY } from './base/keys.ts';

  const {
    states,
    onaction,
    recent,
    error,
    back,
    onback,
  }: {
    states: AppActionStates;
    onaction: (action: AppAction) => void;
    recent: {
      readonly entries: readonly RecentEntry[];
      readonly onopen: (entry: RecentEntry) => void;
      readonly onforget: (entry: RecentEntry) => void;
      readonly onreveal: (entry: RecentEntry) => void;
      readonly onforgetall: () => void;
    };
    /** What went wrong with the last thing asked of the page, shown under its title. */
    error?: string | undefined;
    /** The name of what is open, to go back to; nothing to go back to without it. */
    back?: string | undefined;
    onback: () => void;
  } = $props();

  /** How often the times of the list are written anew, in milliseconds. */
  const CLOCK_TICK_MS = 60_000;
  const MILLISECONDS_PER_SECOND = 1000;

  const nowSeconds = (): number => Math.floor(Date.now() / MILLISECONDS_PER_SECOND);
  let now = $state(nowSeconds());
  $effect(() => {
    const clock = setInterval(() => {
      now = nowInSeconds();
    }, CLOCK_TICK_MS);
    return () => {
      clearInterval(clock);
    };
  });

  // The button that clears the list goes with its last file, and the focus
  // it held would go to nothing: it is handed to what stands for the list,
  // unless something else took it meanwhile. A clearing the core refused
  // leaves the list as it is, and nothing to hand on.
  let fileList = $state<{ focus: () => void }>();
  let clearing = false;
  $effect(() => {
    if (recent.entries.length > 0 || !clearing) {
      return;
    }
    clearing = false;
    void tick().then(() => {
      const active = document.activeElement;
      if (active === null || active === document.body) {
        fileList?.focus();
      }
    });
  });

  /** What can be done with a file of the list, from the menu of its row. */
  type RowChoice = 'reveal' | 'remove';

  // The menus of the rows, by the number of their entry, to open them from a
  // right click on the row.
  const rowMenus: Record<number, { openMenu: () => void } | undefined> = $state({});

  function rowEntries(entry: RecentEntry): readonly MenuEntry<RowChoice>[] {
    return [
      { kind: 'item', id: 'reveal', label: i18n.t('app.reveal'), disabled: entry.missing },
      { kind: 'item', id: 'remove', label: i18n.t('app.recentRemove'), disabled: false },
    ];
  }

  /**
   * A mark that stands for the name in the text of the row back, to part the
   * text there: a character of private use, which no translation contains.
   */
  const NAME_MARK = '\uE000';

  // The row back in its parts, the name drawn bolder: parted where the
  // translation puts the name, never where the name happens to stand.
  function backParts(name: string): { before: string; name: string; after: string; keys: string } {
    const [before = '', after = ''] = i18n.t('app.back', { name: NAME_MARK }).split(NAME_MARK);
    return { before, name, after, keys: i18n.t('action.keyEscape') };
  }

  function labelOf(action: AppAction): string {
    const button = APP_ACTIONS[action].button;
    return button === undefined ? action : i18n.t(button.label);
  }

  const rail = $derived(
    START_RAIL.map((entry): RailEntry<AppAction> =>
      entry === 'separator'
        ? { kind: 'separator' }
        : {
            kind: 'item',
            id: entry,
            label: labelOf(entry),
            disabled: !canStart(states[entry]),
            current: entry === 'start',
          },
    ),
  );

  function onkeydown(event: KeyboardEvent): void {
    if (
      event.key !== KEY.Escape ||
      event.defaultPrevented ||
      back === undefined ||
      isDialogOpen()
    ) {
      return;
    }
    event.preventDefault();
    onback();
  }
</script>

<svelte:window {onkeydown} />

{#snippet recentRow(entry: RecentEntry)}
  {@const action = RECENT_ACTION[entry.kind]}
  {@const icon = APP_ACTIONS[action].button?.icon}
  {#if icon !== undefined}
    <FileRow
      {icon}
      name={entry.fileName}
      folder={entry.folder}
      path={entry.path}
      when={formatAgo(entry.openedAt, now, i18n.locale)}
      kind={i18n.t(RECENT_KIND_LABEL[entry.kind])}
      missing={entry.missing ? i18n.t('app.recentMissing') : undefined}
      disabled={!canStart(states[action])}
      onopen={() => {
        recent.onopen(entry);
      }}
      oncontext={() => {
        rowMenus[entry.id]?.openMenu();
      }}
      preview={entry.kind === 'pdf' && !entry.missing
        ? (width: number) => previewImageUrl(entry.id, width)
        : undefined}
    >
      {#snippet end()}
        <Menu
          bind:this={rowMenus[entry.id]}
          label={i18n.t('app.recentActions', { name: entry.fileName })}
          icon={Ellipsis}
          compact
          entries={rowEntries(entry)}
          onchoose={(choice: RowChoice) => {
            if (choice === 'reveal') {
              recent.onreveal(entry);
            } else {
              recent.onforget(entry);
            }
          }}
        />
      {/snippet}
    </FileRow>
  {/if}
{/snippet}

<div class="start">
  <Rail
    label={i18n.t('app.startPage')}
    back={back === undefined ? undefined : backParts(back)}
    entries={rail}
    onchoose={(action: AppAction) => {
      if (action !== 'start') {
        onaction(action);
      }
    }}
    {onback}
  />
  <div class="start__content start-ground" {@attach scrollArea('y')}>
    <PageTitle text={i18n.t('app.start')} hint={i18n.t('app.startHint')} />
    {#if error !== undefined}
      <Note tone="danger" size="body" role="alert">{error}</Note>
    {/if}

    <section class="start__section" aria-label={i18n.t('app.startActions')}>
      <SectionHeading text={i18n.t('app.startActions')} page />
      <div class="start__tiles">
        {#each START_TILES as action, position (action)}
          {@const button = APP_ACTIONS[action].button}
          {#if button !== undefined}
            <Tile
              icon={button.icon}
              main={position === 0}
              title={i18n.t(button.label)}
              text={i18n.t(button.hint)}
              disabled={!states[action].available}
              busy={states[action].running}
              onclick={() => {
                if (canStart(states[action])) {
                  onaction(action);
                }
              }}
            />
          {/if}
        {/each}
      </div>
    </section>

    <section class="start__section" aria-label={i18n.t('app.recent')}>
      <div class="start__section-head">
        <SectionHeading text={i18n.t('app.recent')} page />
        {#if recent.entries.length > 0}
          <Button
            onclick={() => {
              clearing = true;
              recent.onforgetall();
            }}
          >
            {i18n.t('app.recentForgetAll')}
          </Button>
        {/if}
      </div>
      <FileList
        bind:this={fileList}
        items={recent.entries}
        key={(entry: RecentEntry) => entry.id}
        row={recentRow}
        empty={i18n.t('app.recentEmpty')}
      />
    </section>
  </div>
</div>

<style>
  .start {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .start__content {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--start-section-gap);
    min-width: 0;
    padding: var(--start-content-padding);
  }

  .start__section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--start-section-head-gap);
  }

  /* Tiles from the left, as many to a row as fit at their least width. */
  .start__tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--tile-min-width), 1fr));
    gap: var(--start-grid-gap);
  }
</style>
