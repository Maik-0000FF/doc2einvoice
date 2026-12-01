<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import '#lib/styles/fonts.css';
  import '#lib/styles/tokens.css';
  import '#lib/styles/base.css';
  import '#lib/styles/states.css';

  import { onDestroy } from 'svelte';

  import type { Snippet } from 'svelte';

  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import { followTheme } from '#lib/styles/theme.ts';

  const { children }: { children: Snippet } = $props();

  // Set before the page is first drawn, so that it never flashes in the
  // other appearance. Until a setting chooses, the system decides.
  onDestroy(followTheme('system'));

  // Tells assistive technology and hyphenation which language the page is in.
  $effect(() => {
    document.documentElement.lang = i18n.locale;
  });
</script>

{@render children()}
