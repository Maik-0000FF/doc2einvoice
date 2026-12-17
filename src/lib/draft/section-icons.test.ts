// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import groupNames from '#lib/i18n/groups/de.json';

import { GROUP_ICONS } from './section-icons.ts';

describe('GROUP_ICONS', () => {
  it('gives every group of the standard an icon, and names no other', () => {
    expect(Object.keys(GROUP_ICONS).sort()).toEqual(Object.keys(groupNames).sort());
  });
});
