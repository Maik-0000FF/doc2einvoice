// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// How the origin of a value is marked, once for every mark of it: beside a
// field (OriginMark.svelte) and on the menus of the status bar that lead to
// the fields of each origin. The colour never stands alone: the icon tells
// the origins apart without it.
//
// | Origin  | Icon        | Colour                   |
// | ------- | ----------- | ------------------------ |
// | rule    | scan-text   | `--color-origin-read`    |
// | derived | sigma       | `--color-origin-derived` |
// | model   | lightbulb   | `--color-origin-model`   |
// | user    | keyboard    | `--color-origin-user`    |
// | invoice | file-code   | `--color-origin-invoice` |

import FileCode from '@lucide/svelte/icons/file-code';
import Keyboard from '@lucide/svelte/icons/keyboard';
import Lightbulb from '@lucide/svelte/icons/lightbulb';
import ScanText from '@lucide/svelte/icons/scan-text';
import Sigma from '@lucide/svelte/icons/sigma';

import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';
import type { ColorToken } from '#lib/styles/theme.ts';

import type { IconDrawing } from './icon.ts';

/** How a mark of an origin is drawn: its icon, and the colour of icon and text. */
export interface OriginLook {
  readonly drawing: IconDrawing;
  readonly color: ColorToken;
}

/** The look of each origin. */
export const ORIGIN_MARKS: Readonly<Record<OriginKind, OriginLook>> = {
  rule: { drawing: ScanText, color: 'var(--color-origin-read)' },
  derived: { drawing: Sigma, color: 'var(--color-origin-derived)' },
  model: { drawing: Lightbulb, color: 'var(--color-origin-model)' },
  user: { drawing: Keyboard, color: 'var(--color-origin-user)' },
  invoice: { drawing: FileCode, color: 'var(--color-origin-invoice)' },
};
