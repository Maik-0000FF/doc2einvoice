<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The settings, as the model lays them out: pages chosen on the left, the
  // page on the right, and below them Cancel, Apply and OK, with a button
  // that sets the page shown back to its defaults. A change shows at once
  // and is kept only by Apply or OK; Cancel, Escape and the × show the kept
  // settings again (settings.svelte.ts). Its size is dragged at its edges and
  // kept at once, beside the settings tried out.
  //
  // | While the settings are being kept     | The dialog                        |
  // | ------------------------------------- | --------------------------------- |
  // | a control of the page                 | takes nothing: what was sent is   |
  // |                                       | what the answer will show         |
  // | Cancel                                | disabled                          |
  // | Escape or the ×                       | nothing: the dialog stays until   |
  // |                                       | the core has answered, so that a  |
  // |                                       | failure is seen                   |
  // | the core cannot keep them             | says so as an alert, stays open   |
  import { scrollArea } from './base/scroll-area.ts';
  import { DOCK_EDGES } from './base/dock.ts';
  import Columns2 from '@lucide/svelte/icons/columns-2';
  import Palette from '@lucide/svelte/icons/palette';
  import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';

  import {
    DEFAULT_SETTINGS,
    NOTIFICATION_SECONDS,
    PLACE_LABEL,
    SETTINGS_LEAST,
    settings,
  } from '#lib/app/settings.svelte.ts';
  import { zoomChoices } from '#lib/app/interface-zoom.ts';
  import { joinParts } from '#lib/i18n/format.ts';
  import { i18n, say } from '#lib/i18n/i18n.svelte.ts';
  import { AMOUNT_PLACES, resolveNotation, showDay, showNumber } from '#lib/i18n/notation.ts';
  import type { MessageKey } from '#lib/i18n/translate.ts';
  import type { Appearance } from '#lib/ipc/bindings/Appearance.ts';
  import type { Language } from '#lib/ipc/bindings/Language.ts';
  import type { MarkColor } from '#lib/ipc/bindings/MarkColor.ts';
  import type { Notation } from '#lib/ipc/bindings/Notation.ts';
  import type { NotificationPlace } from '#lib/ipc/bindings/NotificationPlace.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import type { PdfPlace } from '#lib/ipc/bindings/PdfPlace.ts';
  import type { EnterKey } from '#lib/ipc/bindings/EnterKey.ts';
  import type { HistoryInFile } from '#lib/ipc/bindings/HistoryInFile.ts';
  import { MARK_COLOR_LABELS, MARK_COLORS, type MarkPart, markToken } from '#lib/styles/marks.ts';

  import { keysOf, MAC_OS } from './base/actions.ts';
  import Button from './base/Button.svelte';
  import Dialog from './base/Dialog.svelte';
  import type { DialogSize } from './base/dialog-size.ts';
  import { LINES_ACTIONS } from './base/fields.ts';
  import type { IconDrawing } from './base/icon.ts';
  import Note from './base/Note.svelte';
  import PageList from './base/PageList.svelte';
  import PageTitle from './base/PageTitle.svelte';
  import Segments from './base/Segments.svelte';
  import Select from './base/Select.svelte';
  import SettingsRow from './base/SettingsRow.svelte';
  import Checkbox from './base/Checkbox.svelte';
  import Slider from './base/Slider.svelte';
  import Section from './base/Section.svelte';
  import Swatches from './base/Swatches.svelte';

  let { open = $bindable(false) }: { open?: boolean } = $props();

  type PageId = 'general' | 'appearance' | 'workspace';

  /** The pages, from top to bottom, and the settings each one holds. */
  const PAGES: readonly {
    readonly id: PageId;
    readonly label: MessageKey;
    readonly hint: MessageKey;
    readonly icon: IconDrawing;
    readonly settings: readonly (keyof Settings)[];
  }[] = [
    {
      id: 'general',
      label: 'settings.general',
      hint: 'settings.generalHint',
      icon: SlidersHorizontal,
      settings: [
        'language',
        'notation',
        'historyInFile',
        'autoBackup',
        'notificationsShown',
        'notificationPlace',
        'notificationSeconds',
      ],
    },
    {
      id: 'appearance',
      label: 'settings.appearance',
      hint: 'settings.appearanceHint',
      icon: Palette,
      settings: [
        'appearance',
        'zoom',
        'fixedWidth',
        'markFillShown',
        'markFill',
        'markFrameShown',
        'markFrame',
      ],
    },
    {
      id: 'workspace',
      label: 'settings.workspace',
      hint: 'settings.workspaceHint',
      icon: Columns2,
      settings: [
        'pdfPlace',
        'pdfWidthShare',
        'pdfHeightShare',
        'paneFolded',
        'checkPlace',
        'checkWidthShare',
        'checkHeightShare',
        'checkFolded',
        'checkView',
        'draftView',
        'checkSplitWidthShare',
        'checkSplitHeightShare',
        'originsShown',
        'differencesShown',
        'historyBarShown',
        'enterKey',
      ],
    },
  ];

  const LANGUAGES: readonly { value: Language; label: MessageKey }[] = [
    { value: 'system', label: 'settings.languageSystem' },
    { value: 'german', label: 'settings.languageGerman' },
    { value: 'english', label: 'settings.languageEnglish' },
  ];

  const NOTATIONS: readonly Exclude<Notation, 'automatic'>[] = ['de-DE', 'de-CH', 'en-GB', 'en-US'];

  const APPEARANCES: readonly { value: Appearance; label: MessageKey }[] = [
    { value: 'system', label: 'settings.appearanceSystem' },
    { value: 'light', label: 'settings.appearanceLight' },
    { value: 'dark', label: 'settings.appearanceDark' },
  ];

  /** What Enter does in a field of the form. */
  const ENTER_KEYS: readonly { value: EnterKey; label: MessageKey }[] = [
    { value: 'take', label: 'settings.enterTake' },
    { value: 'moveOn', label: 'settings.enterMoveOn' },
  ];

  /** Whether the history of a draft goes into its draft file. */
  const HISTORY_IN_FILE: readonly { value: HistoryInFile; label: MessageKey }[] = [
    { value: 'ask', label: 'settings.historyInFileAsk' },
    { value: 'always', label: 'settings.historyInFileAlways' },
    { value: 'never', label: 'settings.historyInFileNever' },
  ];

  /** Where a notification stands: line by line from the top, each from the left. */
  const NOTIFICATION_PLACES: readonly { value: NotificationPlace; label: MessageKey }[] = [
    { value: 'topLeft', label: 'settings.notificationTopLeft' },
    { value: 'top', label: 'settings.notificationTop' },
    { value: 'topRight', label: 'settings.notificationTopRight' },
    { value: 'left', label: 'settings.notificationLeft' },
    { value: 'centre', label: 'settings.notificationCentre' },
    { value: 'right', label: 'settings.notificationRight' },
    { value: 'bottomLeft', label: 'settings.notificationBottomLeft' },
    { value: 'bottom', label: 'settings.notificationBottom' },
    { value: 'bottomRight', label: 'settings.notificationBottomRight' },
  ];

  // How long a notification stands, on a slider: second by second, and one
  // step beyond the most it stays until it is closed.
  const UNTIL_CLOSED = NOTIFICATION_SECONDS.most + 1;
  const TIME_RANGE = { least: NOTIFICATION_SECONDS.least, most: UNTIL_CLOSED, step: 1 };

  function timeText(seconds: number): string {
    return seconds === UNTIL_CLOSED
      ? i18n.t('settings.notificationStays')
      : i18n.t('settings.notificationSeconds', { count: seconds });
  }

  /** The colours of the marks as fields, as a highlighter or as a frame. */
  function markOptions(part: MarkPart): { value: MarkColor; label: string; color: string }[] {
    return MARK_COLORS.map((color) => ({
      value: color,
      label: i18n.t(MARK_COLOR_LABELS[color]),
      color: `var(${markToken(color, part)})`,
    }));
  }

  /** The number and the day each notation shows as its example. */
  const EXAMPLE_NUMBER = '1234.5';
  const EXAMPLE_DAY = '2026-12-31';

  const PANEL_ID = $props.id();

  let page = $state<PageId>('general');
  let keeping = $state(false);
  let failure = $state<string>();

  const shownPage = $derived(PAGES.find((each) => each.id === page) ?? PAGES[0]);

  /** How a notation writes the examples: `1.234,50 · 31.12.2026`. */
  function example(notation: string): string {
    return joinParts([
      showNumber(EXAMPLE_NUMBER, notation, AMOUNT_PLACES),
      showDay(EXAMPLE_DAY, notation),
    ]);
  }

  const notationOptions = $derived.by(() => {
    const regions = new Intl.DisplayNames([i18n.locale], { type: 'region' });
    const options: { value: Notation; label: string }[] = [
      {
        value: 'automatic' satisfies Notation,
        label: i18n.t('settings.notationSystem', {
          example: example(resolveNotation(navigator.languages)),
        }),
      },
      ...NOTATIONS.map((notation) => ({
        value: notation,
        label: i18n.t('settings.notationRegion', {
          region: regions.of(notation.slice(notation.indexOf('-') + 1)) ?? notation,
          example: example(notation),
        }),
      })),
    ];
    return options;
  });

  function cancel(): void {
    failure = undefined;
    settings.cancel();
  }

  async function apply(): Promise<boolean> {
    keeping = true;
    failure = undefined;
    try {
      await settings.apply();
      return true;
    } catch (error: unknown) {
      failure = i18n.t('settings.keepFailed', { error: String(error) });
      return false;
    } finally {
      keeping = false;
    }
  }

  /** The panes whose place beside the work is set. */
  const PANE_PLACES = [
    {
      key: 'pdf',
      title: 'settings.draftSection',
      hint: 'settings.pdfSideHint',
      setting: 'pdfPlace',
    },
    {
      key: 'document',
      title: 'settings.checkSection',
      hint: 'settings.documentSideHint',
      setting: 'checkPlace',
    },
  ] as const;

  function pageDefaults(): void {
    const defaults: Partial<Settings> = {};
    for (const key of shownPage?.settings ?? []) {
      Object.assign(defaults, { [key]: DEFAULT_SETTINGS[key] });
    }
    settings.show(defaults);
  }
