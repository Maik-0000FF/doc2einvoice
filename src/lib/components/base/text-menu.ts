// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The menu of a text field (TextMenu.svelte): Cut, Copy, Paste and Select
// All, the edits Ctrl+X, Ctrl+C, Ctrl+V and Ctrl+A make, for the pointer. The
// keys themselves stay those of the web view. What an edit does to the text
// of the field is worked out here, apart from the field, so that it is said
// once and tested alone.

import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste';
import Copy from '@lucide/svelte/icons/copy';
import Scissors from '@lucide/svelte/icons/scissors';
import TextSelect from '@lucide/svelte/icons/text-select';

import type { ActionDefinition, Say } from './actions.ts';
import { keysOf } from './actions.ts';
import { LINE_FEED, withLineBreaks } from './fields.ts';
import type { MessageKey } from '#lib/i18n/translate.ts';
import type { IconDrawing } from './icon.ts';
import type { MenuEntry } from './menu.ts';

/** An edit of the menu. */
export type TextEdit = 'cut' | 'copy' | 'paste' | 'selectAll';

/** The edits in the order of the menu, as common programs have it. */
export const TEXT_EDITS: readonly TextEdit[] = ['cut', 'copy', 'paste', 'selectAll'];

/** The name, the icon and the keys of each edit; the keys are named, not bound, here. */
const EDITS: Readonly<
  Record<TextEdit, { label: MessageKey; icon: IconDrawing; action: ActionDefinition }>
> = {
  cut: { label: 'textMenu.cut', icon: Scissors, action: { keys: [{ key: 'X', command: true }] } },
  copy: { label: 'textMenu.copy', icon: Copy, action: { keys: [{ key: 'C', command: true }] } },
  paste: {
    label: 'textMenu.paste',
    icon: ClipboardPaste,
    action: { keys: [{ key: 'V', command: true }] },
  },
  selectAll: {
    label: 'textMenu.selectAll',
    icon: TextSelect,
    action: { keys: [{ key: 'A', command: true }] },
  },
};

/** The text of a field and what of it is selected, from `start` up to `end`. */
export interface FieldText {
  readonly value: string;
  readonly start: number;
  readonly end: number;
  /** The text can be read and selected, not changed. */
  readonly readOnly: boolean;
  /** The field holds several lines (TextField.svelte), else one. */
  readonly severalLines: boolean;
}

/** The text after an edit, the caret or selection, and what it put on the clipboard. */
export interface Edited {
  readonly value: string;
  readonly start: number;
  readonly end: number;
  readonly copied?: string | undefined;
}

/**
 * The entries of the menu for a field as it is when the menu opens, and
 * `pasted`, the text on the clipboard (null where there is none).
 *
 * | Field                       | Cut      | Copy     | Paste            | Select All |
 * | --------------------------- | -------- | -------- | ---------------- | ---------- |
 * | text selected               | offered  | offered  | offered if the   | offered    |
 * |                             |          |          | clipboard holds  |            |
 * |                             |          |          | text             |            |
 * | nothing selected            | disabled | disabled | as above         | offered    |
 * | empty                       | disabled | disabled | as above         | disabled   |
 * | all of it selected          | as text  | as text  | as above         | disabled   |
 * |                             | selected | selected |                  |            |
 * | read only                   | not in   | as above | not in the menu  | as above   |
 * |                             | the menu |          |                  |            |
 */
export function textEntries(
  field: FieldText,
  pasted: string | null,
  say: Say,
  macOS: boolean,
): MenuEntry<TextEdit>[] {
  const { value, start, end, readOnly } = field;
  const selected = end > start;
  const whole = start === 0 && end === value.length;
  const usable: Record<TextEdit, boolean> = {
    cut: selected,
    copy: selected,
    paste: pasted !== null && pasted !== '',
    selectAll: value !== '' && !whole,
  };
  const changes: ReadonlySet<TextEdit> = new Set(['cut', 'paste']);
  return TEXT_EDITS.filter((edit) => !(readOnly && changes.has(edit))).map((edit) =>
    entryOf(edit, !usable[edit], say, macOS),
  );
}

