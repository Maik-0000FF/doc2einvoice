// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import type { GroupStep } from '#lib/ipc/bindings/GroupStep.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';

import { type StepNames, stepSubject } from './steps.ts';

const NAMES: StepNames = {
  term: (identifier) => `<${identifier}>`,
  section: (step) =>
    step.index === null
      ? step.groupIdentifier
      : `${step.groupIdentifier} #${String(step.index + 1)}`,
};

const LINE: GroupStep = { group: 25, groupIdentifier: 'BG-25', index: 1 };
const ITEM: GroupStep = { group: 31, groupIdentifier: 'BG-31', index: null };
const SELLER: GroupStep = { group: 4, groupIdentifier: 'BG-4', index: null };

function step(part: Partial<StepView>): StepView {
  return { kind: 'set', place: null, path: [], term: null, ...part };
}

// The table of stepSubject (steps.ts), row by row.
describe('stepSubject', () => {
  it.each<[string, Partial<StepView>, string]>([
    ['a field of the invoice', { term: 'BT-1' }, '<BT-1>'],
    ['a field of a group that stands once', { term: 'BT-27', path: [SELLER] }, '<BT-27>'],
    ['a field deep in an occurrence', { term: 'BT-153', path: [LINE, ITEM] }, '<BT-153>, BG-25 #2'],
    ['a group added', { kind: 'added', path: [LINE] }, 'BG-25 #2'],
    ['an occurrence deleted', { kind: 'discarded', path: [LINE] }, 'BG-25 #2'],
    ['the whole draft', { kind: 'standard' }, ''],
  ])('%s', (_case, part, named) => {
    expect(stepSubject(step(part), NAMES)).toBe(named);
  });
});
