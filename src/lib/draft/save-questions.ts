// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What is asked before a draft is saved, and how it is answered.

/** Whether the history is saved with a draft; none where that is cancelled. */
export interface HistoryAnswer {
  /** The history goes into the draft file. */
  readonly withHistory: boolean;
  /** The same is to be done from now on, without asking. */
  readonly always: boolean;
}

/** Why it is asked before saving over a draft file: what that would lose. */
export type OverwriteLoss = 'changes' | 'history';

/** The draft file asked about before it is saved over. */
export interface OverwriteAsked {
  readonly name: string;
  readonly loses: OverwriteLoss;
}

/** What the user answers to that. */
export type OverwriteAnswer = 'overwrite' | 'saveAs' | 'cancel';
