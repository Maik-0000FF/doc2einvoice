<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one heading of a section, below the heading of a view or a dialog.
  const { text }: { text: string } = $props();
</script>

<h3 class="heading">{text}</h3>

<style>
  .heading {
    margin-top: var(--section-heading-margin-top);
    margin-bottom: var(--section-heading-margin-bottom);
    font-size: var(--section-heading-font-size);
    font-weight: var(--section-heading-font-weight);
  }
</style>
