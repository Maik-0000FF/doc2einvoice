<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script module lang="ts">
  /** How the user gave up what was typed: Escape, or the shown value typed again. */
  export type RevertedBy = 'escape' | 'unchanged';
</script>

<script lang="ts" generics="Reason">
  // The one text field of the interface. It shows the value its owner holds.
  // What is typed is reported when the field is left or Enter is pressed, and
  // once the owner has answered, the field shows what the owner holds then:
  // the text if the owner took it over, the old value if not. Escape brings
  // the value of the owner back, or while the field waits the text it sent,
  // and reports only that the typing was given up.
  //
  // What the user is typing is never overwritten: a value the owner sets
  // meanwhile is shown once the field is left alone.
  //
  // The field waits for one report at a time: the one sent last, until it is
  // answered or a later report takes its place. An answer to any other
  // report is left alone. What is sent stays sent: Escape gives up only what
  // is typed and not sent yet. Given what to say of a value taken (`taken`),
  // the field shows at its end what became of that report (FieldMark.svelte),
  // in a place it keeps for that, so that nothing moves when the mark comes
  // or goes. The field stays open to the keys meanwhile: typing on is never
  // refused.
  //
  // | What happens                              | The field                                 |
  // | ----------------------------------------- | ----------------------------------------- |
  // | Enter or leaving, a text that reads as a  | reported; it waits for it, the circle at  |
  // | value other than the one shown            | its end                                   |
  // | Enter or leaving, the text as the value   | nothing reported; the value shown, no     |
  // | shows it, nothing waited for              | mark                                      |
  // | Enter or leaving, the value shown typed   | reported as a new report: what is sent    |
  // | back while it waits for another           | stays sent, and this undoes it            |
  // | Enter or leaving, the text it waits for   | nothing reported again                    |
  // | already                                   |                                           |
  // | the answer to what it waits for, taken,   | the value as the owner shows it, a tick   |
  // | not typed in since                        | for a moment, the text said to assistive  |
  // |                                           | technology                                |
  // | the same, reported by Enter, the focus    | as above, and the cursor at the end of    |
  // | still in it                               | the value once it is shown, nothing       |
  // |                                           | selected, so that a key does not type     |
  // |                                           | over it                                   |
  // | the answer to what it waits for, not      | the value of the owner shown, no mark;    |
  // | taken                                     | the owner says why at its place           |
  // | the answer, typed on since, the text now  | the text typed stays, waiting ends, no    |
  // | another                                   | mark                                      |
  // | typed on while it waits and back to the   | as if nothing was typed since: the answer |
  // | text sent                                 | ticks as after Escape                     |
  // | typed while it waits                      | the circle stays until the answer; a tick |
  // |                                           | shown goes                                |
  // | the owner never answers                   | the circle stays: a core that hangs is a  |
  // |                                           | fault of its own, not the field's to mend |
  // | Escape, nothing waited for                | the value of the owner shown, what was    |
  // |                                           | typed given up                            |
  // | Escape while it waits                     | the text sent shown again, still waiting: |
  // |                                           | only what is typed and not sent is given  |
  // |                                           | up, and the answer is shown as any answer |
  // | Escape while it waits, nothing typed      | nothing happens, nothing reported as      |
  // | since                                     | given up                                  |
  // | an answer to a report a later one took    | left alone                                |
  // | the place of                              |                                           |
  // | taken from the page while it waits        | the late answer leaves it alone           |
  // | no `taken` given                          | no mark, nothing said, nothing selected   |
  //
  // Given `nextField`, Enter also moves on to the next field. Where to is
  // named at Enter, as the form stands then:
  //
  // | What happens                              | The focus                                 |
  // | ----------------------------------------- | ----------------------------------------- |
  // | Enter, the owner took the value, the      | on the next field, nothing selected       |
  // | focus still in the field                  |                                           |
  // | Enter, the owner refused it               | stays, to correct it                      |
  // | Enter, nothing typed, or the value as     | on the next field at once, nothing        |
  // | shown                                     | reported                                  |
  // | Enter on a text that cannot be read       | stays                                     |
  // | Enter on the text it waits for already    | on the next field once that is taken      |
  // | the focus taken elsewhere before the      | stays where it went                       |
  // | answer                                    |                                           |
  // | leaving the field, or a suggestion taken  | moves on nowhere                          |
  // | Escape after Enter while it waits         | moves on nowhere                          |
  //
  // It holds one line or several (`FieldLines`, fields.ts). Of several lines it
  // is as high as its text, between the least and the most lines the style
  // gives it, and scrolls beyond, with the bar every area has. All above holds
  // for both but for what Enter does:
  //
  // | What happens                              | A field of several lines                  |
  // | ----------------------------------------- | ----------------------------------------- |
  // | Enter, with Shift or without              | a new line, nothing reported              |
  // | Ctrl+Enter, Command+Enter on macOS        | what Enter does in a field of one line    |
  // | nothing but line breaks and spaces in it, | taken as empty: the value is emptied, or  |
  // | on Ctrl+Enter or leaving                  | nothing reported where it is empty        |
  // | the value holds `\r\n` or `\r`            | shown and compared as `\n`, as the web    |
  // |                                           | view gives it back: no change of its own  |
  // | `asNeeded`, the value comes to hold a     | from one line to several, once nothing is |
  // | line break                                | typed in it; the focus stays in it        |
  // | `asNeeded`, the last line break goes      | stays of several lines until it is drawn  |
  // |                                           | anew: the cursor would be lost with it    |
  // | suggestions given                         | one line, whatever is asked for           |
  // | always, unless disabled                   | its hint ends with what the keys do       |
  // | disabled                                  | as high as its text, however long: it     |
  // |                                           | lets the wheel through, so that it could  |
  // |                                           | not be scrolled; at its least lines where |
  // |                                           | the engine cannot size it by its text     |
  //
  // Given suggestions, it is a combobox (ARIA pattern "combobox" with a
  // "listbox"): it suggests the codes of a list while the user types, in a
  // box over the content (Overlay.svelte), as the model suggests them. What
  // is typed is never changed: a code is written as the list writes it only
  // when the user takes it from the list.
  //
  // | What happens                              | The list                                  |
  // | ----------------------------------------- | ----------------------------------------- |
  // | the user types                            | opens with what matches (suggestions.ts), |
  // |                                           | none marked                               |
  // | the user types, nothing matches           | closed                                    |
  // | ↓ while closed                            | opens, the first one marked               |
  // | ↓ / ↑ while open                          | the next / the one before marked, never   |
  // |                                           | past the first or the last                |
  // | Enter while one is marked                 | it is taken and reported, the list closes |
  // | Enter while none is marked                | what is typed is reported, as without     |
  // | a click on one                            | it is taken and reported; the focus stays |
  // | a press on the row that says to type on,  | nothing: the focus stays in the field,    |
  // | or on the edge of the list                | what is typed stays and is not reported   |
  // | Escape while open                         | closes; what is typed stays               |
  // | Escape while closed                       | the value of the owner comes back, or     |
  // |                                           | the text sent while it waits; the list    |
  // |                                           | stays closed                              |
  // | the field is left                         | closes; what is typed is reported         |
  // | more match than are shown                 | the last row says to type on to narrow it |
  // | always, while open                        | the field names the list and the one marked |
  // | always, while open                        | the hint of the field is not shown: it    |
  // |                                           | would lie over the list                   |
  import { tick } from 'svelte';
  import type { SvelteHTMLElements } from 'svelte/elements';

  import { actionOfKey, keysOf, MAC_OS, type Say } from './actions.ts';
  import { announce } from './announce.ts';
  import { FIELD_MARK_SIZE } from './field-mark.ts';
  import {
    FIELD_VALUE_ATTRIBUTE,
    type FieldLines,
    holdsLineBreak,
    LINE_FEED,
    LINES_ACTIONS,
    NO_SYSTEM_TEXT_HELP,
    REFUSED_ATTRIBUTE,
    RETYPING_ATTRIBUTE,
    TYPING_ATTRIBUTE,
    withLineBreaks,
  } from './fields.ts';
  import FieldMark from './FieldMark.svelte';
  import Overlay from './Overlay.svelte';
  import { keptInView, prepare, suggest, type Suggestion } from './suggestions.ts';
  import { contentChanged, scrollArea } from './scroll-area.ts';
  import TextMenu from './TextMenu.svelte';
  import Tooltip from './Tooltip.svelte';
  import { KEY } from './keys.ts';

  const {
    value,
    id,
    label,
    placeholder,
    hint,
    say,
    disabled = false,
    required = false,
    problem,
    show = (shown: string): string => shown,
    read = (typed: string): { value: string } => ({ value: typed }),
    onrefuse,
    onrevert,
    oncommit,
    suggestions,
    taken,
    nextField,
    refused = false,
    lines = 'one',
  }: {
    value: string;
    /**
     * The codes the field suggests while the user types, the name of their
     * list, and what its last row says where more match than are shown.
     */
    suggestions?:
      | {
          readonly entries: readonly Suggestion[];
          readonly label: string;
          readonly more: string;
        }
      | undefined;
    /** What the field shows while it is empty: an example of the form a value takes. */
    placeholder?: string | undefined;
    /** How the field gets the texts of its menu. */
    say: Say;
    /** What belongs into the field, shown as a hint on hover and focus. */
    hint?: string | undefined;
    disabled?: boolean;
    /**
     * A value is demanded here: said to assistive technology alone. The form
     * marks it at the name of its field; the browser checks nothing of its
     * own, so no `required` attribute is set.
     */
    required?: boolean;
    /**
     * How the value is wrong or missing, as its owner says below the field:
     * its frame shows it in the colour of that tone (states.css), and
     * assistive technology hears that it is invalid. None for a sound value.
     */
    problem?: 'warning' | 'danger' | undefined;
    /**
     * How the value of the owner is shown, as the user reads it; the value
     * itself if not given.
     */
    show?: (value: string) => string;
    /**
     * How what the user typed is read as a value of the owner: the value, or
     * why it cannot be read. Taken as it is if not given.
     */
    read?: (typed: string) => { value: string } | { refused: Reason };
    /** Reports why a typed text cannot be read; nothing is reported to `oncommit` then. */
    onrefuse?: (reason: Reason) => void;
    /**
     * Reports that the user gave up what was typed, and how: Escape, or the
     * shown value typed again and left or confirmed. Escape while the field
     * waits shows the text sent, not the value of the owner: what is sent
     * stays sent.
     */
    onrevert?: (how: RevertedBy) => void;
    /**
     * Reports a value; the field waits until the owner has answered, and
     * learns from the answer whether the owner took it.
     */
    oncommit: (value: string) => Promise<boolean>;
    /**
     * What is said to assistive technology once the owner took a value, as
     * "Taken"; given it, the field shows what became of a value at its end.
     */
    taken?: string | undefined;
    /**
     * Given, Enter moves on to the next field once the value is taken, as
     * programs for entering data do: called at Enter, it names where to,
     * and what it returns moves the focus there (`nextFieldOf`, fields.ts).
     */
    nextField?: (() => () => boolean) | undefined;
    /** Its owner says why a text of it was refused: Escape takes that back first. */
    refused?: boolean;
    /** How many lines the field holds; one if not given, or given suggestions. */
    lines?: FieldLines;
  } & (
    | {
        /** Lets a visible label name the field (`<label for>`). */
        id: string;
        label?: never;
      }
    | {
        id?: never;
        /** The name of the field for assistive technology, where no label names it. */
        label: string;
      }
  ) = $props();

  const asksForLines = $derived(
    suggestions === undefined &&
      (lines === 'several' || (lines === 'asNeeded' && holdsLineBreak(value))),
  );
  // Whether the field holds several lines. Once it does, it stays so.
  // svelte-ignore state_referenced_locally
  let severalLines = $state(asksForLines);

  // What the field shows of the value of the owner. Every comparison with
  // what is typed is made with this, never with the value itself: a value
  // shown as `1.234,50` and typed again as `1.234,50` is no change.
  const shownValue = $derived(severalLines ? withLineBreaks(show(value), LINE_FEED) : show(value));

  /** How the web view names typing it took back, and typing it did again. */
  const TAKEN_BACK = 'historyUndo';
  const TYPED_AGAIN = 'historyRedo';

  const listId = $props.id();
  // The list of suggestions is open, and which row of it is marked.
  let listOpen = $state(false);
  let marked = $state(-1);
  // None for the moment between the field of one line and that of several.
  let input = $state<HTMLInputElement | HTMLTextAreaElement | null>();
  // One for the life of the field: made anew it would be attached anew.
  const withBar = scrollArea('y');
  let around = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  const prepared = $derived(suggestions === undefined ? [] : prepare(suggestions.entries));

  // `value` is read once here on purpose: the effect below follows it.
  // svelte-ignore state_referenced_locally
  let text = $state(shownValue);
  // The user typed since the field last showed the value of the owner.
  let typed = $state(false);
  /** How a value came to be reported: Enter, leaving the field, or a suggestion taken. */
  type ReportedBy = 'enter' | 'leave' | 'suggestion';

  // The report the field waits for: its number, the text it sent, and
  // whether the field was typed in since. None while it waits for nothing.
  let waiting = $state<{
    readonly report: number;
    text: string;
    // What was reported for that text: the empty text for line breaks alone.
    readonly meant: string;
    typedOn: boolean;
    // Where Enter moves on to once the value is taken, if it was pressed.
    moveOn: (() => boolean) | undefined;
  }>();
  let reports = 0;
  // Whether the web view can do typing again that was taken back in the field:
  // it ends with the next thing typed, and once the field shows its value.
  let retyping = $state(false);
  // Whether the field holds typing that is not sent: undoing takes that back
  // first. Typed back to what it shows or sent, it holds none.
  const holdsTyping = $derived(
    typed && (waiting === undefined ? text !== shownValue : waiting.typedOn),
  );
  // The field is gone from the page: a late answer leaves it alone.
  let gone = false;
  let markView = $state<{ showTaken: () => void; hide: () => void }>();

  $effect(() => () => {
    gone = true;
  });

  $effect(() => {
    if (!typed) {
      text = shownValue;
    }
  });

  $effect(() => {
    if (!asksForLines || severalLines || typed) {
      return;
    }
    const focused = document.activeElement === input;
    severalLines = true;
    if (focused) {
      void tick().then(() => {
        input?.focus();
      });
    }
  });

  // The bar of the field follows its text, which is no element of its own,
  // once the text is drawn.
  $effect(() => {
    // Read so that every change of the text counts, also to none.
    void text.at(0);
    if (!severalLines) {
      return;
    }
    void tick().then(() => {
      if (!gone && input) {
        contentChanged(input);
      }
    });
  });

  function showValue(): void {
    text = shownValue;
    typed = false;
    retyping = false;
  }

  // The report the field waits for, where it is still this one and the
  // field still on the page; read anew after each wait.
  function waitingFor(report: number): typeof waiting {
    return !gone && waiting?.report === report ? waiting : undefined;
  }

  // Whether the field is still on the page and not typed in since it last
  // showed the value of the owner; read anew after each wait.
  function settledSinceShown(): boolean {
    return !gone && !typed;
  }

  // Moves the focus on where Enter named it, while the focus is still in
  // the field: where the user went elsewhere meanwhile, it stays there.
  function moveOnFrom(moveOn: (() => boolean) | undefined): boolean {
    return moveOn !== undefined && document.activeElement === input && moveOn();
  }

  async function commit(by: ReportedBy, moveOn?: () => boolean): Promise<void> {
    if (!typed) {
      moveOnFrom(moveOn);
      return;
    }
    // Line breaks and spaces alone cannot be seen in a field of several lines,
    // and the core takes no such text: it stands for an empty field.
    const meant = severalLines && text.trim() === '' ? '' : text;
    if (meant === waiting?.meant) {
      // The same once more, though line breaks were typed that mean nothing:
      // the answer is that to what stands in the field now.
      waiting.text = text;
      waiting.typedOn = false;
      if (moveOn !== undefined) {
        waiting.moveOn = moveOn;
      }
      return;
    }
    // What is sent stays sent: while the field waits, the value shown is
    // about to give way to the text sent, so typing it back is a change.
    if (waiting === undefined && meant === shownValue) {
      typed = false;
      retyping = false;
      onrevert?.('unchanged');
      moveOnFrom(moveOn);
      return;
    }
    const result = read(meant);
    if ('refused' in result) {
      // What cannot be read stays in the field, to be corrected.
      onrefuse?.(result.refused);
      return;
    }
    reports += 1;
    const report = reports;
    waiting = { report, text, meant, typedOn: false, moveOn };
    markView?.hide();
    let took = false;
    try {
      took = await oncommit(result.value);
    } catch {
      // The owner says why at its own place; the field shows its value.
    }
    await tick();
    const answered = waitingFor(report);
    if (answered === undefined) {
      return;
    }
    waiting = undefined;
    if (text !== answered.text) {
      return;
    }
    showValue();
    if (!took || answered.typedOn) {
      return;
    }
    if (taken !== undefined) {
      markView?.showTaken();
      announce(taken);
    }
    // Moved on where Enter asked for it; else the cursor stands at the end
    // of the value once it is shown as the owner shows it, which may have
    // written it anew.
    if (moveOnFrom(answered.moveOn)) {
      return;
    }
    const field = input;
    if (
      by === 'enter' &&
      taken !== undefined &&
      field instanceof HTMLElement &&
      document.activeElement === field
    ) {
      await tick();
      if (settledSinceShown()) {
        field.setSelectionRange(field.value.length, field.value.length);
      }
    }
  }

  // What the list suggests for what is typed.
  const found = $derived(suggest(prepared, typed ? text : ''));
  const shownList = $derived(listOpen && found.items.length > 0);

  function closeList(): void {
    listOpen = false;
    marked = -1;
  }

  // Takes a suggestion: its code as the list writes it, reported at once.
  function take(code: string): void {
    text = code;
    typed = true;
    closeList();
    void commit('suggestion');
  }

  // The marked row stays in view of the list, which scrolls past a dozen
  // rows: it is scrolled to where the row is wholly seen, as the model keeps
  // the chosen row in view.
  $effect(() => {
    const box: HTMLElement | null | undefined = list;
    const row = marked >= 0 && shownList ? box?.children.item(marked) : null;
    if (!(box instanceof HTMLElement) || !(row instanceof HTMLElement)) {
      return;
    }
    box.scrollTop = keptInView(box.scrollTop, box.clientHeight, row.offsetTop, row.offsetHeight);
  });

  // The keys of the list; true where the key was the list's to take.
  function listKey(event: KeyboardEvent): boolean {
    if (suggestions === undefined) {
      return false;
    }
    const last = found.items.length - 1;
    switch (event.key) {
      case KEY.ArrowDown:
        if (!listOpen) {
          listOpen = true;
          marked = last >= 0 ? 0 : -1;
        } else {
          marked = Math.min(marked + 1, last);
        }
        return true;
      case KEY.ArrowUp:
        if (listOpen) {
          marked = Math.max(marked - 1, 0);
        }
        return listOpen;
      case KEY.Enter: {
        const chosen = shownList && marked >= 0 ? found.items[marked] : undefined;
        if (chosen !== undefined) {
          take(chosen.code);
          return true;
        }
        closeList();
        return false;
      }
      case KEY.Escape:
        if (shownList) {
          closeList();
          return true;
        }
        return false;
      default:
        return false;
    }
  }

  function oninput(event: Event & { currentTarget: HTMLInputElement | HTMLTextAreaElement }): void {
    text = event.currentTarget.value;
    typed = true;
    const inputType = event instanceof InputEvent ? event.inputType : undefined;
    retyping = inputType === TAKEN_BACK || (retyping && inputType === TYPED_AGAIN);
    // Only what stands in the field counts: typed back to the text sent,
    // it is as if nothing was typed since, as after Escape.
    if (waiting !== undefined) {
      waiting.typedOn = text !== waiting.text;
    }
    markView?.hide();
    listOpen = suggestions !== undefined;
    marked = -1;
  }

  function onblur(): void {
    closeList();
    void commit('leave');
  }

  function onkeydown(event: KeyboardEvent): void {
    if (listKey(event)) {
      event.preventDefault();
      return;
    }
    if (event.key === KEY.Enter) {
      if (severalLines && actionOfKey(LINES_ACTIONS, event) !== 'apply') {
        // The web view begins the line.
        return;
      }
      event.preventDefault();
      // Where it moves on to is named now, as the form stands at Enter.
      void commit('enter', nextField?.());
    } else if (event.key === KEY.Escape) {
      event.preventDefault();
      // Only what is typed and not sent is given up: while the field
      // waits, it shows the text sent again, and its answer is shown as
      // any answer is. The list closes first: the text set back would
      // otherwise open it with what matches that text.
      closeList();
      markView?.hide();
      if (waiting === undefined) {
        showValue();
        onrevert?.('escape');
      } else if (waiting.typedOn || waiting.moveOn !== undefined) {
        // Escape also keeps Enter from moving on once the answer is in.
        if (waiting.typedOn) {
          text = waiting.text;
          waiting.typedOn = false;
          onrevert?.('escape');
        }
        waiting.moveOn = undefined;
      }
    }
  }

  // What a field of one line and one of several have in common, said once:
  // all but the element, its lines and its bar.
  const common = $derived({
    'data-control': 'field',
    [FIELD_VALUE_ATTRIBUTE]: '',
    [TYPING_ATTRIBUTE]: holdsTyping ? '' : undefined,
    [RETYPING_ATTRIBUTE]: retyping ? '' : undefined,
    [REFUSED_ATTRIBUTE]: refused ? '' : undefined,
    id,
    'aria-label': id === undefined ? label : undefined,
    'aria-required': required ? true : undefined,
    'aria-invalid': problem === undefined ? undefined : true,
    'data-problem': problem,
    placeholder,
    ...NO_SYSTEM_TEXT_HELP,
    disabled,
    oninput,
    onblur,
    onkeydown,
  } satisfies SvelteHTMLElements['input'] & SvelteHTMLElements['textarea']);
  // The hint of the field, and in one of several lines what its keys do there.
  const wholeHint = $derived(
    severalLines && !disabled
      ? [hint, say('textField.lines', { keys: keysOf(LINES_ACTIONS.apply, say, MAC_OS) ?? '' })]
          .filter((part) => part !== undefined)
          .join('\n')
      : hint,
  );
  const markSize = $derived(
    taken === undefined ? undefined : `var(--icon-size-${FIELD_MARK_SIZE})`,
  );
