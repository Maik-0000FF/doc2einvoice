// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Runs tasks one after the other, in the order they are given.
//
// The application core runs every command on a thread of its own, and which
// of two commands comes first there is left open. Two requests about the
// same thing sent at once (two changes of one place of a draft, settings
// kept twice) could then be carried out in the other order, and the earlier
// one would be what stays. Sent in turn, each request starts only once the
// one before it has been answered.

/** Gives a task its turn: it starts once every task given before has ended. */
export type InTurn = <Result>(task: () => Promise<Result>) => Promise<Result>;

/**
 * A queue of tasks, each started when the one before it ended, whether that
 * one succeeded or failed.
 *
 * | Tasks                                      | Started                       |
 * | ------------------------------------------ | ----------------------------- |
 * | one                                        | at once                       |
 * | a second, given while the first runs       | once the first has ended      |
 * | a second, after the first failed           | once the first has failed     |
 * | a second, given after the first ended      | at once                       |
 */
export function inTurn(): InTurn {
  let last: Promise<unknown> = Promise.resolve();
  return <Result>(task: () => Promise<Result>): Promise<Result> => {
    const run = last.then(task);
    // A failed task is answered to whoever gave it; the queue goes on.
    last = run.catch(() => undefined);
    return run;
  };
}
