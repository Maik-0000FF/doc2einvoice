// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window does before it lets go of the draft held: closing its tab,
// opening another file in its place, or closing the window. A draft with
// changes that are not saved is asked about first (CloseQuestion.svelte).

/** The draft at stake, as the window sees it. */
export interface DraftAtStake {
  /** Sends what is typed and not sent yet, and waits for every answer. */
  settle(): Promise<void>;
  /** Whether a draft is held whose changes are not saved. */
  changed(): boolean;
  /** Asks the user whether to save it first. */
  ask(): void;
  /** Saves it; whether it was saved. */
  save(): Promise<boolean>;
}

/**
 * Holds what is to be done once the user answered the question about the
 * draft.
 *
 * | Draft                          | `unlessLost(then)`                     |
 * | ------------------------------ | -------------------------------------- |
 * | none, or unchanged since read, | `then` at once                         |
 * | saved or opened                |                                        |
 * | with changes not saved, also   | the text sent first, then asked;       |
 * | text typed and not sent yet    | `then` waits for the answer            |
 *
 * | Answer        | Done                                                     |
 * | ------------- | -------------------------------------------------------- |
 * | save, saved   | `then`                                                   |
 * | save, the     | nothing: the draft stays, its changes kept               |
 * | dialog        |                                                          |
 * | cancelled or  |                                                          |
 * | saving failed |                                                          |
 * | don't save    | `then`, the changes lost                                 |
 * | cancel        | nothing; a later answer does nothing either              |
 */
export class LeaveGuard {
  readonly #draft: DraftAtStake;
  #then: (() => void) | undefined;

  constructor(draft: DraftAtStake) {
    this.#draft = draft;
  }

  /** Does `then`, which lets go of the draft, unless the user is asked first. */
  async unlessLost(then: () => void): Promise<void> {
    await this.#draft.settle();
    if (this.#draft.changed()) {
      this.#then = then;
      this.#draft.ask();
      return;
    }
    then();
  }

  /** The user said to save first: goes on only once the draft is saved. */
  async save(): Promise<void> {
    const then = this.#take();
    if (await this.#draft.save()) {
      then?.();
    }
  }

  /** The user said to go on without saving. */
  discard(): void {
    this.#take()?.();
  }

  /** The user cancelled: nothing is done, now or later. */
  cancel(): void {
    this.#then = undefined;
  }

  #take(): (() => void) | undefined {
    const then = this.#then;
    this.#then = undefined;
    return then;
  }
}
