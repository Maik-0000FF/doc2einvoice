<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The buttons that act on all sections of a draft, in the form and the
  // outline alike. They stand above both: in reach beside the outline, and
  // above the form also while the outline is hidden. Their owner holds the
  // state, so that both places always show the same.
  //
  // One button opens and closes all, to take little room: it closes while a
  // section is open, as common outlines close first, and opens once all are
  // closed; its picture and its name say what it does next.
  //
  // | Pressed                               | Done                            |
  // | ------------------------------------- | ------------------------------- |
  // | the button to fold, a section open    | every section closed            |
  // | the button to fold, every section     | every section opened            |
  // | closed                                |                                 |
  // | the button to fold, no section shown  | nothing: it is disabled         |
  // | the filter for problems               | the filter of the form switched |
  import ListChevronsDownUp from '@lucide/svelte/icons/list-chevrons-down-up';
  import ListChevronsUpDown from '@lucide/svelte/icons/list-chevrons-up-down';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';

  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';

  const {
    anyShown,
    anyOpen,
    onfold,
    problems,
    onproblems,
  }: {
    /** Whether there is a section to open or close. */
    anyShown: boolean;
    /** Whether a section is open: the button to fold then closes all. */
    anyOpen: boolean;
    /** Opens every section, or closes every one. */
    onfold: (open: boolean) => void;
    /** Whether the filter for problems is on. */
    problems: boolean;
    onproblems: () => void;
  } = $props();
</script>

<Button
  icon={anyOpen ? ListChevronsDownUp : ListChevronsUpDown}
  label={i18n.t(anyOpen ? 'draft.sections.closeAll' : 'draft.sections.openAll')}
  hint={i18n.t(anyOpen ? 'draft.sections.closeAllHint' : 'draft.sections.openAllHint')}
  disabled={!anyShown}
  onclick={() => {
    onfold(!anyOpen);
  }}
/>
<Button
  icon={TriangleAlert}
  label={i18n.t('draft.filter.problems')}
  hint={i18n.t('draft.filter.problemsHint')}
  pressed={problems}
  onclick={onproblems}
/>
