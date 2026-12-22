// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The short names of the places the findings of a check are about.

/** A step of a place: the name of an element, and its number among its siblings. */
interface Step {
  readonly name: string;
  readonly number: number;
}

/** What parts the element around from the one named. */
const WITHIN = ' › ';

/** The elements of a place, without what stands on them: `/a[1]/cbc:b[2]/@c`. */
function stepsOf(location: string): Step[] {
  return location.split('/').flatMap((step) => {
    const [, name, number] = /^(?:[^:[\]]+:)?([^:[\]@()]+)\[(\d+)\]$/u.exec(step) ?? [];
    return name === undefined ? [] : [{ name, number: Number(number) }];
  });
}

/**
 * A short name for each place: its element, and before it the nearest one
 * around it that is one of several, with its number, so that the same element
 * of two invoice lines is told apart. Whether an element is one of several is
 * told by the places themselves.
 *
 * | Places                                       | Names                       |
 * | -------------------------------------------- | --------------------------- |
 * | `/Invoice[1]/Total[1]`                       | `Total`                     |
 * | `/Invoice[1]/Line[1]`, `/Invoice[1]/Line[3]` | `Line 1`, `Line 3`          |
 * | `/Invoice[1]/Line[3]/Item[1]/Name[1]`        | `Line 3 › Name`             |
 * | `/Invoice[1]/ID[1]/@scheme`                  | `ID`                        |
 * | `/`, or no place                             | none: the whole document    |
 */
export function placeNames(locations: readonly string[]): (string | undefined)[] {
  const places = locations.map(stepsOf);
  const key = (steps: readonly Step[], upTo: number): string =>
    [
      ...steps.slice(0, upTo).map((step) => `${step.name}[${String(step.number)}]`),
      steps[upTo]?.name ?? '',
    ].join('/');
  const several = new Set(
    places.flatMap((steps) =>
      steps.flatMap((step, at) => (step.number > 1 ? [key(steps, at)] : [])),
    ),
  );
  return places.map((steps) => {
    const last = steps.at(-1);
    if (last === undefined) {
      return undefined;
    }
    const named = (at: number): string => {
      const step = steps[at] ?? last;
      return several.has(key(steps, at)) ? `${step.name} ${String(step.number)}` : step.name;
    };
    const end = steps.length - 1;
    const around = steps.findLastIndex((_, at) => at < end && several.has(key(steps, at)));
    return around < 0 ? named(end) : named(around) + WITHIN + named(end);
  });
}
