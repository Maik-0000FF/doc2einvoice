// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tables of LeaveGuard (leave.ts), row by row.

import { describe, expect, it } from 'vitest';

import { type DraftAtStake, LeaveGuard } from './leave.ts';

/** A draft at stake that records what was done to it, in order. */
function draft(changed: boolean, saves: boolean): { stake: DraftAtStake; done: string[] } {
  const done: string[] = [];
  return {
    done,
    stake: {
      settle: () => {
        done.push('settle');
        return Promise.resolve();
      },
      changed: () => changed,
      ask: () => {
        done.push('ask');
      },
      save: () => {
        done.push('save');
        return Promise.resolve(saves);
      },
    },
  };
}

describe('LeaveGuard', () => {
  it('lets go at once of a draft without changes, after sending what is typed', async () => {
    const { stake, done } = draft(false, true);
    await new LeaveGuard(stake).unlessLost(() => done.push('let go'));
    expect(done).toEqual(['settle', 'let go']);
  });

  it('asks first about a draft with changes, and waits', async () => {
    const { stake, done } = draft(true, true);
    await new LeaveGuard(stake).unlessLost(() => done.push('let go'));
    expect(done).toEqual(['settle', 'ask']);
  });

  it('lets go once the draft is saved', async () => {
    const { stake, done } = draft(true, true);
    const guard = new LeaveGuard(stake);
    await guard.unlessLost(() => done.push('let go'));
    await guard.save();
    expect(done).toEqual(['settle', 'ask', 'save', 'let go']);
  });

  it('keeps the draft where saving was cancelled or failed', async () => {
    const { stake, done } = draft(true, false);
    const guard = new LeaveGuard(stake);
    await guard.unlessLost(() => done.push('let go'));
    await guard.save();
    expect(done).toEqual(['settle', 'ask', 'save']);
  });

  it("lets go without saving on Don't save", async () => {
    const { stake, done } = draft(true, true);
    const guard = new LeaveGuard(stake);
    await guard.unlessLost(() => done.push('let go'));
    guard.discard();
    expect(done).toEqual(['settle', 'ask', 'let go']);
  });

  it('does nothing on Cancel, nor on a later answer', async () => {
    const { stake, done } = draft(true, true);
    const guard = new LeaveGuard(stake);
    await guard.unlessLost(() => done.push('let go'));
    guard.cancel();
    guard.discard();
    expect(done).toEqual(['settle', 'ask']);
  });
});
