// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The short names of places in an e-invoice: those the findings of a check are
// about, and those of the values its draft does not hold.

/** What a check found somewhere, by the place it names. */
interface Located {
  readonly location: string;
}

/** The names of the places of findings, by the finding; see `placeNames`. */
export type PlaceNames<Finding extends Located> = ReadonlyMap<Finding, string | undefined>;

/** A step of a place: the name of an element, and its number among its siblings. */
interface Step {
  readonly name: string;
  readonly number: number;
}

/** An element a finding is about, and which of its steps its name has. */
interface Named {
  readonly steps: readonly Step[];
  /** Their positions, from the outermost. */
  shown: readonly number[];
}

/** What parts the element around from the one named. */
const WITHIN = ' › ';

/** A step as a place writes it, without its prefix. */
const written = (step: Step): string => `${step.name}[${String(step.number)}]`;

/** The elements of a place, without what stands on them: `/a[1]/cbc:b[2]/@c`. */
function stepsOf(location: string): Step[] {
  return location.split('/').flatMap((step) => {
    const [, name, number] = /^(?:[^:[\]]+:)?([^:[\]@()]+)\[(\d+)\]$/u.exec(step) ?? [];
    return name === undefined ? [] : [{ name, number: Number(number) }];
  });
}

/** The innermost step not named among those that are; -1 once all are. */
function leftOut(shown: readonly number[]): number {
  let at = shown.at(-1) ?? 0;
  while (shown.includes(at)) {
    at -= 1;
  }
  return at;
}

/**
 * A short name for each place: its element, and before it the nearest one
 * around it that is one of several, with its number, so that the same element
 * of two invoice lines is told apart. An element is one of several where a
 * place counts it as a further one, or where the document says so. Where two
 * elements would carry one name, the elements around them are named too, from
 * the inside out, until they differ.
 *
 * | Places                                       | Names                       |
 * | -------------------------------------------- | --------------------------- |
 * | `/Invoice[1]/Total[1]`                       | `Total`                     |
 * | `/Invoice[1]/Line[1]`, `/Invoice[1]/Line[3]` | `Line 1`, `Line 3`          |
 * | `/Invoice[1]/Line[3]/Item[1]/Name[1]`        | `Line 3 › Name`             |
 * | `/Invoice[1]/Line[1]`, one of several lines  | `Line 1`                    |
 * | `/Invoice[1]/ID[1]/@scheme`                  | `ID`                        |
 * | `/Invoice[1]/ID[1]`,                         | `Invoice › ID`,             |
 * | `/Invoice[1]/Line[1]/ID[1]`                  | `Line › ID`                 |
 * | `/Invoice[1]/Line[3]/Name[1]`,               | `Line 3 › Name`,            |
 * | `/Invoice[1]/Line[3]/Item[1]/Name[1]`        | `Line 3 › Item › Name`      |
 * | `/`, or no place                             | none: the whole document    |
 *
 * @param repeated the places of elements the document has several of
 */
export function placeNames(
  locations: readonly string[],
  repeated: readonly string[] = [],
): (string | undefined)[] {
  const places = locations.map(stepsOf);
  const key = (steps: readonly Step[], upTo: number): string =>
    [...steps.slice(0, upTo).map(written), steps[upTo]?.name ?? ''].join('/');
  const several = new Set([
    ...places.flatMap((steps) =>
      steps.flatMap((step, at) => (step.number > 1 ? [key(steps, at)] : [])),
    ),
    ...repeated.map(stepsOf).map((steps) => key(steps, steps.length - 1)),
  ]);
  const isSeveral = (steps: readonly Step[], at: number): boolean => several.has(key(steps, at));

  // One entry for each element, whatever stands on it.
  const named = new Map<string, Named>();
  const pathOf = (steps: readonly Step[]): string => steps.map(written).join('/');
  for (const steps of places) {
    const end = steps.length - 1;
    const around = steps.findLastIndex((_, at) => at < end && isSeveral(steps, at));
    named.set(pathOf(steps), { steps, shown: [around, end].filter((at) => at >= 0) });
  }
  const nameOf = ({ steps, shown }: Named): string =>
    shown
      .map((at) => {
        const step = steps[at];
        return step === undefined
          ? ''
          : isSeveral(steps, at)
            ? `${step.name} ${String(step.number)}`
            : step.name;
      })
      .join(WITHIN);

  // Each round names one more element of those that share a name: one left out
  // between those named, else the one around them all.
  for (let grown = true; grown;) {
    grown = false;
    const sharing = new Map<string, Named[]>();
    for (const element of named.values()) {
      const name = nameOf(element);
      const others = sharing.get(name);
      if (others === undefined) {
        sharing.set(name, [element]);
      } else {
        others.push(element);
      }
    }
    for (const elements of sharing.values()) {
      if (elements.length < 2) {
        continue;
      }
      const between = elements.filter(({ shown }) => leftOut(shown) > (shown[0] ?? 0));
      for (const element of between.length > 0 ? between : elements) {
        const more = leftOut(element.shown);
        if (more >= 0) {
          element.shown = [...element.shown, more].sort((one, other) => one - other);
          grown = true;
        }
      }
    }
  }
  return places.map((steps) => {
    const own = named.get(pathOf(steps));
    return own === undefined || steps.length === 0 ? undefined : nameOf(own);
  });
}

/**
 * A name with the attribute a place leads to, where it leads to one: values are
 * told apart by it that stand on one element, as the name and the kind of an
 * attached file do.
 *
 * | Place                       | Name   | With it         |
 * | --------------------------- | ------ | --------------- |
 * | `/Invoice[1]/ID[1]/@scheme` | `ID`   | `ID › @scheme`  |
 * | `/Invoice[1]/ID[1]`         | `ID`   | `ID`            |
 * | `/`                         | none   | none            |
 */
export function withAttribute(name: string | undefined, location: string): string | undefined {
  const [attribute] = /@[^/]+$/u.exec(location) ?? [];
  return name === undefined || attribute === undefined ? name : `${name}${WITHIN}${attribute}`;
}

/** The short name of the place of each finding, worked out once for all. */
export function namesOfPlaces<Finding extends Located>(
  findings: readonly Finding[],
  repeated: readonly string[] = [],
): PlaceNames<Finding> {
  const names = placeNames(
    findings.map((finding) => finding.location),
    repeated,
  );
  return new Map(findings.map((finding, at) => [finding, names[at]]));
}

/**
 * What tells places in a list apart, in their order: each with which of its own
 * kind it is. A place is named without namespaces, so that two elements beside
 * each other may have the same one.
 *
 * | The places        | Told apart by           |
 * | ----------------- | ----------------------- |
 * | `/a[1]`, `/b[1]`  | `/a[1] 1`, `/b[1] 1`    |
 * | `/a[1]`, `/a[1]`  | `/a[1] 1`, `/a[1] 2`    |
 */
export function keysOfPlaces(places: readonly string[]): string[] {
  const counts = new Map<string, number>();
  return places.map((place) => {
    const count = (counts.get(place) ?? 0) + 1;
    counts.set(place, count);
    return `${place} ${String(count)}`;
  });
}
