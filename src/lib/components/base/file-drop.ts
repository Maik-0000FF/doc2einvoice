// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Files dragged onto the window, as from a file manager: the program takes
// none, and refuses them all, everywhere in the window. A web view left to
// itself may open a file dropped on it in place of the page it shows, or a
// text field may take the file for its path. Text dragged within the
// window, as words selected on a page of a PDF into a field, is no file and
// is left to the engine, which drops it where text is taken.

/**
 * What the data of a drag names among its kinds where it carries files, as
 * the standard of drag and drop has it.
 */
const FILES_KIND = 'Files';

/** The events of a drag over the window that end in what it carries being dropped. */
const DRAG_EVENTS = ['dragenter', 'dragover', 'drop'] as const;

/**
 * Whether a drag carries files, by the kinds its data names.
 *
 * | The kinds of the data                    | Carries files |
 * | ---------------------------------------- | ------------- |
 * | `Files`, alone or among others           | yes           |
 * | text alone, as `text/plain`              | no            |
 * | none                                     | no            |
 * | no data at all                           | no            |
 */
export function carriesFiles(data: Pick<DataTransfer, 'types'> | null | undefined): boolean {
  return data?.types.includes(FILES_KIND) === true;
}

/**
 * Refuses every file dragged onto the window, wherever it is dropped.
 * Returns what stops it.
 *
 * To refuse a drop, the drag over the place is taken from the engine and
 * said to have no effect there: taking it alone would allow the drop. The
 * drop itself is taken from the engine too, for an engine that drops all
 * the same. The window hears the drag before what lies under the pointer
 * does: a text field would else take the file first.
 *
 * | What is dragged, and where               | The drag                      |
 * | ---------------------------------------- | ----------------------------- |
 * | a file, anywhere in the window           | refused: the pointer shows no |
 * |                                          | drop, and nothing is opened   |
 * | a file over a text field                 | refused as anywhere: nothing  |
 * |                                          | is written into the field     |
 * | a file together with text                | refused: it carries a file    |
 * | text alone, as selected words of a page  | left to the engine            |
 * | a link, as dragged from another program  | left to the engine: it        |
 * |                                          | carries no file. The web view |
 * |                                          | is kept from going to it      |
 * |                                          | where the window is made      |
 * | a drag without data                      | left to the engine            |
 * | stopped                                  | left to the engine again      |
 */
export function refuseDroppedFiles(): () => void {
  const refuse = (event: DragEvent): void => {
    const data = event.dataTransfer;
    if (data === null || !carriesFiles(data)) {
      return;
    }
    event.preventDefault();
    data.dropEffect = 'none';
  };
  for (const drag of DRAG_EVENTS) {
    window.addEventListener(drag, refuse, { capture: true });
  }
  return () => {
    for (const drag of DRAG_EVENTS) {
      window.removeEventListener(drag, refuse, { capture: true });
    }
  };
}