/** The entry of an edit, as every menu of text shows it. */
function entryOf(edit: TextEdit, disabled: boolean, say: Say, macOS: boolean): MenuEntry<TextEdit> {
  return {
    kind: 'item',
    id: edit,
    label: say(EDITS[edit].label),
    icon: EDITS[edit].icon,
    keys: keysOf(EDITS[edit].action, say, macOS),
    disabled,
  };
}

/**
 * What an edit does to the text of a field. A line break pasted into a field
 * of one line becomes a space, as a paste of the keys makes it; one of several
 * lines keeps it, written as the field writes its own.
 *
 * | Edit       | Field                  | Text after             | Selection after      | Copied    |
 * | ---------- | ---------------------- | ---------------------- | -------------------- | --------- |
 * | cut        | text selected          | without what was       | the caret where it   | what was  |
 * |            |                        | selected               | was                  | selected  |
 * | copy       | text selected          | unchanged              | unchanged            | what was  |
 * |            |                        |                        |                      | selected  |
 * | cut, copy  | nothing selected       | unchanged              | unchanged            | nothing   |
 * | paste      | any                    | what was selected      | the caret after what | nothing   |
 * |            |                        | given way to the text  | was pasted           |           |
 * | paste      | text with line breaks, | each break a space     | as above             | nothing   |
 * |            | the field of one line  |                        |                      |           |
 * | paste      | text with line breaks, | each break a line feed | as above             | nothing   |
 * |            | of several lines       |                        |                      |           |
 * | selectAll  | any                    | unchanged              | all of it            | nothing   |
 * | cut, paste | read only              | unchanged              | unchanged            | nothing   |
 * | any        | `start` and `end`      | taken as within the    |                      |           |
 * |            | outside the text or    | text, `start` first    |                      |           |
 * |            | the wrong way round    |                        |                      |           |
 */
export function edited(edit: TextEdit, field: FieldText, pasted = ''): Edited {
  const { value, readOnly } = field;
  const from = Math.max(0, Math.min(field.start, field.end, value.length));
  const to = Math.min(value.length, Math.max(field.start, field.end, 0));
  const unchanged = { value, start: from, end: to };
  const selection = value.slice(from, to);
  switch (edit) {
    case 'copy':
      return selection === '' ? unchanged : { ...unchanged, copied: selection };
    case 'cut':
      if (readOnly || selection === '') {
        return unchanged;
      }
      return {
        value: value.slice(0, from) + value.slice(to),
        start: from,
        end: from,
        copied: selection,
      };
    case 'paste': {
      if (readOnly) {
        return unchanged;
      }
      const text = withLineBreaks(pasted, field.severalLines ? LINE_FEED : ' ');
      const caret = from + text.length;
      return { value: value.slice(0, from) + text + value.slice(to), start: caret, end: caret };
    }
    case 'selectAll':
      return { value, start: 0, end: value.length };
  }
}

/**
 * The menu of the text laid over a page of the PDF (PdfView.svelte), the
 * same entries as those of a field for what can be done with text that is
 * read only, in the same order: Copy, usable while text is selected, and
 * Select All, always usable. Whether all of the document is selected
 * already is not looked up: its words may not all be there yet.
 *
 * | Text of the view | Copy     | Select All |
 * | ---------------- | -------- | ---------- |
 * | selected         | offered  | offered    |
 * | none selected    | disabled | offered    |
 */
export function pageTextEntries(
  selected: boolean,
  say: Say,
  macOS: boolean,
): MenuEntry<TextEdit>[] {
  return [entryOf('copy', !selected, say, macOS), entryOf('selectAll', false, say, macOS)];
}
