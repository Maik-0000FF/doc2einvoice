<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one field of a form: its name above it as its label, the identifier
  // small beside the name and where the value came from on the right; below,
  // the control with its actions beside it, and below that what the owner
  // says of the value. The labels of settings stand on the left instead
  // (SettingsRow.svelte); a field of the form takes the whole width, as its
  // names are long. It reports when the pointer or the focus comes to it;
  // the area of fields reports when they leave (FieldArea.svelte).
  // Where it is given a help, a mark beside the name opens it, and so do the
  // keys of help (field-help.ts) while the focus is in the field; Escape in
  // the help brings the focus back to where it was. Where its value was read at
  // a place that can be shown, another key leads there.
  import type { Snippet } from 'svelte';

  import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';

  import { actionOfKey, MAC_OS } from './actions.ts';
  import type { Hint } from './hint.ts';
  import { fieldActions } from './field-help.ts';
  import FieldHelp from './FieldHelp.svelte';
  import FoundText from './FoundText.svelte';
  import { REQUIRED_MARK } from './fields.ts';
  import OriginMark from './OriginMark.svelte';

  const {
    name,
    found,
    identifier,
    mark,
    meta,
    origin,
    required = false,
    lacking = false,
    onpoint,
    onfocus,
    help,
    onplace,
    control,
    actions,
    children,
  }: {
    /** The visible name, which labels the control. */
    name: string;
    /** Where a search found its query in the name. */
    found?: { readonly start: number; readonly end: number } | undefined;
    /** The identifier of what the field is for, such as `BT-27`. */
    identifier: string;
    /**
     * What the field is found by from outside (`data-field`), such as to
     * give its control the focus once it is drawn.
     */
    mark?: string | undefined;
    /** Where the value came from, such as "read · page 1". */
    meta?: string | undefined;
    /**
     * The origin of the value, where it has one: its mark stands before the
     * meta, which names it in words (OriginMark.svelte).
     */
    origin?: OriginKind | undefined;
    /**
     * A value is demanded here: an asterisk after the name says so, as the
     * legend of the form explains; assistive technology hears it from the
     * control (`aria-required`), so the asterisk is hidden from it.
     */
    required?: boolean;
    /**
     * The value demanded is missing: the asterisk takes the colour of what
     * is still to be done, else that of the name.
     */
    lacking?: boolean;
    /** Reports that the pointer came to the field. */
    onpoint?: () => void;
    /** Reports that the focus came into the field. */
    onfocus?: () => void;
    /** What belongs into the field, opened from a mark beside its name. */
    help?:
      | {
          /** The name of the mark, such as "Help on Invoice number". */
          readonly label: string;
          /** What the mark does, with its keys. */
          readonly hint: Hint;
          readonly paragraphs: readonly string[];
          /** The codes the field takes, each with its name, where it takes codes of a list. */
          readonly codes?: readonly {
            readonly code: string;
            readonly name: string;
            readonly note?: string | undefined;
          }[];
        }
      | undefined;
    /**
     * Shows the place the value was read at, where there is one; given what had
     * the focus, as a button beside one of several values.
     */
    onplace?: ((from: EventTarget | null) => void) | undefined;
    /** The control, given the identifier the name labels. */
    control: Snippet<[string]>;
    /** The actions beside the control. */
    actions?: Snippet;
    /** What is said of the value below the control. */
    children?: Snippet;
  } = $props();

  const id = $props.id();
  const ACTIONS = fieldActions(MAC_OS);

  let root = $state<HTMLElement>();
  let helpOf = $state<{ show: (back?: HTMLElement) => void }>();

  function onkeydown(event: KeyboardEvent): void {
    const action = actionOfKey(ACTIONS, event);
    if (action === 'help' && help !== undefined) {
      event.preventDefault();
      helpOf?.show(event.target instanceof HTMLElement ? event.target : undefined);
    } else if (action === 'place' && onplace !== undefined) {
      event.preventDefault();
      onplace(event.target);
    }
  }
</script>

<!-- The keys of a field reach it from its control. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  bind:this={root}
  class="field"
  data-field={mark}
  onpointerenter={onpoint}
  onfocusin={onfocus}
  {onkeydown}
  role="group"
  aria-labelledby="{id}-name"
>
  <div class="field__head">
    <!-- One line, so that no space comes between the name and the asterisk
         other than its margin. -->
    <!-- prettier-ignore -->
    <label class="field__name" class:field__name--lacking={lacking} id="{id}-name" for={id}><FoundText text={name} {found} />{#if required}<span class="field__required" aria-hidden="true">{REQUIRED_MARK}</span>{/if}</label>
    {#if help !== undefined}
      <FieldHelp
        bind:this={helpOf}
        label={help.label}
        hint={help.hint}
        title={name}
        {identifier}
        paragraphs={help.paragraphs}
        codes={help.codes}
        anchor={root}
      />
    {/if}
    <span class="field__identifier">{identifier}</span>
    {#if meta !== undefined}
      <span class="field__meta">
        {#if origin !== undefined}<OriginMark {origin} />{/if}{meta}
      </span>
    {/if}
  </div>
  <div class="field__row">
    <div class="field__control">{@render control(id)}</div>
    {#if actions !== undefined}
      <div class="field__actions">{@render actions()}</div>
    {/if}
  </div>
  {#if children !== undefined}
    <div class="field__notes">{@render children()}</div>
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--field-gap);
  }

  .field__head {
    display: flex;
    align-items: baseline;
    gap: var(--field-head-gap);
    min-width: 0;
  }

  .field__name {
    color: var(--color-text);
    font-size: var(--field-name-font-size);
    overflow-wrap: anywhere;
  }

  /* The asterisk after the name of a field that demands a value. */
  .field__required {
    margin-left: var(--field-required-margin-left);
  }

  /* The name of a field whose required value is missing, its asterisk with it. */
  .field__name--lacking {
    color: var(--color-required-mark);
  }

  .field__identifier,
  .field__meta {
    flex: none;
    color: var(--color-text-muted);
    font-size: var(--field-identifier-font-size);
  }

  .field__meta {
    display: inline-flex;
    align-items: center;
    gap: var(--field-meta-gap);
    margin-left: auto;
  }

  .field__row {
    display: flex;
    align-items: flex-start;
    gap: var(--field-row-gap);
  }

  .field__control {
    flex: 1;
    min-width: 0;
  }

  .field__actions {
    display: flex;
    flex: none;
    gap: var(--icon-button-gap);
  }

  /* The room of one small note is always kept: the fields stand apart, and
     one that gains or loses a note of a line moves nothing below it. A note
     only read aloud stays at its field, so that it widens nothing. */
  .field__notes {
    position: relative;
    min-block-size: var(--field-note-height);
    display: flex;
    flex-direction: column;
    gap: var(--field-notes-gap);
  }

  /* In a wide form the name stands beside its field, in a column of one
     width; its notes stand below the field. */
  @container form (min-width: 480px) {
    .field {
      display: grid;
      grid-template-columns: var(--field-name-width) minmax(0, 1fr);
      column-gap: var(--field-columns-gap);
    }

    .field__head {
      flex-wrap: wrap;
      align-content: center;
      min-height: var(--field-head-wide-height);
    }

    .field__row,
    .field__notes {
      grid-column: 2;
    }

    .field__meta {
      margin-left: 0;
    }
  }
</style>
