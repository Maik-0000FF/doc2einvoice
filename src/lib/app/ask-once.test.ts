// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from 'vitest';

import { AskOnce } from './ask-once.ts';

/** A question answered by the number of times it was asked. */
function counting(): { asking: AskOnce<number>; asked: () => number } {
  let count = 0;
  const asking = new AskOnce(() => {
    count += 1;
    return Promise.resolve(count);
  });
  return { asking, asked: () => count };
}

// The table of AskOnce, row by row.
it('asks each time for work done alone', async () => {
  const { asking } = counting();
  expect(await asking.answer()).toBe(1);
  expect(await asking.answer()).toBe(2);
});

it('asks once for work done together, and anew after it', async () => {
  const { asking } = counting();
  const answers = await asking.together(2, async () => [
    await asking.answer(),
    await asking.answer(),
  ]);
  expect(answers).toEqual([1, 1]);
  expect(await asking.answer()).toBe(2);
});

it('asks nothing where the work asks nothing', async () => {
  const { asking, asked } = counting();
  await asking.together(2, () => Promise.resolve());
  expect(asked()).toBe(0);
});

it('tells whether the answer holds for several', async () => {
  const asking = new AskOnce((several: boolean) => Promise.resolve(several));
  expect(await asking.answer()).toBe(false);
  expect(await asking.together(1, () => asking.answer())).toBe(false);
  expect(await asking.together(2, () => asking.answer())).toBe(true);
  expect(await asking.answer()).toBe(false);
});

it('answers alike while the question is open', async () => {
  const { asking, asked } = counting();
  expect(await Promise.all([asking.answer(), asking.answer()])).toEqual([1, 1]);
  expect(asked()).toBe(1);
});

it('asks anew after work that failed', async () => {
  const { asking } = counting();
  const failing = asking.together(2, async () => {
    await asking.answer();
    throw new Error('not saved');
  });
  await expect(failing).rejects.toThrow('not saved');
  expect(await asking.answer()).toBe(2);
});
