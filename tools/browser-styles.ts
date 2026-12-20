// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Loads the style sheets of the window into every test in a real browser,
// in the order the window loads them (src/routes/+layout.svelte), so that a
// test lays out what the window lays out. Without base.css, for one, the
// region of announce.ts stands in the flow and pushes what is tested down
// each time a text is said there.

import '#lib/styles/fonts.css';
import '#lib/styles/look.css';
import '#lib/styles/roles.css';
import '#lib/styles/base.css';
import '#lib/styles/states.css';
