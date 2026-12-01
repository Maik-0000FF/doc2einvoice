// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The shape of a row of the one rail of the interface (Rail.svelte).

/** A row of the rail, or a line between groups of rows. */
export type RailEntry<Id> =
  | {
      readonly kind: 'item';
      readonly id: Id;
      readonly label: string;
      /** The keys that do the same, at the end of the row. */
      readonly keys?: string | undefined;
      readonly disabled: boolean;
      /** The row of the place shown. */
      readonly current?: boolean | undefined;
    }
  | { readonly kind: 'separator' };
