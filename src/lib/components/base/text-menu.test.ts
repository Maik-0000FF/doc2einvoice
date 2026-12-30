// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { MenuEntry, MenuItem } from './menu.ts';
import {
  edited,
  type FieldText,
  pageTextEntries,
  type TextEdit,
  textEntries,
} from './text-menu.ts';

/** Says the name of a message, so that the entries are told apart by it. */
const say = (key: string): string => key;

const field = (value: string, start: number, end: number, readOnly = false): FieldText => ({
  value,
  start,
  end,
  readOnly,
  severalLines: false,
});

const VALUE = 'RE-2024-17';

function offered(entries: MenuEntry<TextEdit>[]): Record<string, boolean> {
  return Object.fromEntries(
    entries
      .filter((entry): entry is MenuItem<TextEdit> => entry.kind === 'item')
      .map((entry) => [entry.id, !entry.disabled]),
  );
}

describe('the entries of the menu of a text field', () => {
  it('offers all four where text is selected and the clipboard holds text', () => {
    expect(offered(textEntries(field(VALUE, 0, 2), 'x', say, false))).toEqual({
      cut: true,
      copy: true,
      paste: true,
      selectAll: true,
    });
  });

  it('disables Cut and Copy where nothing is selected', () => {
    expect(offered(textEntries(field(VALUE, 3, 3), 'x', say, false))).toEqual({
      cut: false,
      copy: false,
      paste: true,
      selectAll: true,
    });
  });

  it('disables Paste where the clipboard holds no text', () => {
    expect(offered(textEntries(field(VALUE, 0, 2), null, say, false))['paste']).toBe(false);
    expect(offered(textEntries(field(VALUE, 0, 2), '', say, false))['paste']).toBe(false);
  });

  it('disables Select All in an empty field and where all of it is selected', () => {
    expect(offered(textEntries(field('', 0, 0), 'x', say, false))['selectAll']).toBe(false);
    expect(offered(textEntries(field(VALUE, 0, VALUE.length), 'x', say, false))['selectAll']).toBe(
      false,
    );
  });

  it('leaves Cut and Paste out of a field that is read only', () => {
    expect(offered(textEntries(field(VALUE, 0, 2, true), 'x', say, false))).toEqual({
      copy: true,
      selectAll: true,
    });
  });

  it('names each entry and the keys that do the same, in the order of common programs', () => {
    const entries = textEntries(field(VALUE, 0, 2), 'x', say, false).filter(
      (entry): entry is MenuItem<TextEdit> => entry.kind === 'item',
    );
    expect(entries.map((entry) => entry.label)).toEqual([
      'textMenu.cut',
      'textMenu.copy',
      'textMenu.paste',
      'textMenu.selectAll',
    ]);
    expect(entries.every((entry) => entry.keys !== undefined && entry.icon !== undefined)).toBe(
      true,
    );
  });
});

// The table of pageTextEntries, row by row.
describe('the entries of the menu of the text of a page', () => {
  it('offers Copy and Select All where text is selected', () => {
    expect(offered(pageTextEntries(true, say, false))).toEqual({ copy: true, selectAll: true });
  });

  it('disables Copy where nothing is selected, and offers Select All all the same', () => {
    expect(offered(pageTextEntries(false, say, false))).toEqual({ copy: false, selectAll: true });
  });

  it('names Copy before Select All, as the menu of a field does', () => {
    const entries = pageTextEntries(true, say, false).filter(
      (entry): entry is MenuItem<TextEdit> => entry.kind === 'item',
    );
    expect(entries.map((entry) => entry.label)).toEqual(['textMenu.copy', 'textMenu.selectAll']);
  });
});

describe('an edit of the menu', () => {
  it('cuts what is selected, the caret where it was', () => {
    expect(edited('cut', field(VALUE, 0, 3))).toEqual({
      value: '2024-17',
      start: 0,
      end: 0,
      copied: 'RE-',
    });
  });

  it('copies what is selected and changes nothing', () => {
    expect(edited('copy', field(VALUE, 3, 7))).toEqual({
      value: VALUE,
      start: 3,
      end: 7,
      copied: '2024',
    });
  });

  it('cuts and copies nothing where nothing is selected', () => {
    expect(edited('cut', field(VALUE, 2, 2))).toEqual({ value: VALUE, start: 2, end: 2 });
    expect(edited('copy', field(VALUE, 2, 2))).toEqual({ value: VALUE, start: 2, end: 2 });
  });

  it('pastes in place of what is selected, the caret after it', () => {
    expect(edited('paste', field(VALUE, 3, 7), '2025')).toEqual({
      value: 'RE-2025-17',
      start: 7,
      end: 7,
    });
    expect(edited('paste', field('', 0, 0), 'DE123')).toEqual({ value: 'DE123', start: 5, end: 5 });
  });

  it('pastes each line break as a space, as the field holds one line', () => {
    expect(edited('paste', field('', 0, 0), 'a\nb\r\nc\rd')).toEqual({
      value: 'a b c d',
      start: 7,
      end: 7,
    });
  });

  it('pastes each line break as a line feed into a field of several lines', () => {
    const several = { ...field('', 0, 0), severalLines: true };
    expect(edited('paste', several, 'a\nb\r\nc\rd')).toEqual({
      value: 'a\nb\nc\nd',
      start: 7,
      end: 7,
    });
  });

  it('selects all of the text', () => {
    expect(edited('selectAll', field(VALUE, 4, 4))).toEqual({
      value: VALUE,
      start: 0,
      end: VALUE.length,
    });
  });

  it('cuts nothing and pastes nothing in a field that is read only', () => {
    expect(edited('cut', field(VALUE, 0, 3, true))).toEqual({ value: VALUE, start: 0, end: 3 });
    expect(edited('paste', field(VALUE, 0, 3, true), 'x')).toEqual({
      value: VALUE,
      start: 0,
      end: 3,
    });
  });

  it('takes a selection outside the text or the wrong way round as within it', () => {
    expect(edited('copy', field(VALUE, 7, 3))).toEqual({
      value: VALUE,
      start: 3,
      end: 7,
      copied: '2024',
    });
    expect(edited('cut', field(VALUE, -2, 99))).toEqual({
      value: '',
      start: 0,
      end: 0,
      copied: VALUE,
    });
  });
});
