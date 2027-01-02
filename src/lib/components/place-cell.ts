// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * Leads to a place in the document (PlaceCell.svelte); given what leads back to
 * the row it was pressed in.
 */
export type LeadToPlace = (location: string, back: () => void) => void;
