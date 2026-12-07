// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the check shows after a file was asked for, row by row of the table
// beside `show` (InvoiceCheck.svelte), and which check the core is told of.

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
import type { InvoiceCheck as Check } from '#lib/ipc/bindings/InvoiceCheck.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';

import InvoiceCheck from './InvoiceCheck.svelte';

/** What the core answers to the files asked for, one for each, in order. */
const answers: CheckOutcome[] = [];

/** The checks the core was told to let go of, in order. */
const closedChecks: number[] = [];

/** The checks asked to be checked again, with the profile, in order. */
const checkedAgain: { check: number; profile: ProfileKind }[] = [];

vi.mock('#lib/ipc/check-invoice.ts', () => ({
  checkInvoice: (): Promise<CheckOutcome> =>
    Promise.resolve(answers.shift() ?? { kind: 'cancelled' }),
  checkStartFile: (): Promise<CheckOutcome | null> => Promise.resolve(null),
  checkInvoiceAgain: (check: number, profile: ProfileKind): Promise<CheckOutcome> => {
    checkedAgain.push({ check, profile });
    return Promise.resolve(answers.shift() ?? { kind: 'cancelled' });
  },
  closeCheck: (check: number): Promise<void> => {
    closedChecks.push(check);
    return Promise.resolve();
  },
}));

vi.mock('#lib/ipc/recent-files.ts', () => ({
  checkRecent: (): Promise<CheckOutcome> =>
    Promise.resolve(answers.shift() ?? { kind: 'cancelled' }),
}));

/** A result of a check of the file named, as the core describes it. */
function result(fileName: string, profile: ProfileKind = 'en16931'): Check {
  return {
    fileName,
    syntax: 'ubl',
    profile,
    specificationIdentifier: null,
    ruleCoverage: 'notNamed',
    conforms: true,
    schemaFindings: [],
    ruleSets: [],
  };
}

function checked(id: number, fileName: string, profile?: ProfileKind): CheckOutcome {
  return { kind: 'checked', id, check: result(fileName, profile) };
}

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let answered = 0;

/** The check, mounted, with the request for a start file answered. */
async function mounted(): Promise<ReturnType<typeof mount>> {
  const mountedCheck = mount(InvoiceCheck, {
    target,
    props: {
      onanswered: () => {
        answered += 1;
      },
    },
  });
  component = mountedCheck;
  await settled();
  return mountedCheck;
}

async function settled(): Promise<void> {
  await tick();
  await Promise.resolve();
  flushSync();
}

/** Asks for the next file, as the action of the window does. */
async function openNext(check: ReturnType<typeof mount>): Promise<void> {
  (check as unknown as { open: () => void }).open();
  await settled();
}

/** The name of the file whose result is shown, as the result says it. */
function shown(): string {
  return target.textContent;
}

beforeEach(() => {
  target = document.createElement('div');
  document.body.append(target);
  answered = 0;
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
});

describe('InvoiceCheck and the checks the core holds', () => {
  it('lets go of the check shown once another file is checked', async () => {
    answers.push(checked(1, 'first.xml'), checked(2, 'second.xml'));
    const check = await mounted();
    await openNext(check);
    expect(closedChecks).toEqual([]);

    await openNext(check);
    expect(closedChecks).toEqual([1]);
    expect(shown()).toContain('second.xml');
  });

  it('keeps the result shown where its own file is opened again, and answers', async () => {
    answers.push(checked(1, 'invoice.xml'), { kind: 'open', id: 1 });
    const check = await mounted();
    await openNext(check);

    await openNext(check);
    expect(closedChecks).toEqual([]);
    expect(shown()).toContain('invoice.xml');
    // The start page the file was chosen on goes, as after any file checked.
    expect(answered).toBe(2);
  });

  it('keeps the result shown, and the check held, where another file is refused', async () => {
    answers.push(checked(1, 'invoice.xml'), {
      kind: 'refused',
      refusal: { reason: 'notUtf8' },
    });
    const check = await mounted();
    await openNext(check);

    await openNext(check);
    expect(closedChecks).toEqual([]);
    expect(shown()).toContain('invoice.xml');
  });

  it('answers nothing where the dialog is cancelled', async () => {
    const check = await mounted();
    await openNext(check);
    expect(answered).toBe(0);
  });

  it('checks again the check shown, by its identifier', async () => {
    answers.push(checked(7, 'invoice.xml'), checked(7, 'invoice.xml', 'xrechnung'));
    const check = await mounted();
    await openNext(check);

    const control = target.querySelector('select');
    if (control === null) {
      throw new Error('the choice of the profile was not drawn');
    }
    control.value = 'xrechnung';
    // As in a browser, the event rises to the document, where Svelte listens.
    control.dispatchEvent(new Event('change', { bubbles: true }));
    await settled();

    expect(checkedAgain).toEqual([{ check: 7, profile: 'xrechnung' }]);
    expect(closedChecks).toEqual([]);
  });

  it('lets go of the check shown when it is closed', async () => {
    answers.push(checked(3, 'invoice.xml'));
    const check = await mounted();
    await openNext(check);

    (check as unknown as { close: () => void }).close();
    flushSync();
    expect(closedChecks).toEqual([3]);
    expect(shown()).not.toContain('invoice.xml');
  });
});
