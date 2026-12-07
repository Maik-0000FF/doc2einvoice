// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of LeaveGuard (leave.ts), row by row.

import { describe, expect, it } from 'vitest';

import { type DraftAtStake, LeaveGuard } from './leave.ts';

/** What was done, to which draft, in order. */
let done: string[];

/** A draft at stake that records what was done to it. */
function draft(key: number, changed: boolean, saves = true): DraftAtStake {
  return {
    key,
    settle: () => {
      done.push(`settle ${String(key)}`);
      return Promise.resolve();
    },
    changed: () => changed,
    save: () => {
      done.push(`save ${String(key)}`);
      return Promise.resolve(saves);
    },
  };
}

/** A guard that records what it asks about. */
function guarded(): { guard: LeaveGuard; asked: (readonly number[])[] } {
  const asked: (readonly number[])[] = [];
  const guard = new LeaveGuard((keys) => {
    asked.push(keys);
  });
  return { guard, asked };
}
describe('LeaveGuard', () => {
  it('goes on at once where no draft has changes, after sending what is typed', async () => {
    done = [];
    const { guard, asked } = guarded();
    let went = false;
    await guard.unlessLost([draft(1, false), draft(2, false)], () => {
      went = true;
    });
    expect(went).toBe(true);
    expect(done).toEqual(['settle 1', 'settle 2']);
    expect(asked).toEqual([]);
  });

  it('asks once about the drafts with changes, and waits', async () => {
    done = [];
    const { guard, asked } = guarded();
    let went = false;
    await guard.unlessLost([draft(1, true), draft(2, false), draft(3, true)], () => {
      went = true;
    });
    expect(asked).toEqual([[1, 3]]);
    expect(went).toBe(false);
  });

  it('saves the ticked ones in turn, loses the others, and goes on', async () => {
    done = [];
    const { guard, asked } = guarded();
    let went = false;
    await guard.unlessLost([draft(1, true), draft(2, true), draft(3, true)], () => {
      went = true;
    });
    done = [];
    await guard.save([1, 3]);
    expect(done).toEqual(['save 1', 'save 3']);
    expect(went).toBe(true);
    expect(asked.at(-1)).toEqual([]);
  });

  it('stops where one is not saved, and asks again about those left', async () => {
    done = [];
    const { guard, asked } = guarded();
    let went = false;
    await guard.unlessLost([draft(1, true), draft(2, true, false), draft(3, true)], () => {
      went = true;
    });
    done = [];
    await guard.save([1, 2, 3]);
    expect(done).toEqual(['save 1', 'save 2']);
    expect(went).toBe(false);
    expect(asked.at(-1)).toEqual([2, 3]);
  });

  it('saves one row, and goes on once none is left', async () => {
    done = [];
    const { guard, asked } = guarded();
    let went = false;
    await guard.unlessLost([draft(1, true), draft(2, true)], () => {
      went = true;
    });
    await guard.saveOne(1);
    expect(asked.at(-1)).toEqual([2]);
    expect(went).toBe(false);
    guard.discardOne(2);
    expect(went).toBe(true);
    expect(asked.at(-1)).toEqual([]);
  });

  it('keeps a row whose draft is not saved', async () => {
    done = [];
    const { guard, asked } = guarded();
    await guard.unlessLost([draft(1, true, false), draft(2, true)], () => undefined);
    await guard.saveOne(1);
    expect(asked.at(-1)).toEqual([1, 2]);
  });

  it("goes on without saving on Don't save", async () => {
    done = [];
    const { guard } = guarded();
    let went = false;
    await guard.unlessLost([draft(1, true)], () => {
      went = true;
    });
    done = [];
    guard.discard();
    expect(went).toBe(true);
    expect(done).toEqual([]);
  });

  it('does nothing on Cancel, nor on a later answer', async () => {
    done = [];
    const { guard } = guarded();
    let went = false;
    await guard.unlessLost([draft(1, true)], () => {
      went = true;
    });
    guard.cancel();
    guard.discard();
    await guard.save([1]);
    expect(went).toBe(false);
  });
});
