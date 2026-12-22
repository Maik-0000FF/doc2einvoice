// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * Leads to the place of a finding in the document (PlaceCell.svelte); given
 * what leads back to the finding again.
 */
export type LeadToPlace = (location: string, back: () => void) => void;
