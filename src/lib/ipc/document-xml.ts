// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { XmlHits } from './bindings/XmlHits.ts';
import type { XmlOutcome } from './bindings/XmlOutcome.ts';
import type { XmlPlace } from './bindings/XmlPlace.ts';
import type { XmlPosition } from './bindings/XmlPosition.ts';

// Names of the commands as registered by the application core.
export const DOCUMENT_XML_COMMAND = 'document_xml';
export const DOCUMENT_XML_PLACE_COMMAND = 'document_xml_place';
export const DOCUMENT_XML_REPEATED_COMMAND = 'document_xml_repeated';
export const DOCUMENT_XML_SEARCH_COMMAND = 'document_xml_search';
export const DOCUMENT_XML_VALUE_COMMAND = 'document_xml_value';
export const DOCUMENT_XML_TAG_COMMAND = 'document_xml_tag';
export const DOCUMENT_XML_COPY_COMMAND = 'document_xml_copy';

/** The XML of the document named, line by line, long values shortened. */
export function documentXml(document: number): Promise<XmlOutcome> {
  return invoke<XmlOutcome>(DOCUMENT_XML_COMMAND, { document });
}

/**
 * The line of the XML a finding is about, by the place it names, found by the
 * core as the check counted it; null where the document has no such place.
 */
export function documentXmlPlace(document: number, location: string): Promise<XmlPlace | null> {
  return invoke<XmlPlace | null>(DOCUMENT_XML_PLACE_COMMAND, { document, location });
}

/**
 * Which elements on the way to the places given are one of several of their
 * name, each by its place.
 */
export function documentXmlRepeated(
  document: number,
  locations: readonly string[],
): Promise<string[]> {
  return invoke<string[]>(DOCUMENT_XML_REPEATED_COMMAND, { document, locations });
}

/** Where a text stands in the XML of the document named. */
export function documentXmlSearch(document: number, asked: string): Promise<XmlHits> {
  return invoke<XmlHits>(DOCUMENT_XML_SEARCH_COMMAND, { document, asked });
}

/** The whole value of a line of which the view shows the beginning. */
export function documentXmlValue(document: number, line: number): Promise<string | null> {
  return invoke<string | null>(DOCUMENT_XML_VALUE_COMMAND, { document, line });
}

/** The whole tag of a line of which the view shows the beginning. */
export function documentXmlTag(document: number, line: number): Promise<string | null> {
  return invoke<string | null>(DOCUMENT_XML_TAG_COMMAND, { document, line });
}

/**
 * Puts the text between two places of the XML on the clipboard, whole and
 * indented; resolves to whether that worked.
 */
export function documentXmlCopy(
  document: number,
  from: XmlPosition,
  to: XmlPosition,
): Promise<boolean> {
  return invoke<boolean>(DOCUMENT_XML_COPY_COMMAND, { document, from, to });
}
