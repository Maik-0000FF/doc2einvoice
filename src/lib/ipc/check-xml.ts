// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { XmlHits } from './bindings/XmlHits.ts';
import type { XmlOutcome } from './bindings/XmlOutcome.ts';
import type { XmlPlace } from './bindings/XmlPlace.ts';
import type { XmlPosition } from './bindings/XmlPosition.ts';

// Names of the commands as registered by the application core.
export const CHECK_XML_COMMAND = 'check_xml';
export const CHECK_XML_PLACE_COMMAND = 'check_xml_place';
export const CHECK_XML_REPEATED_COMMAND = 'check_xml_repeated';
export const CHECK_XML_SEARCH_COMMAND = 'check_xml_search';
export const CHECK_XML_VALUE_COMMAND = 'check_xml_value';
export const CHECK_XML_TAG_COMMAND = 'check_xml_tag';
export const CHECK_XML_COPY_COMMAND = 'check_xml_copy';

/** The XML of the check named, line by line, long values shortened. */
export function checkXml(check: number): Promise<XmlOutcome> {
  return invoke<XmlOutcome>(CHECK_XML_COMMAND, { check });
}

/**
 * The line of the XML a finding is about, by the place it names, found by the
 * core as the check counted it; null where the document has no such place.
 */
export function checkXmlPlace(check: number, location: string): Promise<XmlPlace | null> {
  return invoke<XmlPlace | null>(CHECK_XML_PLACE_COMMAND, { check, location });
}

/**
 * Which elements on the way to the places given are one of several of their
 * name, each by its place.
 */
export function checkXmlRepeated(check: number, locations: readonly string[]): Promise<string[]> {
  return invoke<string[]>(CHECK_XML_REPEATED_COMMAND, { check, locations });
}

/** Where a text stands in the XML of the check named. */
export function checkXmlSearch(check: number, asked: string): Promise<XmlHits> {
  return invoke<XmlHits>(CHECK_XML_SEARCH_COMMAND, { check, asked });
}

/** The whole value of a line of which the view shows the beginning. */
export function checkXmlValue(check: number, line: number): Promise<string | null> {
  return invoke<string | null>(CHECK_XML_VALUE_COMMAND, { check, line });
}

/** The whole tag of a line of which the view shows the beginning. */
export function checkXmlTag(check: number, line: number): Promise<string | null> {
  return invoke<string | null>(CHECK_XML_TAG_COMMAND, { check, line });
}

/**
 * Puts the text between two places of the XML on the clipboard, whole and
 * indented; resolves to whether that worked.
 */
export function checkXmlCopy(check: number, from: XmlPosition, to: XmlPosition): Promise<boolean> {
  return invoke<boolean>(CHECK_XML_COPY_COMMAND, { check, from, to });
}
