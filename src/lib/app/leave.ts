// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window does before it lets go of drafts: closing the tab of one,
// or closing the window with all of them. Drafts with changes that are not
// saved are asked about first, once for all of them (CloseQuestion.svelte):
// each with a tick that says whether it is saved, and buttons of its own
// that save or discard it at once.

/** A draft at stake, as the window sees it. */
export interface DraftAtStake {
  /** What names the draft to the window. */
  readonly key: number;
  /** Sends what is typed and not sent yet, and waits for every answer. */
  settle(): Promise<void>;
  /** Whether it has changes that are not saved. */
  changed(): boolean;
  /** Saves it; whether it was saved. */
  save(): Promise<boolean>;
}

/**
 * Holds what is to be done once the user answered the question about the
 * drafts with changes.
 *
 * | Drafts                         | `unlessLost(drafts, then)`             |
 * | ------------------------------ | -------------------------------------- |
 * | none with changes, after the   | `then` at once                         |
 * | text typed was sent            |                                        |
 * | some with changes              | those asked about (`ask`); `then`      |
 * |                                | waits for the answer                   |
 *
 * | Answer                         | Done                                     |
 * | ------------------------------ | ---------------------------------------- |
 * | save the ticked ones, all      | `then`; those not ticked are lost        |
 * | saved                          |                                          |
 * | save the ticked ones, one not  | nothing more: the drafts not saved yet   |
 * | saved (dialog cancelled,       | stay asked about                         |
 * | failed)                        |                                          |
 * | save one row, saved            | that row gone; `then` once none is left  |
 * | save one row, not saved        | the rows as they were                    |
 * | discard one row                | that row gone; `then` once none is left  |
 * | don't save                     | `then`, the changes lost                 |
 * | cancel                         | nothing; a later answer does nothing     |
 */
export class LeaveGuard {
  readonly #ask: (keys: readonly number[]) => void;
  #pending: DraftAtStake[] = [];
  #then: (() => void) | undefined;

  /** `ask` shows the question about the drafts named; an empty list ends it. */
  constructor(ask: (keys: readonly number[]) => void) {
    this.#ask = ask;
  }

  /** Does `then`, which lets go of the drafts, unless the user is asked first. */
  async unlessLost(drafts: readonly DraftAtStake[], then: () => void): Promise<void> {
    for (const draft of drafts) {
      await draft.settle();
    }
    const changed = drafts.filter((draft) => draft.changed());
    if (changed.length === 0) {
      then();
      return;
    }
    this.#pending = changed;
    this.#then = then;
    this.#askPending();
  }

  /** The user said to save the drafts named, and to lose the others. */
  async save(keys: readonly number[]): Promise<void> {
    const then = this.#then;
    for (const draft of this.#pending.filter((each) => keys.includes(each.key))) {
      if (!(await draft.save())) {
        this.#askPending();
        return;
      }
      this.#pending = this.#pending.filter((each) => each !== draft);
    }
    this.#end();
    then?.();
  }

  /** The user said to save the draft named now. */
  async saveOne(key: number): Promise<void> {
    const draft = this.#pending.find((each) => each.key === key);
    if (draft === undefined) {
      return;
    }
    if (await draft.save()) {
      this.#drop(key);
    } else {
      this.#askPending();
    }
  }

  /** The user said to lose the changes of the draft named. */
  discardOne(key: number): void {
    this.#drop(key);
  }

  /** The user said to go on without saving. */
  discard(): void {
    const then = this.#then;
    this.#end();
    then?.();
  }

  /** The user cancelled: nothing is done, now or later. */
  cancel(): void {
    this.#end();
  }

  #drop(key: number): void {
    this.#pending = this.#pending.filter((each) => each.key !== key);
    if (this.#pending.length > 0) {
      this.#askPending();
      return;
    }
    const then = this.#then;
    this.#end();
    then?.();
  }

  #askPending(): void {
    if (this.#then !== undefined) {
      this.#ask(this.#pending.map((each) => each.key));
    }
  }

  #end(): void {
    this.#pending = [];
    this.#then = undefined;
    this.#ask([]);
  }
}
