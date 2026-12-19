// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The icon before the name of each section of the form, by what its group
// stands for, so that a row is found by its picture as well as by its name.
// Groups of one kind share theirs, as every address does.

import BadgePercent from '@lucide/svelte/icons/badge-percent';
import Calendar from '@lucide/svelte/icons/calendar';
import CirclePlus from '@lucide/svelte/icons/circle-plus';
import Coins from '@lucide/svelte/icons/coins';
import Contact from '@lucide/svelte/icons/contact';
import CreditCard from '@lucide/svelte/icons/credit-card';
import FileClock from '@lucide/svelte/icons/file-clock';
import FileText from '@lucide/svelte/icons/file-text';
import HandCoins from '@lucide/svelte/icons/hand-coins';
import Landmark from '@lucide/svelte/icons/landmark';
import List from '@lucide/svelte/icons/list';
import MapPin from '@lucide/svelte/icons/map-pin';
import Package from '@lucide/svelte/icons/package';
import Paperclip from '@lucide/svelte/icons/paperclip';
import Percent from '@lucide/svelte/icons/percent';
import Repeat from '@lucide/svelte/icons/repeat';
import Sigma from '@lucide/svelte/icons/sigma';
import StickyNote from '@lucide/svelte/icons/sticky-note';
import Store from '@lucide/svelte/icons/store';
import Tag from '@lucide/svelte/icons/tag';
import Truck from '@lucide/svelte/icons/truck';
import User from '@lucide/svelte/icons/user';
import UserCheck from '@lucide/svelte/icons/user-check';
import Workflow from '@lucide/svelte/icons/workflow';

import { RIBBON_MENUS, STANDARD_ICON } from '#lib/app/actions.ts';
import type { IconDrawing } from '#lib/components/base/icon.ts';
import type { StepView } from '#lib/ipc/bindings/StepView.ts';

import type { FormSection } from './sections.ts';

/** The icon of the invoice itself, and of a group the table does not name. */
const OF_INVOICE: IconDrawing = FileText;

export const GROUP_ICONS: Readonly<Record<string, IconDrawing>> = {
  'BG-1': StickyNote,
  'BG-2': Workflow,
  'BG-3': FileClock,
  // Who.
  'BG-4': Store,
  'BG-7': User,
  'BG-10': HandCoins,
  'BG-11': UserCheck,
  'BG-6': Contact,
  'BG-9': Contact,
  // Where and when.
  'BG-5': MapPin,
  'BG-8': MapPin,
  'BG-12': MapPin,
  'BG-15': MapPin,
  'BG-13': Truck,
  'BG-14': Calendar,
  'BG-26': Calendar,
  // How it is paid.
  'BG-16': CreditCard,
  'BG-17': Landmark,
  'BG-18': CreditCard,
  'BG-19': Repeat,
  // How much.
  'BG-20': BadgePercent,
  'BG-27': BadgePercent,
  'BG-21': CirclePlus,
  'BG-28': CirclePlus,
  'BG-22': Sigma,
  'BG-23': Percent,
  'BG-30': Percent,
  'BG-29': Coins,
  // What was sold, and what goes with it.
  'BG-25': List,
  'BG-31': Package,
  'BG-32': Tag,
  'BG-24': Paperclip,
};

/**
 * The icon of a step of the history: that of the row of the form it changed,
 * as its innermost group has it; that of the button of the ribbon for the
 * standard and the tax law, which no row has.
 */
export function stepIcon(step: StepView): IconDrawing {
  switch (step.kind) {
    case 'standard':
      return STANDARD_ICON;
    case 'taxLaw':
      return RIBBON_MENUS.taxLaw.button.icon;
    default: {
      const group = step.path.at(-1);
      return group === undefined ? OF_INVOICE : (GROUP_ICONS[group.groupIdentifier] ?? OF_INVOICE);
    }
  }
}

/** The icon of a section. */
export function iconOf(section: FormSection): IconDrawing {
  return section.step === undefined
    ? OF_INVOICE
    : (GROUP_ICONS[section.step.groupIdentifier] ?? OF_INVOICE);
}
