// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The style sheets of the window, in the order they apply: the typefaces,
// the values of the look, the roles taken from them, the rules for the
// elements of the page, and the states of the controls. The window loads
// them from here (src/routes/+layout.svelte), and so do the tests in a real
// browser (tools/browser-styles.ts), which then lay out what it lays out.

import './fonts.css';
import './look.css';
import './roles.css';
import './base.css';
import './states.css';
