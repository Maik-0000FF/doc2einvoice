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
  // | moves the focus out of the rows            | no row, and where it went      |
  // | clicks where nothing takes the focus       | no row, once the focus settled |
  // | switches to another window and back        | nothing: the row keeps it      |
  import { whenFocusLeft } from './focus.ts';

  import type { RowKey, TableColumn } from './table.ts';

  const {
    columns,
    rows,
    key,
    onpoint,
    onfocusrow,
    minWidth,
  }: {
    columns: readonly TableColumn<Row>[];
    rows: readonly Row[];
    key: RowKey<Row>;
    /** Reports the row pointed at, or none once the pointer left the rows. */
    onpoint?: (row: Row | undefined) => void;
    /**
     * Reports the row holding the focus, or none once the focus left the
     * rows, with the element it went to, if it went to one (none with a row).
     */
    onfocusrow?: (row: Row | undefined, movedTo: Element | null) => void;
    /** The least width of the table, as a token; where its room is narrower, it scrolls sideways. */
    minWidth?: string;
  } = $props();

  let body = $state<HTMLElement>();
  // The key of the row last reported as holding the focus: moving within it
  // reports nothing.
  let focusedKey: string | number | undefined;

  function leave(movedTo: Element | null): void {
    focusedKey = undefined;
    onfocusrow?.(undefined, movedTo);
  }
</script>

<div class="table__room">
  <table
    class="table"
    class:table--fixed={columns.some((column) => column.width !== undefined)}
    style:min-width={minWidth}
  >
    <thead>
      <tr>
        <!-- The columns never change order; the key is the one the lint rule requires. -->
        {#each columns as column, index (index)}
          <th scope="col" style:width={column.width}>{column.heading}</th>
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
        if (next === null) {
          whenFocusLeft(
            () => body,
            () => {
              leave(null);
            },
          );
        } else if (!(next instanceof Element && body?.contains(next) === true)) {
          leave(next instanceof Element ? next : null);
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
              onfocusrow?.(row, null);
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
</div>

<style>
  .table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--font-size-sm);
    text-align: left;
  }

  /* A table wider than its room scrolls within it, not the page. */
  .table__room {
    width: 100%;
    overflow-x: auto;
  }

  /* The widths of the headings hold for every row. A word longer than its
     column is broken where it reaches the edge: nothing reaches into the
     column beside it. A column that never wraps is given the room it needs. */
  .table--fixed {
    table-layout: fixed;
  }

  .table--fixed th,
  .table--fixed td {
    overflow-wrap: anywhere;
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
