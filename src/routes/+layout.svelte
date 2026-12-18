<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import '#lib/styles/fonts.css';
  import '#lib/styles/look.css';
  import '#lib/styles/roles.css';
  import '#lib/styles/base.css';
  import '#lib/styles/states.css';

  import { type Snippet, untrack } from 'svelte';

  import { followZoom } from '#lib/app/interface-zoom.ts';
  import { settings } from '#lib/app/settings.svelte.ts';
  import { prepareAnnouncer } from '#lib/components/base/announce.ts';
  import { followKeyboard } from '#lib/components/base/focus.ts';
  import { refuseDroppedFiles } from '#lib/components/base/file-drop.ts';
  import { refuseSystemMenus } from '#lib/components/base/menu.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import { showMarks } from '#lib/styles/marks.ts';
  import { FIXED_WIDTH_ATTRIBUTE, followTheme } from '#lib/styles/theme.ts';

  const { data, children }: { data: { settings: Settings }; children: Snippet } = $props();

  // The settings came before the page is first drawn (+layout.ts): language,
  // notation and appearance are set before anything shows, so nothing
  // flashes in another one.
  // They are taken once, as the window starts; afterwards the settings
  // dialog changes them.
  untrack(() => {
    settings.start(data.settings);
  });

  // The region that says things to assistive technology is there before
  // the first thing is said in it.
  $effect(() => {
    prepareAnnouncer();
  });

  // Whether the keyboard was used last, for the styles to draw its focus by.
  $effect(() => followKeyboard());

  // No menu of the web view opens: what offers a menu draws its own.
  $effect(() => refuseSystemMenus());

  // No file dragged onto the window is taken: the web view would open it
  // in place of the program, or a field take it for text.
  $effect(() => refuseDroppedFiles());

  // What the settings show, while they are tried out as well.
  $effect.pre(() => {
    i18n.chooseLanguage(settings.shown.language);
    i18n.chooseNotation(settings.shown.notation);
  });
  $effect.pre(() => followTheme(settings.shown.appearance));
  $effect.pre(() => followZoom(settings.shown.zoom));
  $effect.pre(() => {
    document.documentElement.toggleAttribute(FIXED_WIDTH_ATTRIBUTE, settings.shown.fixedWidth);
  });
  $effect.pre(() => {
    showMarks(settings.shown.markFill, settings.shown.markFrame);
  });

  // Tells assistive technology and hyphenation which language the page is in.
  $effect(() => {
    document.documentElement.lang = i18n.locale;
  });
</script>

{@render children()}
