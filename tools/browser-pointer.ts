// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Lets go of the mouse before every test in a real browser. On a busy
// machine WebKit was seen to take the button of a click made in the test file
// before for pressed still. To the page of the next one it then tells no move
// of the pointer at all, or the press of a click as a mere move. Letting go
// of a button that is not pressed does nothing to a test.

import { beforeEach } from 'vitest';
import { commands } from 'vitest/browser';

beforeEach(async () => {
  await commands.pointerRelease();
});
