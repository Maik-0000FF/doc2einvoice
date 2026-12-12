// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Files dragged onto the window in a real browser, which has the data of a
// drag that the document of the other tests lacks.
//
// | What is dragged, and where               | Expected                      |
// | ---------------------------------------- | ----------------------------- |
// | a file over a text field: entering, over | each taken from the engine,   |
// | it, dropped                              | no effect of a drop named     |
// | a file dropped on a text field           | nothing written into it, and  |
// |                                          | the field never told of it    |
// | a file together with text                | refused as a file             |
// | text alone, or a link                    | left to the engine            |
// | a drag without data                      | left to the engine            |
// | a file, once the refusing is stopped     | left to the engine again      |

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { carriesFiles, refuseDroppedFiles } from './file-drop.ts';

/** The events of a drag that ends in a drop, in their order. */
const DRAG = ['dragenter', 'dragover', 'drop'] as const;

/** The data of a drag that carries a file, and text with it where `text` is given. */
function fileData(text?: string): DataTransfer {
  const data = new DataTransfer();
  data.items.add(new File(['%PDF'], 'invoice.pdf', { type: 'application/pdf' }));
  if (text !== undefined) {
    data.setData('text/plain', text);
  }
  return data;
}

/** The data of a drag that carries text alone. */
function textData(text: string): DataTransfer {
  const data = new DataTransfer();
  data.setData('text/plain', text);
  return data;
}

/** An event of a drag with `data`, as an engine tells of it. */
const drag = (type: (typeof DRAG)[number], data: DataTransfer | null): DragEvent =>
  new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: data });

describe('files dragged onto the window', () => {
  let field: HTMLInputElement;
  let stop: (() => void) | undefined;

  beforeEach(() => {
    field = document.createElement('input');
    document.body.append(field);
    stop = refuseDroppedFiles();
  });

  afterEach(() => {
    stop?.();
    stop = undefined;
    field.remove();
  });

  it.each(DRAG)('takes a file from the engine at %s, and names no effect of a drop', (type) => {
    const data = fileData();
    const event = drag(type, data);
    field.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(data.dropEffect).toBe('none');
  });

  it('refuses a file before the field it is dropped on hears of it', () => {
    const heard: boolean[] = [];
    field.addEventListener('drop', (event) => {
      heard.push(event.defaultPrevented);
    });
    field.dispatchEvent(drag('drop', fileData()));
    // Taken from the engine already as the field hears of it.
    expect(heard).toEqual([true]);
    expect(field.value).toBe('');
  });

  it('refuses a file dragged together with text', () => {
    const event = drag('dragover', fileData('invoice.pdf'));
    field.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
  });

  it.each(DRAG)('leaves text alone to the engine at %s', (type) => {
    const event = drag(type, textData('Invoice 4711'));
    field.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  });

  it('leaves a link to the engine, as one dragged from another program', () => {
    const data = new DataTransfer();
    data.setData('text/uri-list', 'https://example.org/');
    data.setData('text/plain', 'https://example.org/');
    const event = drag('drop', data);
    field.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  });

  it('leaves a drag without data to the engine', () => {
    const event = drag('dragover', null);
    field.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  });

  it('leaves a file to the engine again once stopped', () => {
    stop?.();
    stop = undefined;
    const event = drag('dragover', fileData());
    field.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  });
});

// The table of carriesFiles, row by row.
describe('carriesFiles', () => {
  it('tells files, alone or among others', () => {
    expect(carriesFiles(fileData())).toBe(true);
    expect(carriesFiles(fileData('invoice.pdf'))).toBe(true);
  });

  it('tells none in text alone, in no kinds, or in no data', () => {
    expect(carriesFiles(textData('Invoice 4711'))).toBe(false);
    expect(carriesFiles(new DataTransfer())).toBe(false);
    expect(carriesFiles(null)).toBe(false);
    expect(carriesFiles(undefined)).toBe(false);
  });
});
