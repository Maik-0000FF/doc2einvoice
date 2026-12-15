// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What is asked before something is deleted from a draft, a field or an
// occurrence of a group: what the question holds, and what it says about a
// field that is to go.

import type { Fact } from '#lib/components/base/facts.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { DraftSlot } from '#lib/ipc/bindings/DraftSlot.ts';
import type { EditOutcome } from '#lib/ipc/bindings/EditOutcome.ts';

/** A question before deleting: what it says, what goes, and the change that deletes. */
export interface DeleteQuestion {
  /** The draft the question was asked for: it is answered for no other. */
  readonly draft: number;
  readonly title: string;
  /** The name of the button that does it: delete, or clear. */
  readonly confirm: string;
  /** What is said about what goes, in the order it is said; a warning is marked. */
  readonly notes: readonly { readonly text: string; readonly warns: boolean }[];
  /** The values that go, each under the name of its term. */
  readonly facts: Fact[];
  /** The key of the place the change is made at, or that of the whole draft. */
  readonly key: string;
  readonly send: () => Promise<EditOutcome>;
  /** Whether it was asked from the menu of a row of the outline, to give the focus back there. */
  readonly inOutline: boolean;
}

/** What a question says about a field: the text by its name, and whether it warns. */
export interface RemovalNote {
  readonly key: MessageKey;
  readonly warns: boolean;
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
 * | the same, where its term cannot stand     | that it goes for good, as a       |
 * |                                           | warning: such a field is never    |
 * |                                           | added again                       |
 * | holds a value the user typed              | that the entry is lost            |
 * | holds nothing and nothing was read        | that it is empty                  |
 */
export function removalNotes(slot: DraftSlot, demanded: boolean): RemovalNote[] {
  const typed = slot.entries.some((entry) => entry.origin === 'user');
  const read =
    slot.entries.some((entry) => entry.origin !== 'user') || (slot.read ?? []).length > 0;
  return [
    ...(demanded ? [{ key: 'draft.remove.required', warns: true } as const] : []),
    ...(read && slot.settable ? [{ key: 'draft.remove.kept', warns: false } as const] : []),
    ...(read && !slot.settable ? [{ key: 'draft.remove.gone', warns: true } as const] : []),
    ...(typed ? [{ key: 'draft.remove.lost', warns: false } as const] : []),
    ...(!read && !typed ? [{ key: 'draft.remove.empty', warns: false } as const] : []),
  ];
}

/**
 * Whether clearing a field that stays asks first: only where an entry of
 * the user would be lost, as nothing brings it back. A value read from the
 * PDF goes without a question, as "Restore" brings it back.
 *
 * | The field holds                           | Asks                              |
 * | ----------------------------------------- | --------------------------------- |
 * | a value read                              | no                                |
 * | a value the user typed                    | yes                               |
 * | a value typed where one was read          | yes: restoring brings back what   |
 * |                                           | was read, not what was typed      |
 */
export function clearingAsks(slot: DraftSlot): boolean {
  return slot.entries.some((entry) => entry.origin === 'user');
}

/**
 * What is said before a field is cleared, in the order it is said.
 *
 * | The field                                 | Said                              |
 * | ----------------------------------------- | --------------------------------- |
 * | any that asks                             | that the entry is lost and the    |
 * |                                           | field stays                       |
 * | a value was read there                    | that "Restore" brings back the    |
 * |                                           | original value                    |
 * | nothing was read there (`read` empty)     | nothing more                      |
 */
export function clearingNotes(slot: DraftSlot): RemovalNote[] {
  return [
    { key: 'draft.clear.lost', warns: false },
    ...((slot.read ?? []).length > 0
      ? [{ key: 'draft.clear.restorable', warns: false } as const]
      : []),
  ];
}
