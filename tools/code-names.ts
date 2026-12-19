// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Writes the English names of the codes (src/lib/i18n/codes/en.json) from
// the list of the codes EN 16931 allows, as the European Commission
// publishes it, unpacked by tools/update-code-names.sh. The names are taken
// as the list words them; where it errs, a correction named in
// tools/code-name-corrections.json takes the place of its text.
//
// | Input                                              | Result                         |
// | -------------------------------------------------- | ------------------------------ |
// | a sheet of the list as configured                  | its codes with their names     |
// | a sheet the configuration names, missing           | fails: the list changed form   |
// | a column the configuration names, missing          | fails: the list changed form   |
// | an empty row, or one without a code                | skipped                        |
// | a code twice in a sheet                            | fails                          |
// | a code with an empty name                          | fails                          |
// | a name with runs of white space or a line break    | one space each: the form, not the wording |
// | a code of the core the sheet lacks                 | fails, unless a correction supplies it |
// | a code of the sheet the core does not know         | fails: the versions differ     |
// | a correction whose official text matches the sheet | its corrected text is taken    |
// | a correction whose official text no longer matches | fails: the correction is stale |
// | a correction supplying a code the sheet now has    | fails: the correction is stale |
// | a correction of a code the core does not know      | fails                          |
// | a correction that changes nothing                  | fails                          |
// | a correction named twice                           | fails                          |
//
// Usage: node tools/code-names.ts <directory of the unpacked list>

import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

import { JSDOM } from 'jsdom';

/** Where a list of the interface finds its codes and names in the list of the Commission. */
interface SheetSource {
  /** The name of the sheet. */
  readonly sheet: string;
  /** The heading of the column of the codes. */
  readonly code: string;
  /** The heading of the column of the names: the first so headed right of the codes. */
  readonly name: string;
}

/**
 * The lists of the interface, in the order the file of names holds them,
 * each with its sheet. Countries and currencies are named by the system and
 * so are not among them.
 */
export const SOURCES: Readonly<Record<string, SheetSource>> = {
  invoiceType: { sheet: '1001', code: 'Code', name: 'Name' },
  vatCategory: { sheet: '5305', code: 'Code', name: 'Name' },
  unit: { sheet: 'Unit', code: 'Code', name: 'Name' },
  vatPointDate: { sheet: 'Time', code: '2005 Code', name: 'Value' },
  noteSubject: { sheet: 'Text', code: 'Code', name: 'Code name' },
  paymentMeans: { sheet: 'Payment', code: 'Code', name: 'Code name' },
  allowanceReason: { sheet: 'Allowance', code: 'Code', name: 'Description' },
  chargeReason: { sheet: 'Charge', code: 'Code', name: 'Code name' },
  vatExemptionReason: { sheet: 'VATEX', code: 'CODE', name: 'Code name (english)' },
  // The heading of the codes reads "AES" in the list, not "EAS".
  electronicAddress: { sheet: 'EAS', code: 'AES', name: 'Scheme name' },
  identifier: { sheet: 'ICD', code: 'Code', name: 'Identifier scheme name' },
};

/**
 * What a correction mends: a name the list misspells, a name it cuts off
 * before its end, or a code it lacks.
 */
export type CorrectionKind = 'typo' | 'truncated' | 'missing';

/** A name of the list put right, as tools/code-name-corrections.json names it. */
export interface Correction {
  readonly list: string;
  readonly code: string;
  readonly kind: CorrectionKind;
  /** The text of the list; none where the list lacks the code. */
  readonly official: string | null;
  readonly corrected: string;
  /** Why, and for a code the list lacks, where its name comes from. */
  readonly reason: string;
}

/** The file of the corrections and what it holds. */
export interface Corrections {
  /** The version of the list the corrections were checked against. */
  readonly version: string;
  readonly corrections: readonly Correction[];
}

/** A sheet as rows of cells, each cell its text; a cell left empty is ''. */
export type Sheet = readonly (readonly string[])[];

const SPREADSHEET_NAMESPACE = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main';
const RELATIONSHIP_NAMESPACE =
  'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const WORKBOOK_FILE = 'xl/workbook.xml';
const WORKBOOK_RELATIONS_FILE = 'xl/_rels/workbook.xml.rels';
const SHARED_STRINGS_FILE = 'xl/sharedStrings.xml';
const PACKAGE_DIRECTORY = 'xl';
/** The type of a cell that holds the number of a shared string. */
const SHARED_STRING_TYPE = 's';
/** The type of a cell that holds its text in itself. */
const INLINE_STRING_TYPE = 'inlineStr';
/** The letters that name the columns of a sheet. */
const COLUMN_LETTERS = 26;
const FIRST_COLUMN_LETTER = 'A'.charCodeAt(0);

