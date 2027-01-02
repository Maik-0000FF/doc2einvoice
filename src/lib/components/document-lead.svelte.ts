// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// What leads from the work into the document beside it and back again: from a
// finding of a check, from a value a draft does not hold, or from a field of a
// draft, to its place in the XML (DocumentPane.svelte), or from a field to a
// place on the pages. The XML is asked for once, at the first need.
//
// | Done                                    | Afterwards                     |
// | --------------------------------------- | ------------------------------ |
// | a place shown                           | the XML stands open, also      |
// |                                         | where it was hidden or folded, |
// |                                         | at the line of that place, the |
// |                                         | focus on it at once            |
// | the same, the focus moved elsewhere     | the line in sight, the focus   |
// | before the XML is there                 | where the user put it          |
// | one the XML does not have, or not       | the same, or the line as it    |
// | exactly                                 | was, and `missed` says so      |
// | another place before the first is shown | the last one asked for         |
// | a place on the pages shown              | the pages in sight, in place   |
// |                                         | of the XML where that is seen  |
// |                                         | alone, scrolled to the place,  |
// |                                         | framed, the focus on them      |
// | the same place once more                | scrolled to it again           |
// | led back, or a place of the XML shown   | the frame is gone              |
// | led back                                | where that place was shown     |
// |                                         | from                           |
// | the document hidden                     | `missed` is forgotten: shown   |
// |                                         | again, the XML stands at its   |
// |                                         | beginning                      |

import { tick } from 'svelte';

import type { MessageKey } from '#lib/i18n/translate.ts';
import type { XmlOutcome } from '#lib/ipc/bindings/XmlOutcome.ts';
import { documentXml, documentXmlPlace } from '#lib/ipc/document-xml.ts';

import type { PageMark } from './base/pdf-view.ts';

/** What the pane of the document does as it is asked. */
export interface ShownDocument {
  readonly reveal: (line: number, focused: boolean) => Promise<void>;
  readonly openSearch: (byPointer?: boolean) => Promise<void>;
  readonly showXml: () => Promise<void>;
  readonly focusXml: () => Promise<void>;
  readonly focusPages: () => Promise<void>;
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

/** A place on the pages that is shown. */
export interface ShownMark {
  readonly place: PageMark;
  /** Tells each time a place is shown from the one before: each is scrolled to. */
  readonly key: string;
}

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
  /** The place on the pages that is framed; none where none is shown. */
  marked = $state.raw<ShownMark>();
  /** What leads back to where the last place was shown from. */
  back = $state.raw<WayBack>();

  readonly #owner: LeadOwner;
  #asked: Promise<void> | undefined;
  #marksShown = 0;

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
    this.marked = undefined;
    // It may fail while the XML is still waited for.
    const named = Promise.resolve(location).catch(() => null);
    // The pane first, and the focus in it: a large XML takes a while, and is
    // waited for there.
    await this.#owner.open();
    await tick();
    await this.pane?.focusXml();
    await this.ask();
    await tick();
    const at = await named;
    const place =
      at === null ? null : await documentXmlPlace(this.#owner.id(), at).catch(() => null);
    // Another place was asked for meanwhile, or this one is forgotten.
    if (this.back !== back) {
      return;
    }
    const focused = this.#hasFocus();
    if (place === null || this.xml?.kind !== 'lines') {
      this.missed = this.xml?.kind === 'lines' ? 'none' : undefined;
      if (focused) {
        await this.pane?.focusXml();
      }
      return;
    }
    this.missed = place.exact ? undefined : 'around';
    await this.pane?.reveal(place.line, focused);
  }

  /** Leads to a place on the pages, framed there. `back` leads back from it. */
  async showOnPage(place: PageMark, back: WayBack): Promise<void> {
    this.back = back;
    this.missed = undefined;
    this.#marksShown += 1;
    this.marked = { place, key: String(this.#marksShown) };
    await this.#owner.open();
    await tick();
    await this.pane?.focusPages();
  }

  /**
   * Whether the focus is still in the document, or nowhere, as where the button
   * that had it was drawn anew with the XML: the user did not move it on.
   */
  #hasFocus(): boolean {
    const active = document.activeElement;
    return active === null || active === document.body || this.pane?.holds(active) === true;
  }

  /** The document was hidden. */
  hidden(): void {
    this.missed = undefined;
  }

  /** Nothing leads back any more: what was looked at from is gone. */
  forget(): void {
    this.back = undefined;
    this.missed = undefined;
    this.marked = undefined;
  }
}
