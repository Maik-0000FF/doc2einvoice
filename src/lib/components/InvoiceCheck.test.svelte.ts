// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The check of an invoice in its tab, row by row of the table beside `show`
// (InvoiceCheck.svelte), and which check the core is told of.

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
import type { InvoiceCheck as Check } from '#lib/ipc/bindings/InvoiceCheck.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';

import { chooseIn, selectIn } from '#lib/components/base/select-testing.ts';
import { i18n } from '#lib/i18n/i18n.svelte.ts';
import InvoiceCheck from './InvoiceCheck.svelte';

/** What the core answers to the checks again, in order. */
const answers: CheckOutcome[] = [];

/** The checks the core was told to let go of, in order. */
const closedChecks: number[] = [];

/** The checks asked to be checked again, with the profile, in order. */
const checkedAgain: { check: number; profile: ProfileKind }[] = [];

vi.mock('#lib/ipc/check-invoice.ts', () => ({
  checkInvoiceAgain: (check: number, profile: ProfileKind): Promise<CheckOutcome> => {
    checkedAgain.push({ check, profile });
    return Promise.resolve(answers.shift() ?? { kind: 'cancelled' });
  },
  closeCheck: (check: number): Promise<void> => {
    closedChecks.push(check);
    return Promise.resolve();
  },
}));

/** The places whose line the core was asked for, in order. */
const placesAsked: string[] = [];

/** The line of the XML the finding of the tests is about. */
const FOUND_LINE = 1;

/** What the core answers for a place; the XML once `xmlRead` settles. */
let placeFound: { line: number; exact: boolean } | null;
let xmlRead: Promise<unknown>;
/** Whether the XML has too many lines to be shown. */
let tooMany: boolean;
/** The elements the document has several of. */
let repeated: string[];

vi.mock('#lib/ipc/document-xml.ts', () => {
  const line = (kind: string, end: number, head: string, tail = ''): unknown => ({
    kind,
    depth: kind === 'whole' ? 1 : 0,
    end,
    head,
    headLength: head.length,
    value: '',
    valueLength: 0,
    tail,
  });
  return {
    documentXml: () =>
      xmlRead.then(() =>
        tooMany
          ? { kind: 'tooMany', most: 200_000 }
          : {
              kind: 'lines',
              lines: [
                line('open', 2, '<Invoice>'),
                line('whole', 1, '<ID/>'),
                line('close', 2, '', '</Invoice>'),
              ],
            },
      ),
    documentXmlPlace: (_: number, location: string) => {
      placesAsked.push(location);
      return Promise.resolve(placeFound);
    },
    documentXmlRepeated: () => Promise.resolve(repeated),
    documentXmlSearch: () => Promise.resolve({ count: 0, hits: [] }),
    documentXmlValue: () => Promise.resolve(null),
    documentXmlTag: () => Promise.resolve(null),
    documentXmlCopy: () => Promise.resolve(true),
  };
});

/** A result of a check of the file named, as the core describes it. */
function result(fileName: string, profile: ProfileKind = 'en16931'): Check {
  return {
    fileName,
    embedded: false,
    draftable: true,
    syntax: 'ubl',
    profile,
    specificationIdentifier: null,
    ruleCoverage: 'notNamed',
    conforms: true,
    schemaFindings: [],
    ruleSets: [],
  };
}

const ID = 7;

let target: HTMLElement;
let component: { close: () => void; toggleDocument: () => void } | undefined;
let openName = $state<string>();
let covered = $state(false);

async function settled(): Promise<void> {
  await tick();
  await Promise.resolve();
  flushSync();
}

/** Chooses a profile in the result, as the user does. */
async function chooseProfile(profile: ProfileKind): Promise<void> {
  await chooseIn(selectIn(target), profile);
  await settled();
}

beforeEach(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe = (): void => undefined;
      unobserve = (): void => undefined;
      disconnect = (): void => undefined;
    },
  );
  Element.prototype.scrollTo = () => undefined;
  Element.prototype.scrollIntoView = () => undefined;
  target = document.createElement('div');
  document.body.append(target);
  openName = undefined;
  covered = false;
  placeFound = { line: FOUND_LINE, exact: true };
  xmlRead = Promise.resolve();
  tooMany = false;
  repeated = [];
  component = mount(InvoiceCheck, {
    target,
    props: {
      id: ID,
      initial: result('invoice.xml'),
      ondraft: () => Promise.resolve(undefined),
      get covered() {
        return covered;
      },
      get openName() {
        return openName;
      },
      set openName(name: string | undefined) {
        openName = name;
      },
    },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  answers.length = 0;
  closedChecks.length = 0;
  checkedAgain.length = 0;
  placesAsked.length = 0;
  vi.unstubAllGlobals();
});