/** Runs of white space within a name, line breaks included. */
const WHITE_SPACE = /\s+/g;

function parse(text: string): Document {
  return new JSDOM(text, { contentType: 'text/xml' }).window.document;
}

function elements(parent: Document | Element, name: string): Element[] {
  return Array.from(parent.getElementsByTagNameNS(SPREADSHEET_NAMESPACE, name));
}

/** The text of a string of the workbook, its runs of formatting joined. */
function stringText(item: Element): string {
  return elements(item, 't')
    .map((text) => text.textContent)
    .join('');
}

/** The place of a column from its letters: A is 0, Z 25, AA 26. */
function columnOf(reference: string): number {
  const letters = /^[A-Z]+/.exec(reference)?.[0] ?? '';
  return (
    Array.from(letters).reduce(
      (place, letter) => place * COLUMN_LETTERS + letter.charCodeAt(0) - FIRST_COLUMN_LETTER + 1,
      0,
    ) - 1
  );
}

/** Reads every sheet of an unpacked workbook, by its name. */
export function readWorkbook(directory: string): Map<string, Sheet> {
  const read = (file: string) => readFileSync(path.join(directory, file), 'utf8');
  const shared = elements(parse(read(SHARED_STRINGS_FILE)), 'si').map(stringText);
  const targets = new Map(
    Array.from(parse(read(WORKBOOK_RELATIONS_FILE)).getElementsByTagName('Relationship')).map(
      (relation) => [relation.getAttribute('Id'), relation.getAttribute('Target') ?? ''],
    ),
  );
  const sheets = new Map<string, Sheet>();
  for (const sheet of elements(parse(read(WORKBOOK_FILE)), 'sheet')) {
    const target = targets.get(sheet.getAttributeNS(RELATIONSHIP_NAMESPACE, 'id'));
    if (target === undefined) {
      throw new Error(`The sheet "${sheet.getAttribute('name') ?? ''}" has no file.`);
    }
    const file = target.startsWith('/') ? target.slice(1) : path.join(PACKAGE_DIRECTORY, target);
    const rows = elements(parse(read(file)), 'row').map((row) => {
      const cells: (string | undefined)[] = [];
      for (const cell of elements(row, 'c')) {
        const type = cell.getAttribute('t');
        const value = elements(cell, 'v')[0]?.textContent ?? '';
        const inline = elements(cell, 'is')[0];
        cells[columnOf(cell.getAttribute('r') ?? '')] =
          type === SHARED_STRING_TYPE
            ? (shared[Number(value)] ?? '')
            : type === INLINE_STRING_TYPE && inline !== undefined
              ? stringText(inline)
              : value;
      }
      return Array.from(cells, (cell) => cell ?? '');
    });
    sheets.set(sheet.getAttribute('name') ?? '', rows);
  }
  return sheets;
}

/** A name in one form: trimmed, each run of white space one space. */
function tidy(text: string): string {
  return text.replace(WHITE_SPACE, ' ').trim();
}

/** The codes of a sheet with their names, in the order of the sheet. */
export function namesOfSheet(
  sheets: ReadonlyMap<string, Sheet>,
  source: SheetSource,
): Map<string, string> {
  const sheet = sheets.get(source.sheet);
  if (sheet === undefined) {
    throw new Error(`The list has no sheet "${source.sheet}".`);
  }
  const header = sheet.findIndex((row) => row.some((cell) => tidy(cell) === source.code));
  const codeColumn =
    header < 0 ? -1 : (sheet[header]?.findIndex((cell) => tidy(cell) === source.code) ?? -1);
  const nameColumn =
    codeColumn < 0
      ? -1
      : (sheet[header]?.findIndex(
          (cell, column) => column > codeColumn && tidy(cell) === source.name,
        ) ?? -1);
  if (codeColumn < 0 || nameColumn < 0) {
    throw new Error(
      `The sheet "${source.sheet}" has no columns "${source.code}" and "${source.name}".`,
    );
  }
  const names = new Map<string, string>();
  for (const row of sheet.slice(header + 1)) {
    const code = tidy(row[codeColumn] ?? '');
    if (code === '') {
      continue;
    }
    const name = tidy(row[nameColumn] ?? '');
    if (names.has(code)) {
      throw new Error(`The sheet "${source.sheet}" names the code ${code} twice.`);
    }
    if (name === '') {
      throw new Error(`The sheet "${source.sheet}" gives the code ${code} no name.`);
    }
    names.set(code, name);
  }
  return names;
}

