// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How the groups of the ribbon give way where its row is too narrow for
// every button (RibbonRow.svelte): as little as it takes, one button at a
// time. The buttons keep their width; what is not shown stays in reach in
// the list of its group, or in the menu at the end of the row.
//
// 1. The group that shows the most buttons hands over its last one. Among
//    groups that show as many, the one that stays the shortest (`stays`)
//    does, and the rightmost of equals.
// 2. A group left with one button of several becomes one button that opens
//    its list. A group of a single button keeps it: a list would hold
//    nothing else.
// 3. Where one button for each group is still too much, the last groups go
//    into the menu at the end of the row, as few as it takes; the others
//    have the room that frees.
//
// | Groups (buttons of 70, gap 4, 10 between groups) | Room | Shown           |
// | ------------------------------------------------ | ---- | --------------- |
// | 3 and 2 buttons                                  | 372  | all             |
// | the same                                         | 371  | 2 and 2         |
// | the same, the second stays longer                | 297  | list and 2      |
// | the same, both stay as long                      | 297  | 2 and list      |
// | the same                                         | 223  | list and list   |
// | the same, the menu 30 wide                       | 149  | list, the second in the menu |
// | the same                                         | 109  | both in the menu |
// | 1 button of 200                                  | 199  | in the menu     |
// | none                                             | any  | none            |
// | any, not laid out (every width 0)                | 0    | all             |

/** A group as it is measured, in CSS pixels. */
export interface GroupSize {
  /** The width of each of its buttons, in their order. */
  readonly buttons: readonly number[];
  /** The width of the one button that opens its list. */
  readonly list: number;
  /** How long it stays among groups that show as many buttons: the higher, the longer. */
  readonly stays: number;
}

/** What lies between the parts of the row, in CSS pixels. */
export interface RowSpacing {
  /** Between two buttons of a group. */
  readonly buttons: number;
  /** Between two groups, the line between them included. */
  readonly groups: number;
  /** The width of the button of the menu at the end of the row. */
  readonly menu: number;
}

/**
 * How a group is shown: its first buttons, the one button that opens its
 * list, or in the menu at the end of the row.
 */
export type GroupFit =
  | { readonly kind: 'buttons'; readonly shown: number }
  | { readonly kind: 'list' }
  | { readonly kind: 'menu' };

const LIST: GroupFit = { kind: 'list' };
const IN_MENU: GroupFit = { kind: 'menu' };

function widthOf(group: GroupSize, fit: GroupFit, spacing: RowSpacing): number {
  if (fit.kind !== 'buttons') {
    return fit.kind === 'list' ? group.list : 0;
  }
  const shown = group.buttons.slice(0, fit.shown);
  return (
    shown.reduce((sum, width) => sum + width, 0) + spacing.buttons * Math.max(0, shown.length - 1)
  );
}

/** Steps 1 and 2: every group in the row, or none where they do not fit even so. */
function withoutMenu(
  groups: readonly GroupSize[],
  room: number,
  spacing: RowSpacing,
): GroupFit[] | undefined {
  const fits = groups.map((group): GroupFit => ({ kind: 'buttons', shown: group.buttons.length }));
  const used = (): number =>
    groups.reduce((sum, group, at) => sum + widthOf(group, fits[at] ?? IN_MENU, spacing), 0) +
    spacing.groups * Math.max(0, groups.length - 1);
  while (used() > room) {
    let next: { at: number; shown: number; stays: number } | undefined;
    for (const [at, group] of groups.entries()) {
      const fit = fits[at];
      if (fit?.kind !== 'buttons' || fit.shown < 2) {
        continue;
      }
      const { shown } = fit;
      if (
        next === undefined ||
        shown > next.shown ||
        (shown === next.shown && group.stays <= next.stays)
      ) {
        next = { at, shown, stays: group.stays };
      }
    }
    if (next === undefined) {
      return undefined;
    }
    fits[next.at] = next.shown === 2 ? LIST : { kind: 'buttons', shown: next.shown - 1 };
  }
  return fits;
}

/** How each group is shown in a row of the given room, by the table above. */
export function fitGroups(
  groups: readonly GroupSize[],
  room: number,
  spacing: RowSpacing,
): readonly GroupFit[] {
  for (let kept = groups.length; kept > 0; kept -= 1) {
    const atEnd = kept === groups.length ? 0 : spacing.groups + spacing.menu;
    const fits = withoutMenu(groups.slice(0, kept), room - atEnd, spacing);
    if (fits !== undefined) {
      return [...fits, ...groups.slice(kept).map(() => IN_MENU)];
    }
  }
  return groups.map(() => IN_MENU);
}
