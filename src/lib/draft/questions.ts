// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What is asked before something is deleted from a draft, a field or an
// occurrence of a group: what the question holds, and what it says about a
// field that is to go.

import type { Fact } from '#lib/components/base/facts.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';

import { wasRead } from './slots.ts';

/** A question before deleting: what it says, what goes, and the change that deletes. */
export interface DeleteQuestion {
  /** The draft the question was asked for: it is answered for no other. */
  readonly draft: number;
  readonly title: string;
  /** What is said about what goes, in the order it is said; a warning is marked. */
  readonly notes: readonly { readonly text: string; readonly warns: boolean }[];
  /** The values that go, each under the name of its term. */
  readonly facts: Fact[];
  /** The key of the place the change is made at, or that of the whole draft. */
  readonly key: string;
  /** The key of the row that goes, where a section is deleted. */
  readonly row?: string | undefined;
  readonly send: () => Promise<EditOutcome>;
  /** An action on the history of the draft, and sent as those are. */
  readonly ofHistory?: true;
}

/** What a question says about a field: the text by its name, and whether it warns. */
export interface RemovalNote {
  readonly key: MessageKey;
  readonly warns: boolean;
}

/**
 * Whether what was read at a place is kept when the place is deleted: a
 * value that stands there as it was read, or one set aside since.
 */
export function keepsRead(slot: DraftSlot): boolean {
  return slot.entries.some((entry) => entry.origin !== 'user') || wasRead(slot);
}

/**
 * What is said before a field is deleted, in the order it is said.
 *
 * | The field                                 | Said                              |
 * | ----------------------------------------- | --------------------------------- |
 * | a rule of the profile demands its value   | that first, as a warning          |
 * | holds a value read, or one was read there | that it is kept: the field can be |
 * |                                           | added again and the value brought |
 * |                                           | back                              |
 * | the same, where its term cannot stand     | that undoing alone restores it,   |
 * |                                           | as a warning: such a field is     |
 * |                                           | never added again                 |
 * | holds a value the user typed              | that the entry goes with it, and  |
 * |                                           | undoing restores it               |
 * | holds nothing and nothing was read        | that it is empty                  |
 */
export function removalNotes(slot: DraftSlot, demanded: boolean): RemovalNote[] {
  const typed = slot.entries.some((entry) => entry.origin === 'user');
  const read = keepsRead(slot);
  return [
    ...(demanded ? [{ key: 'draft.remove.required', warns: true } as const] : []),
    ...(read && slot.settable ? [{ key: 'draft.remove.kept', warns: false } as const] : []),
    ...(read && !slot.settable ? [{ key: 'draft.remove.gone', warns: true } as const] : []),
    ...(typed ? [{ key: 'draft.remove.lost', warns: false } as const] : []),
    ...(!read && !typed ? [{ key: 'draft.remove.empty', warns: false } as const] : []),
  ];
}
