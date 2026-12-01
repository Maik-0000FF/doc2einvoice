<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import '#lib/styles/fonts.css';
  import '#lib/styles/tokens.css';
  import '#lib/styles/base.css';
  import '#lib/styles/states.css';

  import { type Snippet, untrack } from 'svelte';

  import { settings } from '#lib/app/settings.svelte.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import { showMarks } from '#lib/styles/marks.ts';
  import { followScrolling } from '#lib/styles/scrolling.ts';
  import { followTheme } from '#lib/styles/theme.ts';

  const { data, children }: { data: { settings: Settings }; children: Snippet } = $props();

  // The settings came before the page is first drawn (+layout.ts): language,
  // notation and appearance are set before anything shows, so nothing
  // flashes in another one.
  // They are taken once, as the window starts; afterwards the settings
  // dialog changes them.
  untrack(() => {
    settings.start(data.settings);
  });

  // What the settings show, while they are tried out as well.
  $effect.pre(() => {
    i18n.chooseLanguage(settings.shown.language);
    i18n.chooseNotation(settings.shown.notation);
  });
  $effect.pre(() => followTheme(settings.shown.appearance));
  // Scroll bars show while their area scrolls (base.css).
  $effect(() => followScrolling());
  $effect.pre(() => {
    showMarks(settings.shown.markFill, settings.shown.markFrame);
  });

  // Tells assistive technology and hyphenation which language the page is in.
  $effect(() => {
    document.documentElement.lang = i18n.locale;
  });
</script>

{@render children()}
