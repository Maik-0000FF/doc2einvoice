// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The check of an invoice in its tab, row by row of the table beside `show`
// (InvoiceCheck.svelte), and which check the core is told of.

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
import type { InvoiceCheck as Check } from '#lib/ipc/bindings/InvoiceCheck.ts';
import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';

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

const ID = 7;

let target: HTMLElement;
let component: { close: () => void } | undefined;
let openName = $state<string>();

async function settled(): Promise<void> {
  await tick();
  await Promise.resolve();
  flushSync();
}

/** Chooses a profile in the result, as the user does. */
async function chooseProfile(profile: ProfileKind): Promise<void> {
  const control = target.querySelector('select');
  if (control === null) {
    throw new Error('the choice of the profile was not drawn');
  }
  control.value = profile;
  // As in a browser, the event rises to the document, where Svelte listens.
  control.dispatchEvent(new Event('change', { bubbles: true }));
  await settled();
}

beforeEach(() => {
  target = document.createElement('div');
  document.body.append(target);
  openName = undefined;
  component = mount(InvoiceCheck, {
    target,
    props: {
      id: ID,
      initial: result('invoice.xml'),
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
    expect(target.querySelector('select')?.value).toBe('xrechnung');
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
