// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { inTurn } from './in-turn.ts';

// A task the case lets end when it wants to, and that notes when it starts.
function task(
  name: string,
  started: string[],
): { run: () => Promise<string>; end: () => void; fail: () => void } {
  let end = (): void => undefined;
  let fail = (): void => undefined;
  return {
    run: () => {
      started.push(name);
      return new Promise((resolve, reject) => {
        end = () => {
          resolve(name);
        };
        fail = () => {
          reject(new Error(name));
        };
      });
    },
    end: () => {
      end();
    },
    fail: () => {
      fail();
    },
  };
}

// Lets the promises that are due settle.
async function settle(): Promise<void> {
  await Promise.resolve();
  await Promise.resolve();
  await Promise.resolve();
}

describe('inTurn', () => {
  it('starts a task given while another runs only once that one has ended', async () => {
    const started: string[] = [];
    const queue = inTurn();
    const first = task('first', started);
    const second = task('second', started);

    const firstDone = queue(first.run);
    const secondDone = queue(second.run);
    await settle();
    expect(started).toEqual(['first']);

    first.end();
    await settle();
    expect(started).toEqual(['first', 'second']);
    second.end();
    await expect(firstDone).resolves.toBe('first');
    await expect(secondDone).resolves.toBe('second');
  });

  it('goes on after a task failed, and answers the failure to its giver', async () => {
    const started: string[] = [];
    const queue = inTurn();
    const first = task('first', started);
    const second = task('second', started);

    const firstDone = queue(first.run);
    const secondDone = queue(second.run);
    await settle();
    first.fail();
    await expect(firstDone).rejects.toThrow('first');
    await settle();
    expect(started).toEqual(['first', 'second']);
    second.end();
    await expect(secondDone).resolves.toBe('second');
  });

  it('starts a task at once when nothing runs', async () => {
    const started: string[] = [];
    const queue = inTurn();
    const first = task('first', started);
    const done = queue(first.run);
    await settle();
    first.end();
    await done;

    const second = task('second', started);
    void queue(second.run);
    await settle();
    expect(started).toEqual(['first', 'second']);
  });
});
