// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window tells for a moment over its content, such as a change just
// undone. This is the one way to do so: whoever has something to tell gives
// its words and its button, and the rest is settled once, here and in
// Toast.svelte and ToastHost.svelte: where it stands, how long, how it looks,
// how it is held and closed, and that it is read aloud.
//
// What belongs where:
//
// | What is to be told                              | Where                   |
// | ----------------------------------------------- | ----------------------- |
// | something done that can be taken back or        | here, with the button   |
// | followed up at once                             | that does it            |
// | something done, nothing to be done about it     | the status bar          |
// | what is wrong with a value, or lacking          | at its field, as long   |
// |                                                 | as it is so             |
// | a failure                                       | a note that stays until |
// |                                                 | it is settled           |
// | a decision without which nothing goes on        | a dialog                |

import { announce } from './announce.ts';
import type { IconDrawing } from './icon.ts';

/** What can be done about what is told, by the one button of the card. */
export interface ToastAction {
  readonly label: string;
  readonly icon?: IconDrawing | undefined;
  readonly run: () => void;
}

/** What is told: a short sentence, and what can be done about it. */
export interface ToastMessage {
  readonly text: string;
  readonly action: ToastAction;
}

// Held whole: a notice is never changed, only replaced by another.
let shown = $state.raw<ToastMessage>();

/** The notice of the window: one at a time, the last one told. */
export const toast = {
  /** What is told now; none while nothing is. */
  get shown(): ToastMessage | undefined {
    return shown;
  },

  /**
   * Tells something, in place of what is told now, and says it to assistive
   * technology.
   */
  tell(message: ToastMessage): void {
    shown = message;
    announce(message.text);
  },

  /**
   * Takes a notice away: the one named, where it is the one shown, or
   * whichever is shown. A notice another one took the place of is gone.
   */
  dismiss(message?: ToastMessage): void {
    if (message === undefined || message === shown) {
      shown = undefined;
    }
  },
};
