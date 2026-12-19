// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The reading of the names of the codes, row by row of its table
// (code-names.ts).

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import {
  type Correction,
  type Sheet,
  namesOfCodes,
  namesOfSheet,
  readWorkbook,
} from './code-names.ts';

const SOURCE = { sheet: 'Units', code: 'Code', name: 'Name' };

function sheets(rows: Sheet): Map<string, Sheet> {
  return new Map([[SOURCE.sheet, rows]]);
}

describe('namesOfSheet', () => {
  it('reads the codes with their names below the row of the headings', () => {
    const rows = [['A title'], ['Source', 'Code', 'Name'], ['rec20', 'H87', 'piece']];
    expect(namesOfSheet(sheets(rows), SOURCE)).toEqual(new Map([['H87', 'piece']]));
  });

  it('takes the first column of the name right of the codes', () => {
    const rows = [
      ['Name', 'Code', 'Name', 'Name'],
      ['left', '3', 'right', 'further'],
    ];
    expect(namesOfSheet(sheets(rows), SOURCE)).toEqual(new Map([['3', 'right']]));
  });

  it('skips empty rows and rows without a code', () => {
    const rows = [['Code', 'Name'], [], ['', 'no code'], ['C62', 'one'], ['', '']];
    expect(namesOfSheet(sheets(rows), SOURCE)).toEqual(new Map([['C62', 'one']]));
  });

  it('gives each run of white space in a name one space', () => {
    const rows = [
      ['Code', 'Name'],
      [' D04 ', 'lot  [unit of\nweight] '],
    ];
    expect(namesOfSheet(sheets(rows), SOURCE)).toEqual(new Map([['D04', 'lot [unit of weight]']]));
  });

  it('fails without the sheet or its columns', () => {
    expect(() => namesOfSheet(new Map(), SOURCE)).toThrow('no sheet');
    expect(() => namesOfSheet(sheets([['Code', 'Label']]), SOURCE)).toThrow('no columns');
  });

  it('fails on a code named twice or without a name', () => {
    expect(() =>
      namesOfSheet(
        sheets([
          ['Code', 'Name'],
          ['H87', 'piece'],
          ['H87', 'piece'],
        ]),
        SOURCE,
      ),
    ).toThrow('twice');
    expect(() =>
      namesOfSheet(
        sheets([
          ['Code', 'Name'],
          ['H87', ' '],
        ]),
        SOURCE,
      ),
    ).toThrow('no name');
  });
});

describe('namesOfCodes', () => {
  const listed = {
    unit: new Map([
      ['H87', 'piece'],
      ['E97', 'degree Celcius'],
    ]),
  };
  const core = { unit: ['E97', 'H87'] };

  function typo(change: Partial<Correction> = {}): Correction {
    return {
      list: 'unit',
      code: 'E97',
      kind: 'typo',
      official: 'degree Celcius',
      corrected: 'degree Celsius',
      reason: 'Misspelt.',
      ...change,
    };
  }

  it('names the codes of the core in the order of the core', () => {
    expect(Object.keys(namesOfCodes(listed, core, [])['unit'] ?? {})).toEqual(['E97', 'H87']);
  });

  it('takes the corrected text where the official text matches the list', () => {
    expect(namesOfCodes(listed, core, [typo()])['unit']?.['E97']).toBe('degree Celsius');
  });

  it('takes the whole name where the list cuts it off', () => {
    const cut = {
      unit: new Map([
        ['H87', 'piece'],
        ['E97', 'degree'],
      ]),
    };
    const whole = typo({ kind: 'truncated', official: 'degree', corrected: 'degree Celsius' });
    expect(namesOfCodes(cut, core, [whole])['unit']?.['E97']).toBe('degree Celsius');
    expect(() => namesOfCodes(listed, core, [whole])).toThrow('stale');
  });

  it('takes a code the list lacks from a correction that supplies it', () => {
    const supplied = typo({ code: 'XX', kind: 'missing', official: null, corrected: 'new' });
    expect(namesOfCodes(listed, { unit: ['H87', 'E97', 'XX'] }, [supplied])['unit']?.['XX']).toBe(
      'new',
    );
  });

  it('fails on a code of the core the list lacks, and on one the core does not know', () => {
    expect(() => namesOfCodes(listed, { unit: ['H87', 'E97', 'XX'] }, [])).toThrow(
      'does not name unit XX',
    );
    expect(() => namesOfCodes(listed, { unit: ['H87'] }, [])).toThrow('core does not know');
  });

  it('fails on a stale correction', () => {
    expect(() => namesOfCodes(listed, core, [typo({ official: 'degree Celsus' })])).toThrow(
      'stale',
    );
    const supplied = typo({ code: 'H87', kind: 'missing', official: null });
    expect(() => namesOfCodes(listed, core, [supplied])).toThrow('stale');
  });

  it('fails on a correction of an unknown code, one that changes nothing, and one named twice', () => {
    expect(() => namesOfCodes(listed, core, [typo({ code: 'XX' })])).toThrow('core does not know');
    expect(() => namesOfCodes(listed, core, [typo({ corrected: 'degree Celcius' })])).toThrow(
      'changes nothing',
    );
    expect(() => namesOfCodes(listed, core, [typo(), typo()])).toThrow('twice');
  });
});

describe('readWorkbook', () => {
  let directory: string | undefined;

  afterEach(() => {
    if (directory !== undefined) {
      rmSync(directory, { recursive: true });
    }
  });

  it('reads shared strings, strings within a cell and numbers, each in its column', () => {
    directory = mkdtempSync(path.join(tmpdir(), 'code-names-'));
    const main = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main';
    const relationships = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
    const files: Record<string, string> = {
      'xl/workbook.xml': `<workbook xmlns="${main}" xmlns:r="${relationships}"><sheets><sheet name="Unit" sheetId="1" r:id="rId1"/></sheets></workbook>`,
      'xl/_rels/workbook.xml.rels': `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Target="worksheets/sheet1.xml" Type="worksheet"/></Relationships>`,
      'xl/sharedStrings.xml': `<sst xmlns="${main}"><si><t>Code</t></si><si><r><t>pie</t></r><r><t>ce</t></r></si></sst>`,
      'xl/worksheets/sheet1.xml': `<worksheet xmlns="${main}"><sheetData><row r="1"><c r="B1" t="s"><v>0</v></c></row><row r="2"><c r="B2"><v>10</v></c><c r="C2" t="s"><v>1</v></c><c r="D2" t="inlineStr"><is><t>own</t></is></c></row></sheetData></worksheet>`,
    };
    for (const [file, text] of Object.entries(files)) {
      mkdirSync(path.dirname(path.join(directory, file)), { recursive: true });
      writeFileSync(path.join(directory, file), text);
    }
    expect(readWorkbook(directory).get('Unit')).toEqual([
      ['', 'Code'],
      ['', '10', 'piece', 'own'],
    ]);
  });
});