/**
 * The names of the codes of the core, by list and in the order of the core,
 * from the names of the list and the corrections. Fails on anything the
 * table at the head of this file calls a failure.
 */
export function namesOfCodes(
  listed: Readonly<Record<string, ReadonlyMap<string, string>>>,
  core: Readonly<Record<string, readonly string[]>>,
  corrections: readonly Correction[],
): Record<string, Record<string, string>> {
  const faults: string[] = [];
  const seen = new Set<string>();
  const corrected = new Map<string, Correction>();
  for (const correction of corrections) {
    const key = `${correction.list} ${correction.code}`;
    const official = listed[correction.list]?.get(correction.code);
    if (seen.has(key)) {
      faults.push(`The correction of ${key} is named twice.`);
    } else if (!(core[correction.list] ?? []).includes(correction.code)) {
      faults.push(`The correction of ${key} names a code the core does not know.`);
    } else if (correction.kind === 'missing' && official !== undefined) {
      faults.push(`The list now names ${key} itself ("${official}"): the correction is stale.`);
    } else if (correction.kind !== 'missing' && official !== correction.official) {
      faults.push(
        `The list names ${key} "${official ?? ''}", not "${correction.official ?? ''}": the correction is stale.`,
      );
    } else if (correction.corrected === correction.official) {
      faults.push(`The correction of ${key} changes nothing.`);
    }
    seen.add(key);
    corrected.set(key, correction);
  }
  const names: Record<string, Record<string, string>> = {};
  for (const [list, codes] of Object.entries(core)) {
    const fromList = listed[list] ?? new Map<string, string>();
    for (const code of fromList.keys()) {
      if (!codes.includes(code)) {
        faults.push(`The list names ${list} ${code}, which the core does not know.`);
      }
    }
    const named: Record<string, string> = {};
    for (const code of codes) {
      const name = corrected.get(`${list} ${code}`)?.corrected ?? fromList.get(code);
      if (name === undefined) {
        faults.push(`The list does not name ${list} ${code}, and no correction supplies it.`);
      } else {
        named[code] = name;
      }
    }
    names[list] = named;
  }
  if (faults.length > 0) {
    throw new Error(faults.join('\n'));
  }
  return names;
}

const REPOSITORY = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const BINDINGS = path.join(REPOSITORY, 'src/lib/ipc/bindings');
const ALL_CODES_FILE = path.join(BINDINGS, 'all-codes.json');
const SCHEME_CODES_FILE = path.join(BINDINGS, 'scheme-codes.json');
const CORRECTIONS_FILE = path.join(REPOSITORY, 'tools/code-name-corrections.json');
const NAMES_FILE = path.join(REPOSITORY, 'src/lib/i18n/codes/en.json');
/** The indent of the file of names, as the formatter of the repository leaves JSON. */
const JSON_INDENT = 2;

function readJson(file: string): unknown {
  return JSON.parse(readFileSync(file, 'utf8'));
}

function main(directory: string): void {
  const sheets = readWorkbook(directory);
  const known: Record<string, readonly string[]> = {
    ...(readJson(ALL_CODES_FILE) as Record<string, readonly string[]>),
    ...(readJson(SCHEME_CODES_FILE) as Record<string, readonly string[]>),
  };
  const core = Object.fromEntries(Object.keys(SOURCES).map((list) => [list, known[list] ?? []]));
  const listed = Object.fromEntries(
    Object.entries(SOURCES).map(([list, source]) => [list, namesOfSheet(sheets, source)]),
  );
  const { corrections } = readJson(CORRECTIONS_FILE) as Corrections;
  const names = namesOfCodes(listed, core, corrections);
  writeFileSync(NAMES_FILE, `${JSON.stringify(names, null, JSON_INDENT)}\n`);
  const count = Object.values(names).reduce((sum, list) => sum + Object.keys(list).length, 0);
  console.error(`Wrote ${String(count)} names to ${path.relative(REPOSITORY, NAMES_FILE)}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [directory] = process.argv.slice(2);
  if (directory === undefined) {
    console.error('Usage: node tools/code-names.ts <directory of the unpacked list>');
    process.exit(1);
  }
  main(directory);
}
