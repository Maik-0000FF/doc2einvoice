// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What leads from the work into the document beside it and back again: from a
// finding of a check, from a value a draft does not hold, or from a field of a
// draft, to its place in the XML (DocumentPane.svelte). The XML is asked for
// once, at the first need.
//
// | Done                                    | Afterwards                     |
// | --------------------------------------- | ------------------------------ |
// | a place shown                           | the XML stands open, also      |
// |                                         | where it was hidden or folded, |
// |                                         | at the line of that place, the |
// |                                         | focus on it                    |
// | one the XML does not have, or not       | the same, or the line as it    |
// | exactly                                 | was, and `missed` says so      |
// | another place before the first is shown | the last one asked for         |
// | led back                                | where that place was shown     |
// |                                         | from                           |
// | the document hidden                     | `missed` is forgotten: shown   |
// |                                         | again, the XML stands at its   |
// |                                         | beginning                      |

import { tick } from 'svelte';

import type { MessageKey } from '#lib/i18n/translate.ts';
import type { XmlOutcome } from '#lib/ipc/bindings/XmlOutcome.ts';
import { documentXml, documentXmlPlace } from '#lib/ipc/document-xml.ts';

/** What the pane of the document does as it is asked. */
export interface ShownDocument {
  readonly reveal: (line: number) => Promise<void>;
  readonly openSearch: (byPointer?: boolean) => Promise<void>;
  readonly showXml: () => Promise<void>;
  readonly focusXml: () => Promise<void>;
  readonly focusBack: () => void;
  readonly holds: (target: EventTarget | null) => boolean;
}

/**
 * The least room of the pane of a document, as the dock takes it: with a PDF its
 * title row holds the switch of the views as well.
 */
export const documentLeast = (hasPdf: boolean): { across: string; down: string } => ({
  across: hasPdf ? 'var(--document-pane-min-width)' : 'var(--xml-pane-min-width)',
  down: 'var(--xml-pane-min-height)',
});

/** What leads back to where a place was shown from. */
export interface WayBack {
  /** What the button that leads back says, such as "Back to the list". */
  readonly label: MessageKey;
  /** What it does, for its hint. */
  readonly hint: MessageKey;
  /** Leads back, and gives the focus to what stands for it where it is gone. */
  readonly go: () => void;
}

/** The work a document stands beside. */
export interface LeadOwner {
  /** The identifier the core holds the document by. */
  readonly id: () => number;
  /** Shows the pane of the document where it is hidden or folded. */
  readonly open: () => Promise<void>;
}

export class DocumentLead {
  /** The pane of the document; none while it is hidden. */
  pane = $state<ShownDocument | null>();
  /** The XML as the core answered; none until it did. */
  xml = $state.raw<XmlOutcome>();
  /** How far the XML has the place looked at last, where it does not have it. */
  missed = $state<'around' | 'none'>();
  /** What leads back to where the last place was shown from. */
  back = $state.raw<WayBack>();

  readonly #owner: LeadOwner;
  #asked: Promise<void> | undefined;

  constructor(owner: LeadOwner) {
    this.#owner = owner;
  }

  /** Asks for the XML, once; settles when it is there, whoever asked first. */
  readonly ask = (): Promise<void> => {
    this.#asked ??= documentXml(this.#owner.id())
      .catch(() => ({ kind: 'internal' }) as const)
      .then((outcome) => {
        this.xml = outcome;
      });
    return this.#asked;
  };

  /**
   * Opens the search of the document, shown first where it is hidden or folded;
   * the XML is read only where that is searched.
   */
  async search(byPointer = false): Promise<void> {
    await this.#owner.open();
    await tick();
    await this.pane?.openSearch(byPointer);
  }

  /**
   * Leads to a place of the XML, which may still be asked for; none found is told
   * as one the XML does not have. `back` leads back from there.
   */
  async show(location: string | Promise<string | null>, back: WayBack): Promise<void> {
    this.back = back;
    this.missed = undefined;
    // The pane first: a large XML takes a while, and is waited for there.
    await this.#owner.open();
    await tick();
    await this.pane?.showXml();
    await this.ask();
    await tick();
    const place = await Promise.resolve(location)
      .then((named) => (named === null ? null : documentXmlPlace(this.#owner.id(), named)))
      .catch(() => null);
    // Another place was asked for meanwhile, or this one is forgotten.
    if (this.back !== back || this.xml?.kind !== 'lines') {
      return;
    }
    if (place === null) {
      this.missed = 'none';
      await this.pane?.focusXml();
      return;
    }
    this.missed = place.exact ? undefined : 'around';
    await this.pane?.reveal(place.line);
  }

  /** The document was hidden. */
  hidden(): void {
    this.missed = undefined;
  }

  /** Nothing leads back any more: what was looked at from is gone. */
  forget(): void {
    this.back = undefined;
    this.missed = undefined;
  }
}
