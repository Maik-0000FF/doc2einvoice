// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * A question each piece of work may ask, asked only once for all the work
 * done together, as where several drafts are saved at once. It is told
 * whether its answer holds for several, so that it can say so.
 *
 * | Asked                                   | Answered                         |
 * | --------------------------------------- | -------------------------------- |
 * | by work alone                           | by the user, each time           |
 * | first by work done together             | by the user                      |
 * | again by the same work                  | as before, without asking        |
 * | while the question is still open        | as that is answered              |
 * | by work done after it                   | by the user again                |
 */
export class AskOnce<Answer> {
  readonly #ask: (several: boolean) => Promise<Answer>;
  // The answer the work done together shares, once it asked.
  #shared: Promise<Answer> | undefined;
  // The question open now.
  #open: Promise<Answer> | undefined;
  // How much work is done together just now, and whether of several.
  #together = 0;
  #several = false;

  constructor(ask: (several: boolean) => Promise<Answer>) {
    this.#ask = ask;
  }

  /** The answer: that of the user, or the one given to this work before. */
  answer(): Promise<Answer> {
    if (this.#shared !== undefined) {
      return this.#shared;
    }
    this.#open ??= this.#ask(this.#several).finally(() => {
      this.#open = undefined;
    });
    if (this.#together > 0) {
      this.#shared = this.#open;
    }
    return this.#open;
  }

  /** Does work on `count` things whose questions are answered once for all of it. */
  async together<Result>(count: number, work: () => Promise<Result>): Promise<Result> {
    this.#together += 1;
    this.#several ||= count > 1;
    try {
      return await work();
    } finally {
      this.#together -= 1;
      if (this.#together === 0) {
        this.#shared = undefined;
        this.#several = false;
      }
    }
  }
}