</script>

<Dialog
  bind:open
  form="panes"
  held={keeping}
  title={i18n.t('settings.title')}
  closeLabel={i18n.t('settings.close')}
  oncancel={cancel}
  size={{ width: settings.shown.settingsWidth, height: settings.shown.settingsHeight }}
  least={SETTINGS_LEAST}
  onresize={({ width, height }: DialogSize) => {
    // A size that cannot be kept stays shown, and is kept by Apply or OK.
    settings.keepBeside({ settingsWidth: width, settingsHeight: height }).catch(() => undefined);
  }}
>
  <PageList
    label={i18n.t('settings.pages')}
    pages={PAGES.map((each) => ({ id: each.id, label: i18n.t(each.label), icon: each.icon }))}
    bind:chosen={page}
    panel={PANEL_ID}
  />
  <div
    class="settings__page"
    id={PANEL_ID}
    role="tabpanel"
    aria-label={shownPage === undefined ? undefined : i18n.t(shownPage.label)}
    inert={keeping}
    {@attach scrollArea('y')}
  >
    {#if shownPage !== undefined}
      <PageTitle text={i18n.t(shownPage.label)} hint={i18n.t(shownPage.hint)} />
    {/if}
    {#if page === 'general'}
      <Section key="language" title={i18n.t('settings.languageSection')}>
        <SettingsRow label={i18n.t('settings.language')}>
          {#snippet control(id)}
            <Select
              {id}
              value={settings.shown.language}
              options={LANGUAGES.map((each) => ({ value: each.value, label: i18n.t(each.label) }))}
              onchange={(language: Language) => {
                settings.show({ language });
              }}
            />
          {/snippet}
        </SettingsRow>
        <SettingsRow label={i18n.t('settings.notation')} hint={i18n.t('settings.notationHint')}>
          {#snippet control(id)}
            <Select
              {id}
              value={settings.shown.notation}
              options={notationOptions}
              onchange={(notation: Notation) => {
                settings.show({ notation });
              }}
            />
          {/snippet}
        </SettingsRow>
      </Section>
      <Section key="saving" title={i18n.t('settings.savingSection')}>
        <SettingsRow
          label={i18n.t('settings.historyInFile')}
          hint={i18n.t('settings.historyInFileHint')}
        >
          {#snippet control(id)}
            <Select
              {id}
              value={settings.shown.historyInFile}
              options={HISTORY_IN_FILE.map((each) => ({
                value: each.value,
                label: i18n.t(each.label),
              }))}
              onchange={(historyInFile: HistoryInFile) => {
                settings.show({ historyInFile });
              }}
            />
          {/snippet}
        </SettingsRow>
      </Section>
      <Section key="backup" title={i18n.t('settings.backupSection')}>
        <SettingsRow
          label={i18n.t('settings.autoBackup')}
          hint={i18n.t('settings.autoBackupHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.autoBackupOn')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.autoBackup,
                (autoBackup: boolean) => {
                  settings.show({ autoBackup });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
      <Section key="notifications" title={i18n.t('settings.notificationSection')}>
        <SettingsRow
          label={i18n.t('settings.notifications')}
          hint={i18n.t('settings.notificationsHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.show')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.notificationsShown,
                (notificationsShown: boolean) => {
                  settings.show({ notificationsShown });
                }
              }
            />
          {/snippet}
        </SettingsRow>
        <SettingsRow
          label={i18n.t('settings.side')}
          hint={i18n.t('settings.notificationPlaceHint')}
        >
          {#snippet control(id)}
            <Select
              {id}
              value={settings.shown.notificationPlace}
              disabled={!settings.shown.notificationsShown}
              options={NOTIFICATION_PLACES.map((each) => ({
                value: each.value,
                label: i18n.t(each.label),
              }))}
              onchange={(notificationPlace: NotificationPlace) => {
                settings.show({ notificationPlace });
              }}
            />
          {/snippet}
        </SettingsRow>
        <SettingsRow
          label={i18n.t('settings.notificationTime')}
          hint={i18n.t('settings.notificationTimeHint')}
          names="group"
        >
          {#snippet control(id)}
            <Slider
              {id}
              labelledBy="{id}-label"
              disabled={!settings.shown.notificationsShown}
              range={TIME_RANGE}
              text={timeText}
              bind:value={
                () => settings.shown.notificationSeconds ?? UNTIL_CLOSED,
                (seconds: number) => {
                  settings.show({
                    notificationSeconds: seconds === UNTIL_CLOSED ? null : seconds,
                  });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
    {:else if page === 'appearance'}
      <Section key="theme" title={i18n.t('settings.themeSection')}>
        <SettingsRow label={i18n.t('settings.theme')} names="group">
          {#snippet control(id)}
            <Segments
              {id}
              labelledBy="{id}-label"
              options={APPEARANCES.map((each) => ({
                value: each.value,
                label: i18n.t(each.label),
              }))}
              bind:value={
                () => settings.shown.appearance,
                (appearance: Appearance) => {
                  settings.show({ appearance });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
      <Section key="display" title={i18n.t('settings.displaySection')}>
        <SettingsRow label={i18n.t('settings.zoom')} hint={i18n.t('settings.zoomHint')}>
          {#snippet control(id)}
            <Select
              {id}
              value={String(settings.shown.zoom)}
              options={zoomChoices(settings.shown.zoom).map((percent) => ({
                value: String(percent),
                label: i18n.t('app.zoomPercent', { percent }),
              }))}
              onchange={(zoom: string) => {
                settings.show({ zoom: Number(zoom) });
              }}
            />
          {/snippet}
        </SettingsRow>
        <SettingsRow
          label={i18n.t('settings.fieldFont')}
          hint={i18n.t('settings.fieldFontHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.fieldFontFixed')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.fixedWidth,
                (fixedWidth: boolean) => {
                  settings.show({ fixedWidth });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
      <Section key="marks" title={i18n.t('settings.marksSection')}>
        <SettingsRow
          label={i18n.t('settings.markFill')}
          hint={i18n.t('settings.markFillHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.show')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.markFillShown,
                (markFillShown: boolean) => {
                  settings.show({ markFillShown });
                }
              }
            />
            <Swatches
              {id}
              labelledBy="{id}-label"
              disabled={!settings.shown.markFillShown}
              options={markOptions('fill')}
              bind:value={
                () => settings.shown.markFill,
                (markFill: MarkColor) => {
                  settings.show({ markFill });
                }
              }
            />
          {/snippet}
        </SettingsRow>
        <SettingsRow
          label={i18n.t('settings.markFrame')}
          hint={i18n.t('settings.markFrameHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.show')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.markFrameShown,
                (markFrameShown: boolean) => {
                  settings.show({ markFrameShown });
                }
              }
            />
            <Swatches
              {id}
              labelledBy="{id}-label"
              disabled={!settings.shown.markFrameShown}
              options={markOptions('frame')}
              bind:value={
                () => settings.shown.markFrame,
                (markFrame: MarkColor) => {
                  settings.show({ markFrame });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
    {:else}
      <!-- The panes beside the work, in the order they come up in it: the PDF
           of a draft, then the document of a check. -->
      {#each PANE_PLACES as pane (pane.setting)}
        <Section key={pane.key} title={i18n.t(pane.title)}>
          <SettingsRow label={i18n.t('settings.side')} hint={i18n.t(pane.hint)} names="group">
            {#snippet control(id)}
              <Segments
                {id}
                labelledBy="{id}-label"
                options={DOCK_EDGES.map((place) => ({
                  value: place,
                  label: i18n.t(PLACE_LABEL[place]),
                }))}
                bind:value={
                  () => settings.shown[pane.setting],
                  (place: PdfPlace) => {
                    settings.show({ [pane.setting]: place });
                  }
                }
              />
            {/snippet}
          </SettingsRow>
        </Section>
      {/each}
      <Section key="form" title={i18n.t('app.groupForm')}>
        <SettingsRow
          label={i18n.t('app.origins')}
          hint={i18n.t('settings.originsHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.show')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.originsShown,
                (originsShown: boolean) => {
                  settings.show({ originsShown });
                }
              }
            />
          {/snippet}
        </SettingsRow>
        <SettingsRow
          label={i18n.t('app.differences')}
          hint={i18n.t('settings.differencesHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.show')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.differencesShown,
                (differencesShown: boolean) => {
                  settings.show({ differencesShown });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
      <Section key="history" title={i18n.t('app.groupHistory')}>
        <SettingsRow
          label={i18n.t('app.historyBar')}
          hint={i18n.t('settings.historyBarHint')}
          names="group"
        >
          {#snippet control(id)}
            <Checkbox
              label={i18n.t('settings.show')}
              labelledBy="{id}-label"
              bind:checked={
                () => settings.shown.historyBarShown,
                (historyBarShown: boolean) => {
                  settings.show({ historyBarShown });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
      <Section key="input" title={i18n.t('settings.inputSection')}>
        <SettingsRow
          label={i18n.t('settings.enterKey')}
          hint={i18n.t('settings.enterKeyHint', {
            keys: keysOf(LINES_ACTIONS.apply, say, MAC_OS) ?? '',
          })}
          names="group"
        >
          {#snippet control(id)}
            <Segments
              {id}
              labelledBy="{id}-label"
              options={ENTER_KEYS.map((each) => ({ value: each.value, label: i18n.t(each.label) }))}
              bind:value={
                () => settings.shown.enterKey,
                (enterKey: EnterKey) => {
                  settings.show({ enterKey });
                }
              }
            />
          {/snippet}
        </SettingsRow>
      </Section>
    {/if}
  </div>

  {#snippet actionsStart()}
    <Button onclick={pageDefaults}>{i18n.t('settings.pageDefaults')}</Button>
  {/snippet}
  {#snippet actions()}
    {#if failure !== undefined}
      <Note tone="danger" role="alert">{failure}</Note>
    {/if}
    <Button
      disabled={keeping}
      onclick={() => {
        cancel();
        open = false;
      }}
    >
      {i18n.t('settings.cancel')}
    </Button>
    <Button busy={keeping} disabled={!settings.changed} onclick={() => void apply()}>
      {i18n.t('settings.apply')}
    </Button>
    <Button
      emphasis="primary"
      busy={keeping}
      onclick={() => {
        void apply().then((kept) => {
          if (kept) {
            open = false;
          }
        });
      }}
    >
      {i18n.t('settings.ok')}
    </Button>
  {/snippet}
</Dialog>

<style>
  /* The list of pages beside it gives way before the page does. */
  .settings__page {
    flex: 1 0 min(var(--settings-page-least), 100% - var(--page-list-least-width));
    box-sizing: border-box;
    min-width: 0;
    padding: var(--settings-page-padding);
  }
</style>