describe('the XML beside the result', () => {
  const place = '/Invoice[1]/ID[1]';
  const tree = (): HTMLElement | null => target.querySelector('[role="tree"]');
  const buttonOf = (text: string): HTMLButtonElement | undefined =>
    [...target.querySelectorAll<HTMLButtonElement>('button')].find(
      (each) => each.textContent.trim() === text || each.getAttribute('aria-label') === text,
    );

  async function withFinding(): Promise<void> {
    const found = { code: 'cvc-1', message: 'Wrong.', location: place };
    answers.push({
      kind: 'checked',
      id: ID,
      check: { ...result('invoice.xml', 'xrechnung'), schemaFindings: [found] },
    });
    await chooseProfile('xrechnung');
  }

  it('leads from a finding to its line, and back by Escape', async () => {
    await withFinding();
    buttonOf('ID')?.click();
    await settled();
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
    expect(placesAsked).toEqual([place]);
    expect(document.activeElement).toBe(tree());
    expect(target.querySelector('[aria-selected="true"]')?.textContent).toContain('ID');
    tree()?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    await settled();
    expect(document.activeElement).toBe(buttonOf('ID'));
  });

  /** Presses the place of the finding, and waits until it is shown. */
  async function pressPlace(): Promise<void> {
    buttonOf('ID')?.click();
    await waited();
  }

  async function waited(): Promise<void> {
    await settled();
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
  }

  it('says where the XML does not have the place, or only what is around it', async () => {
    await withFinding();
    placeFound = { line: 0, exact: false };
    await pressPlace();
    expect(target.textContent).toContain(i18n.t('check.xml.placeAround'));
    placeFound = null;
    await pressPlace();
    expect(target.textContent).toContain(i18n.t('check.xml.placeMissing'));
    expect(document.activeElement).toBe(tree());
    // Hidden and shown again, the XML is at that place no more.
    component?.toggleDocument();
    await waited();
    component?.toggleDocument();
    await waited();
    expect(target.textContent).not.toContain(i18n.t('check.xml.placeMissing'));
    placeFound = { line: FOUND_LINE, exact: true };
    await pressPlace();
    expect(target.textContent).not.toContain(i18n.t('check.xml.placeMissing'));
  });

  it('has no finding to go back to once the invoice is checked again', async () => {
    await withFinding();
    await pressPlace();
    expect(buttonOf(i18n.t('check.xml.back'))).toBeDefined();
    answers.push({ kind: 'checked', id: ID, check: result('invoice.xml') });
    await chooseProfile('en16931');
    expect(buttonOf(i18n.t('check.xml.back'))).toBeUndefined();
  });

  it('is searched by the key wherever the focus is, but not while covered', async () => {
    const press = (): boolean =>
      window.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'f', code: 'KeyF', ctrlKey: true, cancelable: true }),
      );
    covered = true;
    flushSync();
    expect(press()).toBe(true);
    await waited();
    expect(target.querySelector('input')).toBeNull();
    covered = false;
    component?.toggleDocument();
    flushSync();
    expect(press()).toBe(false);
    await waited();
    expect(tree()).not.toBeNull();
    expect(document.activeElement?.tagName).toBe('INPUT');
  });

  it('numbers an element the document has several of', async () => {
    repeated = [place];
    await withFinding();
    await waited();
    expect(buttonOf('ID 1')).toBeDefined();
  });

  it('leads back by Escape where the XML cannot be shown', async () => {
    if (component !== undefined) {
      void unmount(component);
    }
    tooMany = true;
    component = mount(InvoiceCheck, {
      target,
      props: {
        id: ID,
        initial: {
          ...result('invoice.xml'),
          schemaFindings: [{ code: 'cvc-1', message: 'Wrong.', location: place }],
        },
        ondraft: () => Promise.resolve(undefined),
      },
    });
    flushSync();
    await pressPlace();
    expect(target.textContent).toContain((200_000).toLocaleString(i18n.notation));
    const button = buttonOf('ID');
    const escape = async (): Promise<void> => {
      button?.blur();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true }));
      await waited();
    };
    await escape();
    expect(document.activeElement).toBe(button);
    // Hidden, the document has nothing to lead back from.
    component?.toggleDocument();
    flushSync();
    await escape();
    expect(document.activeElement).not.toBe(button);
  });

  it('leads to a place pressed while the XML is still read', async () => {
    if (component !== undefined) {
      void unmount(component);
    }
    let read: (value: unknown) => void = () => undefined;
    xmlRead = new Promise((resolve) => {
      read = resolve;
    });
    component = mount(InvoiceCheck, {
      target,
      props: {
        id: ID,
        initial: {
          ...result('invoice.xml'),
          schemaFindings: [{ code: 'cvc-1', message: 'Wrong.', location: place }],
        },
        ondraft: () => Promise.resolve(undefined),
      },
    });
    flushSync();
    await pressPlace();
    expect(tree()).toBeNull();
    read(undefined);
    await waited();
    expect(document.activeElement).toBe(tree());
    expect(target.querySelector('[aria-selected="true"]')?.textContent).toContain('ID');
  });

  it('shows the XML again where it was hidden', async () => {
    await withFinding();
    component?.toggleDocument();
    await settled();
    expect(tree()).toBeNull();
    buttonOf('ID')?.click();
    await settled();
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
    expect(tree()).not.toBeNull();
    expect(document.activeElement).toBe(tree());
  });
});

describe('InvoiceCheck in its tab', () => {
  it('shows the result it was opened with, and names its file', () => {
    expect(target.textContent).toContain(result('invoice.xml').fileName);
    expect(openName).toBe('invoice.xml');
  });

  it('checks again as another profile, by its identifier', async () => {
    answers.push({ kind: 'checked', id: ID, check: result('invoice.xml', 'xrechnung') });
    await chooseProfile('xrechnung');
    expect(checkedAgain).toEqual([{ check: ID, profile: 'xrechnung' }]);
    expect(selectIn(target).value).toBe('xrechnung');
  });

  it('keeps the result before, with the reason, where a check again is refused', async () => {
    answers.push({ kind: 'refused', refusal: { reason: 'internal' } });
    await chooseProfile('xrechnung');
    expect(target.querySelector('[role="alert"]')).not.toBeNull();
    expect(target.textContent).toContain('invoice.xml');
  });

  it('lets go of the check when it is closed', () => {
    component?.close();
    flushSync();
    expect(closedChecks).toEqual([ID]);
    expect(openName).toBeUndefined();
  });
});
