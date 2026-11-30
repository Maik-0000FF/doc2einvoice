<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Row extends object">
  // The one table of the interface: a heading per column and a line per row.
  // The first column names its row for assistive technology.
  //
  // An owner that wants to follow the user reports the row pointed at and the
  // row holding the focus:
  //
  // | What the user does                         | Reported                       |
  // | ------------------------------------------ | ------------------------------ |
  // | points at a row                            | that row                       |
  // | moves over the gap between two rows        | nothing: the row before stays  |
  // | leaves the rows                            | no row                         |
  // | moves the focus into a row                 | that row                       |
  // | moves the focus between fields of one row  | nothing                        |
  // | moves the focus out of the rows            | no row                         |
  import type { RowKey, TableColumn } from './table.ts';

  const {
    columns,
    rows,
    key,
    onpoint,
    onfocusrow,
  }: {
    columns: readonly TableColumn<Row>[];
    rows: readonly Row[];
    key: RowKey<Row>;
    /** Reports the row pointed at, or none once the pointer left the rows. */
    onpoint?: (row: Row | undefined) => void;
    /** Reports the row holding the focus, or none once the focus left the rows. */
    onfocusrow?: (row: Row | undefined) => void;
  } = $props();

  let body = $state<HTMLElement>();
  // The key of the row last reported as holding the focus: moving within it
  // reports nothing.
  let focusedKey: string | number | undefined;
</script>

<table class="table">
  <thead>
    <tr>
      <!-- The columns never change order; the key is the one the lint rule requires. -->
      {#each columns as column, index (index)}
        <th scope="col">{column.heading}</th>
      {/each}
    </tr>
  </thead>
  <tbody
    bind:this={body}
    onpointerleave={() => {
      onpoint?.(undefined);
    }}
    onfocusout={(event) => {
      const next = event.relatedTarget;
      if (!(next instanceof Node && body?.contains(next) === true)) {
        focusedKey = undefined;
        onfocusrow?.(undefined);
      }
    }}
  >
    {#each rows as row, rowIndex (key(row, rowIndex))}
      <tr
        onpointerenter={() => {
          onpoint?.(row);
        }}
        onfocusin={() => {
          const rowKey = key(row, rowIndex);
          if (rowKey !== focusedKey) {
            focusedKey = rowKey;
            onfocusrow?.(row);
          }
        }}
      >
        <!-- The columns never change order; the key is the one the lint rule requires. -->
        {#each columns as column, index (index)}
          {#if index === 0}
            <th
              scope="row"
              class:long-words={column.wrap === 'anywhere'}
              class:table__cell--never={column.wrap === 'never'}
            >
              {@render column.cell(row)}
            </th>
          {:else}
            <td
              class:long-words={column.wrap === 'anywhere'}
              class:table__cell--never={column.wrap === 'never'}
            >
              {@render column.cell(row)}
            </td>
          {/if}
        {/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--font-size-sm);
    text-align: left;
  }

  .table th,
  .table td {
    padding: var(--space-xs) var(--space-sm) var(--space-xs) 0;
    border-bottom: var(--border-width) solid var(--color-border);
    font-weight: var(--font-weight-regular);
    vertical-align: top;
  }

  .table thead th {
    color: var(--color-text-muted);
  }

  .table__cell--never {
    white-space: nowrap;
  }
</style>
