<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Using doc2einvoice

The application does two things: it reads an invoice from a PDF, or an existing
e-invoice, into a draft that is reviewed and corrected in a form and exported as
an e-invoice, and it checks an existing e-invoice.

- [The window](#the-window)
- [Reading an invoice from a PDF](#reading-an-invoice-from-a-pdf)
- [A draft from an e-invoice](#a-draft-from-an-e-invoice)
- [The draft and its form](#the-draft-and-its-form)
- [Changing, adding and deleting](#changing-adding-and-deleting)
- [Exporting the e-invoice](#exporting-the-e-invoice)
- [The PDF beside the form](#the-pdf-beside-the-form)
- [Keys](#keys)
- [Settings](#settings)
- [What is checked](#what-is-checked)
- [Checking an invoice in the window](#checking-an-invoice-in-the-window)
- [Checking invoices on the command line](#checking-invoices-on-the-command-line)
- [Version and help](#version-and-help)
- [Starting with a file](#starting-with-a-file)
- [If the window cannot be shown](#if-the-window-cannot-be-shown)
- [What a result means](#what-a-result-means)
- [Limits](#limits)

## The window

The window starts with the start page: **Open PDF** reads an invoice from a
PDF, **Check e-invoice** checks an e-invoice, and the files opened recently are
listed below, up to ten. A file of the list is opened again by a click; its
menu shows it in its folder or removes it from the list.

At the top stand the **File** menu and the open documents, and below them a
ribbon with two tabs:

| Tab     | Group      | What it holds                                                       |
| ------- | ---------- | ------------------------------------------------------------------- |
| Invoice | File       | the start page, open, save, **Export**, **Check e-invoice**         |
| Invoice | Changes    | undo and redo the changes of the draft                              |
| Invoice | Standard   | the standard the invoice is written for: EN 16931 or XRechnung      |
| Invoice | Tax law    | the tax law the details of the invoice are looked at by             |
| Invoice | Draft      | **Add**: a field or a group for the draft                           |
| View    | Panes      | show or hide the PDF or the document beside the work                |
| View    | History    | show or hide the bar with the changes of the draft                  |
| View    | Marks      | the highlighter and the frame that mark values on the PDF           |
| View    | Form       | show or hide the origins and the differences                        |
| View    | Display    | the size of the whole program, and a fixed-width font in the fields |
| View    | Appearance | switch between light and dark                                       |

The name of a group with several buttons opens a list of all it holds. In a
narrow window the buttons that no longer fit are found there: the group with the
most buttons gives way first, until each group is a single button that opens its
list. The last groups then go into a menu at the end of the ribbon.

The **File** menu also opens the settings and the dialog about the program,
which names its version, its licence and the libraries it contains.

## Reading an invoice from a PDF

1. Choose **Open PDF** and select the file.
2. The draft appears: the pages of the PDF on one side, the form on the other.

The values are read from the text of the PDF. The file itself is not changed,
and nothing leaves the machine.

- A scanned document holds pictures of its pages and no text: it cannot be
  read yet, and the window says so.
- A PDF protected by a password is not opened.
- Where characters of a page were left out, a note above the form says which
  and why: characters that could not be read, characters that do not run
  horizontally, as a watermark does, and characters that repeat one at the
  same place, as bold print drawn twice does.

What was read is a suggestion. Every value has to be reviewed.

**A PDF that contains an e-invoice**, as ZUGFeRD and Factur-X do, is asked about
first: check the e-invoice, create a draft from it, or create one from the
printed text. The same is asked for a file of the list and for one the program is
started with. A way that cannot be taken says why: a scan holds no text to read,
and an e-invoice may be too large for a draft.

Some embedded data cannot be checked. The draft is then created at once, and a
note above it says why:

- The profiles MINIMUM and BASIC WL hold less than EN 16931 requires of an
  invoice.
- ZUGFeRD 1.0 is older than EN 16931.
- Several e-invoices are embedded, or one that is damaged or larger than 32 MiB.

## A draft from an e-invoice

A draft is created from an e-invoice in two ways: by **Create draft** below the
verdict of its check, or by the question asked when a PDF it is embedded in is
opened. It opens in a tab of its own, and the check stays open.

The values are taken over as the e-invoice states them. The draft starts with the
invoice standard the e-invoice names, which can be changed in the draft; as what
it was checked last does not matter. A note above the form says what of the
e-invoice the draft does not hold:

- attachments that are not exported. **Details** says why of each,
- that it is marked as a test,
- lines that sum up other lines: they include the amounts of these already, while
  the draft has all of them as lines of their own. Where the amounts count twice
  then, delete the line or its parts,
- the specification it names, where the export names another,
- how many other details were not taken over. **Details** lists what the draft
  does not hold, up to 500 entries, with their places.

Attachments are exported with the supporting document they belong to, as the
e-invoice holds them. The form names them there, and deleting the document deletes
them with it. An attachment is not exported, among other things, where

- its document has no reference (BT-122): enter one, and it is exported,
- the standard has no place for it, as at an invoice line,
- the standard does not allow its file type,
- its document holds another attachment already, or under XRechnung another
  attachment has the same name.

The whole e-invoice is kept in the draft file. An e-invoice of more than 20 000
values, or with very long texts, can be checked, but no draft is created from it.

Beside the form stands the original document: the XML of the e-invoice and, where it
is embedded in a PDF, the pages of that as well, to be shown as **XML**, **PDF** or
**Both**, as beside the result of a check. The pages come first where they can be
shown; what is chosen is kept for the next draft. The original stays as it was
read: changes of the draft do not show there. The values of the fields are not
marked on the pages, as they were not read there.

Where the e-invoice is embedded in a PDF, some of its values are compared with what
is read on the pages: the numbers of the invoice and of the order, the dates of the
invoice, of the delivery and of the payment, the currency, the VAT and tax
identifiers, the account, and the totals. Where the pages show another value, a note
at the field says so, and its button frames the place on the page; Escape there, or
**Back to the field**, leads back. The status bar counts these notes and lists their
fields. Nothing is changed by itself, and the export is not held up. A note goes once
its value is changed.

That no note shows does not mean that the pages and the e-invoice agree: names,
addresses and lines are not compared, a value may not be found on a page, and a scan
is not read.

A field whose value the e-invoice states has a button that shows it in the XML, and
so does F4 in the field. A field that was changed or emptied leads to what was read
there. Of several values read each has its own button; F4 leads to the first from
the field, and to its own from the row of a value. Escape in the XML, or **Back
to the field**, leads back into the field.

A place in the list of **Details** is a button that leads to it in the XML. Escape
there, or **Back to the list**, opens the list again at that row.

Only one draft of an e-invoice is open at a time. Where the one that is open was
made from another version of the file than the one checked, a note says which of
the two is out of date, and what to close to go on with the current one.

## The draft and its form

The form shows one field for each value, in sections after the business groups
of EN 16931: the invoice itself, the seller, the buyer, each invoice line, and
so on. A group within a group stands in from a line down its side. A section is
opened and closed by its heading, which says how many of its fields hold a
value and how many have a problem.

Each field shows:

- the name of its business term and the identifier of the standard, such as
  `BT-1`,
- where its value came from: read, calculated, entered, added, removed or
  missing, and the page it was found on,
- a mark that opens its help: what belongs into the field, an example, the
  codes it takes, and whether a rule of the profile demands it,
- what keeps its value from going into an invoice, if anything does.

Where a value came from, and the notes on amounts that differ when they are
recalculated and on values the pages of a PDF show otherwise than its e-invoice,
can be hidden in the **View** tab or in the settings. Values calculated or
suggested stay marked all the same, as they do not stand in the PDF, and so does
everything that keeps the draft from becoming an invoice.

Where several different values were read for one field, they are listed below
it, and one of them is taken over by its button.

Above the form stand the file, the profile the invoice is written for, and
whether the draft becomes an invoice. The profile is EN 16931 or XRechnung; what
is demanded changes with it. As long as problems are counted there, the draft
does not become an invoice.

The fields can be filtered: to those with a problem, to those that were changed,
and, in a draft from the printed text, by the page their value stands on. The form
says how many fields the filters hide, and how many of them have a problem.

The form is made of rows, one for each section. A row opens and closes with a
click, and the rows within it with it; closed, it shows its main values and names
what is missing. The three dots at its end add to the section or delete it. Above
the rows stand the number of open fields, which shows them alone when pressed,
the search, a button that opens or closes all rows, and the filters. The search
opens the rows that hold a hit.

## Changing, adding and deleting

**Changing.** Type into a field and press Enter, or leave the field. Escape
brings back the value that stood there. The payment terms, the notes and the
description of an item have several lines, and so has any text whose value holds
a line break: there Enter begins a new line, and Ctrl+Enter (Command+Enter on
macOS) takes what was typed. Numbers and dates are typed and shown in the
notation chosen in the settings; the draft keeps the form of the standard. A
code of a list, such as a country or a currency, is read as its list writes it:
`de` becomes `DE`. A value that was read is never rewritten.

**Undoing.** Every change of a draft can be undone, and done again: a value
typed, a field deleted, restored or added, an occurrence deleted, another
invoice standard or tax law. **Undo** and **Redo** stand in the **Invoice**
tab; the field a change concerned is shown afterwards, with the cursor in it,
and a notification names the change for a moment and takes it back by its
button. Each opens the list of the changes, the newest first: the one chosen
is undone or done again alone, and the later ones stay. Undone, it takes along
those that rest on it, as a value typed in an invoice line that was added. While
a field is typed in, the keys take back the typing first. A draft undone to what
its file holds has nothing unsaved.

**History.** The bar below the form and the PDF shows every change as a tile, in
the order they are applied. A marker between them rolls the draft back and on
again, dragged or by the buttons; new changes go in at the marker, and those
after it are not applied. A double click edits a change. Leaving its field, for
example to look at the XML, ends that, and what is typed then is a new change.
Dragging puts a change at another place, and a right click offers more: a change
suppressed stays in the history without being applied, and one deleted goes with
those that rest on it, which is asked first. Where an edited change is not applied,
a notification says why and applies it by its button; a marker before it moves just
past it. No other change is unsuppressed for it: where it rests on a suppressed
one, a notification says that it could not be applied.

Changes can be named and put into folders, which changes no value. **Rename** in
the menu, or F2, gives a change a name of its own; emptied, the name goes, and
the change is named by what it did again. Several changes are chosen by a click
with Ctrl for each or with Shift for a range, or by Enter with either key.
**Group changes** puts changes next to each other into a folder, which may lie in
another. A click on a folder shows or hides its changes; a change dragged into an
open folder lies in it, and one dragged out of it does not. By the keys, Alt with
an arrow moves a change one place, also past the marker and into an open folder
or out of it. The menu of a folder names it, takes it away with **Ungroup**,
which leaves its changes, selects them, or moves the marker past them. A folder
without a change is gone. Where the history is saved, names and folders are saved
with it.

The history can be saved in the draft file, with the values that stood before
each change: whoever is given the file can read them. Saving asks whether it goes
into the file; **Don't ask again** keeps the answer, which the settings change.
**Save all** asks once for all drafts. Where the history is never saved, the
automatic backup leaves it out as well.

A history that is damaged, comes from a later version of the program or does not
match the saved values is not loaded: the draft opens with its values, and a note
says so. Saving over such a file asks first, as it removes that history; **Save
as** keeps the file as it is. A history too large for the file or for the
automatic backup is left out of it, which a note says.

**Clear history**, by a right click on the buttons of the bar, removes the changes
and the values typed before, and leaves the draft as it is; the next save leaves
none of them in the file. What was read stays in the file, also where another
value took its place, so that it can be restored, and so does the original file
itself. Neither the changes nor the earlier values are ever part of the invoice.

**Restoring.** The button with the arrow brings back what was read at a field
and drops what was entered. It shows only where a value was read.

**Deleting.** The button with the bin deletes the field: its value goes from
the invoice, and the field from the form. It asks first and says what that
means. A value that was read is kept: when the field is added again,
restoring brings the value back. A value that was typed is lost. A field whose
value the invoice needs has no bin: emptied, it stays, marked as missing. To
empty the text of a value without deleting the field, empty it in the field
itself.

**Adding.** **Add** in the ribbon lists the whole invoice: the invoice itself and
each of its groups, with the fields they do not show yet. A group within
another stands under its name, and each invoice line has a list of its own. On
top stand the fields deleted that keep a value read, and the section worked in
last: the one whose field or heading was used last, or that was clicked
anywhere; it is framed. The plus at the heading of a section lists that section
alone.

The field at the top of the menu searches all fields by name or identifier, such
as `BT-10`. Enter adds the one marked. A field that is there already is found as
well, and choosing it leads to it. Of a field every line has, the line worked in
last comes first, then a further line; the others stand behind one entry.

- A group is added with the fields its rules demand, so that a new invoice line
  begins with what every line needs. A field of a group that is not there yet
  brings these along.
- A group counts from the moment it is added: the fields it needs are marked as
  missing until they are filled or the group is deleted, and no invoice is made
  before.
- A group that occurs more than once, such as the invoice lines, takes a
  further one from the same menu. A gap in their count is filled first.
- A field or a group that brings back a value read is named so.

**Deleting a group.** A group the invoice does not need, such as the delivery
address, has a bin at its heading, and so has each occurrence of a group that
occurs more than once, such as any invoice line. The only invoice line and the
only row of the VAT breakdown have none, as every invoice needs one. The bin
deletes the whole group and asks first. The later occurrences move up with all
they hold, also where the last field of one is deleted by itself. Values that
were read are kept: **Add** lists them under **Deleted fields** and puts them
back as the last occurrence, while undoing brings one back to its place.

## Exporting the e-invoice

**Export** in the **Invoice** tab or the **File** menu writes the invoice of the
draft as XML. It is available once the draft becomes an invoice. Before the first
export a notice says what the program does not answer for; it is agreed to once.

1. Choose the format, UBL or CII. The choice is kept for the next export.
2. Look at what the dialog names: what is missing of the e-invoice the draft was
   created from, values that were calculated or suggested, amounts with a changed
   sign, amounts that differ from what their parts make, and values the PDF shows
   otherwise than its e-invoice.
3. Confirm that all values were compared with the original. This is asked at
   every export.
4. Choose **Export**, then a name for the file.

The e-invoice is checked before a name is asked for, against EN 16931 or
XRechnung as the draft is set. One that does not pass is not written, and the
rules it breaks are listed. Warnings do not stop the export.

Some values can be expressed in one of the formats only. The dialog then names
the value, and the other format where the invoice can be written in that one.

An export never overwrites a file: where the name is taken, choose another. The
draft stays as it is, and is not saved by an export.

Export only invoices that you issue yourself: an invoice you received does not
become a valid original invoice. An invoice that was already sent is not replaced,
but corrected by a new document that refers to it.

## The PDF beside the form

The pages are shown beside the form, on the left or on the right; the line
between them moves, and its place is kept. The tools above the pages set the
zoom, to the width of the page, to the whole page or in steps, and go from page
to page.

Two marks show on the pages where a value was found: the highlighter over the
values of the field under the pointer, and a frame around the values of the
field being edited. Both can be switched off, and their colours chosen.

## Keys

Ctrl stands for Command on macOS.

| Key                | Does                                                        |
| ------------------ | ----------------------------------------------------------- |
| Ctrl+O             | read an invoice from a PDF                                  |
| Ctrl+Shift+O       | check an e-invoice, in XML or embedded in a PDF             |
| Ctrl+E             | export the e-invoice                                        |
| Ctrl+B             | show or hide the PDF or the document beside the work        |
| Insert             | open **Add**                                                |
| Ctrl+Shift+L       | open the filters of the form                                |
| Ctrl+F             | search the form, the PDF or the XML                         |
| Arrows, Enter      | in the rows of the form: from row to row, into the fields   |
| Ctrl+,             | open the settings                                           |
| Ctrl+Z             | undo the last change of the draft                           |
| Ctrl+Y             | redo it; Ctrl+Shift+Z as well                               |
| Ctrl+Q             | quit (on macOS, Command+Q of the system)                    |
| Enter, Escape      | in a field: take what was typed, or give it up              |
| Ctrl+Enter         | in a field of several lines: take it; Enter begins a line   |
| F1                 | in a field: open its help (on macOS also Command+?)         |
| F4                 | in a field: show its value in the XML (on macOS with fn)    |
| Ctrl+Plus, Ctrl+-  | the whole program, or in the PDF its pages: larger, smaller |
| Ctrl+0             | the program at 100 %, or in the PDF the width of the page   |
| Alt+Arrows         | in the history: move the change left or right               |
| Page Up, Page Down | in the PDF: the previous, the next page                     |
| Home, End          | in the PDF: the first, the last page                        |
| Arrows, Enter      | in the XML: from line to line, fold and unfold              |
| Escape             | in the document: back to the finding, the list or the field |

The hint of a button names its key. In the ribbon the hint is a card with the name,
the key and what the button does, or why it cannot be used just then.

## Settings

| Page       | Sets                                                                                                                                                                                                              |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| General    | the language, English, German or that of the system, how numbers and dates are written, whether the history of a draft is saved in its file, the backups, and whether, where and how long notifications are shown |
| Appearance | a light or a dark theme, or that of the system, the size of the program, the font in fields, and the marks on the PDF                                                                                             |
| Workspace  | where the PDF stands beside the form and the document beside a check, and what the form shows                                                                                                                     |

## What is checked

An invoice is an XML file in one of the two syntaxes of EN 16931: UBL 2.1 or
UN/CEFACT CII D16B. It is checked in two steps:

1. against the XML Schema of its syntax,
2. against the rules of a profile.

| Profile     | Rules                                                   |
| ----------- | ------------------------------------------------------- |
| `en16931`   | the rules of the European standard EN 16931             |
| `xrechnung` | the rules of EN 16931 and those of the German XRechnung |

The profile is chosen from what the invoice says about itself: its
specification identifier (BT-24). An invoice that names XRechnung is checked as
XRechnung, every other invoice as EN 16931. The profile can be changed.

The [README](../README.md#conformance) states which releases of the rule sets
are used.

## Checking an invoice in the window

1. Choose **Check e-invoice** and select the file: an XML file, or a PDF an
   e-invoice is embedded in.
2. The result is shown in the window.

The result shows:

- the verdict: whether the invoice conforms,
- the file, its syntax and the profile it was checked as,
- the specification the invoice names, and a note if its rules were not
  applied,
- whether the file is valid against the XML Schema,
- for every rule set its version and the date it was published, and the rules
  the invoice does not satisfy.

Each finding names the rule (for example `BR-CO-15`), how serious it is, the
place in the document and the wording of the rule as its publisher wrote it. An
error makes the invoice invalid; a warning or a note does not.

To check the same invoice as another profile, choose it in the list next to
**Checked as**. To edit it, choose **Create draft** below the verdict
([A draft from an e-invoice](#a-draft-from-an-e-invoice)).

The XML that was checked stands beside the result, indented and coloured, to read
and not to change. The two panes are moved, sized and folded as the form and the
PDF of a draft are, in an arrangement of their own; **Document** in the **View**
tab or Ctrl+B hides the document and shows it again.

- The place of a finding is a button: it leads to that element in the XML. Escape
  there, or **Back to the finding**, leads back. Where the XML does not have the
  exact place, a note says so.
- An element folds and unfolds by the mark before it. A long value, as an attached
  file is, and a long tag are shown by their beginning; the three dots show all of
  them.
- Ctrl+F searches the XML, in folded parts too. It leads to the first 5000 places;
  a **+** after their number says that there are more.
- What is selected and copied is copied whole, also where parts of it are folded.
  Values stay exactly as the file writes them.

An XML of more than 200 000 lines is checked, but not shown.

Of an invoice embedded in a PDF the pages can be shown as well: **XML**, **PDF**
or **Both** above the document. Both stand side by side in a pane at least a
fifth wider than high, and one below the other in one that is not wider; in between
they stay as they stood. The line between them moves. Where the pane is too small
for both, one of them is shown until there is room again. A finding always leads to
the XML. Ctrl+F searches the one with the focus, or the only one shown, and
otherwise the XML. The pages are there to be compared by eye: nothing is compared
by the program.

Of a PDF only the embedded e-invoice is checked, not whether the printed pages
show the same. The result says so.

A file that is not an invoice is not checked, and the reason is stated. Nor is
one of the profile MINIMUM or BASIC WL, or in ZUGFeRD 1.0.

## Checking invoices on the command line

The same check runs without a window:

```sh
doc2einvoice check invoice.xml
doc2einvoice check first.xml second.xml invoices/
```

A directory stands for every file in it and below it whose name ends in `.xml`. A
PDF is checked where it is named itself, by the e-invoice embedded in it.

One line is printed per file, followed by the totals:

```text
invoice.xml: conforms (profile: xrechnung, schema violations: 0, errors: 0, warnings: 1, notes: 0)
order.xml: not checked: the document element `Order` is no invoice in UBL or CII
conform: 1, do not conform: 0, not checked: 1
```

| Option              | Effect                                                       |
| ------------------- | ------------------------------------------------------------ |
| `--profile PROFILE` | check every file as this profile instead of the one it names |
| `--findings`        | list the findings of each file below its line, one per line  |
| `--help`            | list the options                                             |

If the rules of the specification an invoice names were not applied, its line
ends with `; the rules of the specification it names were not applied` after
the closing parenthesis. That is the case for a specification whose rules are
not included, and for an XRechnung checked with `--profile en16931`.

With `--findings`, each finding is one line whose fields are separated by tabs:
the severity (or `schema`), the rule, the place in the document and the wording.
A rule that could not be evaluated has one more field, `not evaluated:` with the
error code.

The command ends with a status that scripts can use:

| Status | Meaning                                                                   |
| ------ | ------------------------------------------------------------------------- |
| `0`    | every path led to invoices, and every one of them conforms                |
| `1`    | an invoice does not conform, a path was not checked, or nothing was found |
| `2`    | the command line was not understood                                       |

## Version and help

```sh
doc2einvoice --version
doc2einvoice --help
```

`--version` (or `-V`) prints the name and the version of the program, `--help`
(or `-h`) the commands and options. Both answer without opening a window.
Started without any argument, the program opens its window.

## Starting with a file

```sh
doc2einvoice invoice.xml
```

Started with the name of a file, the program opens its window and that file at
once, as if it had been chosen in the dialog: a PDF or a draft file is opened,
anything else is checked as an e-invoice. That is how a file manager
hands a file over ("Open with"). A file that does not exist or is no invoice is
not checked, and the window states the reason.

The window opens one file. Several names end the program with a usage error;
`doc2einvoice check` checks several files without a window. A file whose name
starts with a hyphen or is `check` follows `--`:

```sh
doc2einvoice -- check
```

## If the window cannot be shown

The window is drawn by a part of the program that runs on its own. If that part
ends, for example because the graphics driver of the system does not work, the
window stays empty and the program cannot be used. It then says so in a dialog
of the operating system and ends when the dialog is closed, with status `1`.

The reason is also written to the error output at once. The program itself
waits for the dialog, however long that takes. A script that starts it has to
read the reason there; waiting for the program to end would not return.

This is noticed on Linux only; on the other systems the window stays empty.

## What a result means

A result is the outcome of a technical validation against the named releases of
the rule sets, and of nothing newer. An invoice that conforms can still be wrong
in content or fail the legal requirements of a country. See the
[disclaimer](../README.md#disclaimer).

## Limits

- An e-invoice is exported as an XML file only, not embedded in a PDF (ZUGFeRD,
  Factur-X).
- A PDF is read from its text only: a scan is not read. A PDF of more than 64
  MiB, of more than 1 000 pages or of more than 2 000 000 characters is not
  read.
- Not every value of an invoice is found on its pages, and a value found can be
  wrong: the draft is a suggestion to review, field by field.
- An invoice embedded in a PDF (ZUGFeRD, Factur-X) is checked by itself: it is not
  compared with the pages that show it.
- Only files in UTF-8 are read, up to 32 MiB, with elements nested up to 256
  levels deep.
- Only the rules of EN 16931 and of XRechnung are included. An invoice that
  names another specification, such as a profile of Factur-X or Peppol BIS
  Billing, is checked against the rules of EN 16931 only, and the result says
  that the rules of the specification it names were not applied. What that
  specification allows beyond EN 16931, as the EXTENDED profile of Factur-X
  does, is then reported as findings.
- If the operating system cannot show the dialog that says the window cannot be
  shown, the program stays open with its empty window until it is closed.
- On Windows the released program has no console. Called from a terminal it
  shows no output there; redirect the output to a file or a pipe.
