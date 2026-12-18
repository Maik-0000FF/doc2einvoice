<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one heading of a section, below the heading of a view or a dialog.
  const {
    text,
    page = false,
  }: {
    text: string;
    /** On a page of its own, as the start page: larger, the page parting its sections. */
    page?: boolean;
  } = $props();
</script>

<h3 class="heading" class:heading--page={page}>{text}</h3>

<style>
  .heading {
    margin-top: var(--section-heading-margin-top);
    margin-bottom: var(--section-heading-margin-bottom);
    font-size: var(--section-heading-font-size);
    font-weight: var(--section-heading-font-weight);
  }

  /* On a page of its own: larger, the page parting its sections. */
  .heading--page {
    margin-top: 0;
    margin-bottom: var(--section-heading-page-margin-bottom);
    font-size: var(--section-heading-page-font-size);
  }
</style>