</script>

{#snippet control(describedBy: string | undefined)}
  {#if severalLines}
    <textarea
      bind:this={input}
      class="control-text-field control-text-field--lines field-box"
      class:control-text-field--marked={taken !== undefined}
      class:control-text-field--whole={disabled}
      style:--field-mark-size={markSize}
      {...common}
      aria-describedby={describedBy}
      value={text}
      {@attach withBar}></textarea>
  {:else}
    <input
      bind:this={input}
      class="control-text-field field-box"
      class:control-text-field--marked={taken !== undefined}
      style:--field-mark-size={markSize}
      {...common}
      type="text"
      role={suggestions === undefined ? undefined : 'combobox'}
      aria-autocomplete={suggestions === undefined ? undefined : 'list'}
      aria-expanded={suggestions === undefined ? undefined : shownList}
      aria-controls={shownList ? listId : undefined}
      aria-activedescendant={shownList && marked >= 0 ? `${listId}-${String(marked)}` : undefined}
      aria-describedby={describedBy}
      value={text}
    />
  {/if}
  <TextMenu field={input ?? undefined} {say} />
  {#if taken !== undefined}
    <FieldMark bind:this={markView} sending={waiting !== undefined} />
  {/if}
{/snippet}

<span class="text-field" class:text-field--lines={severalLines} bind:this={around}>
  {#if wholeHint === undefined}
    {@render control(undefined)}
  {:else}
    <Tooltip text={wholeHint} wide quiet={shownList}>
      {#snippet children(id: string)}{@render control(id)}{/snippet}
    </Tooltip>
  {/if}
  {#if suggestions !== undefined}
    <Overlay
      kind="menu"
      tag="ul"
      open={shownList}
      escape={false}
      onclose={() => {
        // Turned away from, or its field scrolled out of sight: the list
        // closes, and typing opens it again. Escape is the field's own.
        listOpen = false;
      }}
      anchor={input ?? undefined}
      {around}
      bind:element={list}
      id={listId}
      role="listbox"
      aria-label={suggestions.label}
      onpointerdown={(event: PointerEvent) => {
        // A press anywhere in the list keeps the focus in the field: on a
        // suggestion, on the row that says to type on, on the edge.
        event.preventDefault();
      }}
    >
      {#each found.items as item, index (item.code)}
        <!-- The keys stay in the field (aria-activedescendant). -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="{listId}-{String(index)}"
          class="control-suggestion"
          data-control="item"
          role="option"
          aria-selected={index === marked}
          onclick={() => {
            take(item.code);
          }}
          onpointermove={() => {
            marked = index;
          }}
        >
          <span class="text-field__code">{item.code}</span>
          {#if item.name !== undefined}
            <span class="text-field__name">
              {item.name}{#if item.note !== undefined}<span class="text-field__note">
                  {` · ${item.note}`}
                </span>{/if}
            </span>
          {/if}
        </li>
      {/each}
      {#if found.more}
        <li class="text-field__more" role="presentation">{suggestions.more}</li>
      {/if}
    </Overlay>
  {/if}
</span>

<style>
  .text-field {
    position: relative;
    display: block;
  }

  /* The mark of a field of several lines stands at its first line. */
  .text-field--lines {
    --field-mark-top: var(--text-field-lines-mark-top);
    --field-mark-inset-inline-end: var(--text-field-lines-mark-inset);
  }

  /* As high as its text between two bounds; the web view gives it no handle to
     size it by. */
  .control-text-field--lines {
    display: block;
    field-sizing: content;
    resize: none;
    min-height: calc(var(--text-field-lines-least) + var(--text-field-lines-edge));
    max-height: calc(var(--text-field-lines-most) + var(--text-field-lines-edge));
  }

  /* Disabled, it lets the wheel through to the form, so that it could not be
     scrolled: it shows all of its text. An engine that cannot size it by its
     text keeps it at its least lines. */
  .control-text-field--whole {
    max-height: none;
  }

  /* A suggestion as the model lists them: the code in a fixed width on the
     left, its name in quiet ink beside it; marked and under the pointer as
     every row (states.css, kind `item`). */
  .control-suggestion {
    display: flex;
    align-items: center;
    gap: var(--suggestion-gap);
    min-height: var(--suggestion-row-height);
    padding: var(--suggestion-padding);
  }

  .text-field__code {
    font-family: var(--text-field-code-font-family);
  }

  .text-field__name {
    color: var(--color-text-muted);
  }

  /* What is said of a code stands after its name in the accent, as in the
     help of a field. */
  .text-field__note {
    color: var(--color-accent);
  }

  .text-field__more {
    padding: var(--text-field-more-padding);
    color: var(--color-text-muted);
    font-size: var(--text-field-more-font-size);
  }

  /* A field at rest is a box of base.css (`field-box`); focus and disabled
     come from states.css (kind `field`). With a mark, the text keeps clear
     of it. */
  .control-text-field--marked {
    padding-inline-end: calc(
      var(--text-field-mark-inset) + var(--field-mark-size) + var(--text-field-mark-room)
    );
  }
</style>
