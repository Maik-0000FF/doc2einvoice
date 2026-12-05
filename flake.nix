{
  # SPDX-FileCopyrightText: Maik-0000FF
  # SPDX-License-Identifier: GPL-3.0-or-later
  #
  # Nix development environment for doc2einvoice.
  #
  # Provides a reproducible development shell only: the Rust toolchain, Node.js
  # and the native libraries the Tauri WebView links against on Linux. It does
  # not package or install the application.
  #
  # Usage:
  #   nix develop        # enter the dev shell (or `direnv allow` once)
  #   npm install
  #   cargo tauri dev    # run the application
  #   npm run verify     # every quality gate
  #
  # The pin tracks nixos-unstable; flake.lock freezes the exact revision.

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { nixpkgs, ... }:
    let
      # The shell lists the GTK/WebKitGTK stack, which is the Linux backend of
      # the WebView. Windows and macOS builds use the platform WebView and are
      # produced on their own hosts, so a shell for them would be misleading.
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      devShells = forAllSystems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
          inherit (pkgs) lib;

          # Libraries the WebView links at build time and loads at run time.
          webviewLibraries = [
            pkgs.at-spi2-atk
            pkgs.cairo
            pkgs.gdk-pixbuf
            pkgs.glib
            pkgs.gtk3
            pkgs.harfbuzz
            pkgs.librsvg
            pkgs.libsoup_3
            pkgs.openssl
            pkgs.pango
            pkgs.webkitgtk_4_1
          ];

          # GSettings schemas GTK needs for its file dialogs; without them the
          # open/save dialog aborts the process.
          gsettingsSchemaPackages = [
            pkgs.gsettings-desktop-schemas
            pkgs.gtk3
          ];
          gsettingsSchemaDirs = lib.concatMapStringsSep ":" (
            pkg: "${pkg}/share/gsettings-schemas/${pkg.name}"
          ) gsettingsSchemaPackages;

          # The graphics drivers the WebView renders with. A NixOS host offers
          # its own under /run/opengl-driver, built against the C library of
          # the host. If that one is newer than the C library of this shell,
          # they cannot be loaded and the WebView aborts while it creates its
          # EGL display. The shell therefore brings the drivers that belong to
          # its own packages: this file names their EGL library by its full
          # path, and the two variables below name the directories of the
          # drivers it loads in turn.
          eglVendorFile = pkgs.writeText "50_mesa.json" (
            builtins.toJSON {
              file_format_version = "1.0.0";
              ICD.library_path = "${pkgs.mesa}/lib/libEGL_mesa.so.0";
            }
          );

          # The browsers the tests in a real browser run in, as package.json
          # names them in `config.browserEngines`. Playwright cannot start the
          # browsers it downloads itself on NixOS, so they come from here. They
          # must be the ones the version of `playwright` in package.json
          # expects; tools/playwright-version.ts compares the two before the
          # tests in a real browser and names a difference, which a
          # `nix flake update` brings about. The engines are checked by the
          # rules vite.config.ts checks them by: at least one, each once, each
          # one Playwright knows; otherwise the shell stops instead of leaving
          # an engine without a browser.
          browserEngines =
            let
              inherit (lib.importJSON ./package.json) config;
              inherit (config) playwrightEngines;
              named = config.browserEngines;
              unknown = lib.subtractLists playwrightEngines named;
            in
            if named != [ ] && unknown == [ ] && lib.unique named == named then
              named
            else
              throw "config.browserEngines in package.json must name each of ${lib.concatStringsSep ", " playwrightEngines} at most once and at least one: ${lib.concatStringsSep ", " named}";
          withEngine = engine: lib.elem engine browserEngines;
          playwrightBrowsers = pkgs.playwright-driver.browsers.override {
            withChromium = withEngine "chromium";
            withChromiumHeadlessShell = withEngine "chromium";
            withFirefox = withEngine "firefox";
            withWebkit = withEngine "webkit";
            withFfmpeg = false;
          };
        in
        {
          default = pkgs.mkShell {
            nativeBuildInputs = [
              pkgs.cargo
              pkgs.cargo-about
              pkgs.cargo-deny
              pkgs.cargo-tauri
              pkgs.clippy
              pkgs.gobject-introspection
              pkgs.nodejs
              pkgs.pkg-config
              pkgs.reuse
              pkgs.rust-analyzer
              pkgs.rustc
              pkgs.rustfmt
            ];

            buildInputs = webviewLibraries;

            # rust-analyzer needs the standard library sources.
            RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";

            __EGL_VENDOR_LIBRARY_FILENAMES = "${eglVendorFile}";
            LIBGL_DRIVERS_PATH = "${pkgs.mesa}/lib/dri";
            GBM_BACKENDS_PATH = "${pkgs.mesa}/lib/gbm";

            PLAYWRIGHT_BROWSERS_PATH = "${playwrightBrowsers}";
            PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD = "1";
            PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "1";
            NIX_PLAYWRIGHT_VERSION = pkgs.playwright-driver.version;

            shellHook = ''
              export XDG_DATA_DIRS="${gsettingsSchemaDirs}''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
            '';
          };
        }
      );
    };
}
