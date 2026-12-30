# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

{
  description = "Kerf: a native desktop app for designing woodworking projects";

  inputs = {
    # Always the full address. A bare "nixpkgs" does not go through the system
    # registry and would lock an unstable tarball instead.
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    # The tag, not master: master needs a newer Nix than NixOS 26.05 ships.
    crane.url = "github:ipetkov/crane/v0.24.0";
  };

  outputs =
    {
      self,
      nixpkgs,
      crane,
    }:
    let
      # Linux only. Windows and macOS are built and tested by CI through
      # rustup and the same `just` recipes, not through Nix.
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (pkgs) lib;

      # Rust is the compiler this nixpkgs ships. rust-toolchain.toml names the
      # same version for rustup; the `toolchain` check below compares the two.
      craneLib = crane.mkLib pkgs;

      workspace = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace;
      toolchainFile = builtins.fromTOML (builtins.readFile ./rust-toolchain.toml);

      # ---------------------------------------------------------------------
      # Native libraries
      # ---------------------------------------------------------------------

      # Manifold 4.0.0, static, for the `manifold3d` crate. See nix/manifold.nix.
      manifold = pkgs.callPackage ./nix/manifold.nix { };

      # OpenCASCADE for the STEP feature of kerf-step, linked dynamically.
      occt = pkgs.opencascade-occt;

      # What cargo's build scripts read. The same values go to every Nix build
      # and to the dev shell.
      #   MANIFOLD3D_*  read by manifold3d-sys: link this library, do not
      #                 clone and build Manifold.
      #   KERF_OCCT_*   read by kerf-step's build script when its `step`
      #                 feature is on.
      nativeEnv = {
        MANIFOLD3D_LIB_DIR = "${manifold}/lib";
        MANIFOLD3D_LIB_KIND = "static";
        KERF_OCCT_INCLUDE_DIR = "${occt}/include/opencascade";
        KERF_OCCT_LIB_DIR = "${occt}/lib";
      };

      # Libraries that are opened by name at run time (dlopen), so the linker
      # never sees them and nothing records where they are.
      #   wgpu:  the Vulkan loader, and libEGL for its OpenGL fallback.
      #   winit: Wayland, xkbcommon and the X11 client libraries.
      gpuLibs = [
        pkgs.vulkan-loader
        pkgs.libGL
      ];
      windowLibs = [
        pkgs.wayland
        pkgs.libxkbcommon
        pkgs.libx11
        pkgs.libxcursor
        pkgs.libxi
        pkgs.libxcb
      ];
      gpuLibraryPath = lib.makeLibraryPath gpuLibs;
      appLibraryPath = lib.makeLibraryPath (gpuLibs ++ windowLibs);

      # The file names those crates open, per installed program. The
      # `runpath-cli` and `runpath-app` checks require every one of them to
      # be found through the program's run path. Both checks also watch the
      # program run and fail on a name that it opens and that is not found
      # that way.
      #
      # For the app the list still matters beside the watching. The Wayland
      # compositor of the checks has no keyboard and no pointer, so the app
      # never opens there what it opens for those (libxkbcommon, for one).
      gpuSonames = [
        "libvulkan.so.1"
        # wgpu opens both names, one after the other.
        "libEGL.so.1"
        "libEGL.so"
      ];
      windowSonames = [
        "libwayland-client.so.0"
        "libwayland-egl.so.1"
        "libxkbcommon.so.0"
        "libxkbcommon-x11.so.0"
        "libX11.so.6"
        "libX11-xcb.so.1"
        "libXcursor.so.1"
        "libXi.so.6"
        "libxcb.so.1"
      ];

      # Mesa's software Vulkan driver. Tests and recipes that must not depend
      # on the machine's GPU point VK_DRIVER_FILES at this manifest themselves;
      # it is never set globally.
      lavapipeIcd = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.${pkgs.stdenv.hostPlatform.parsed.cpu.name}.json";

      # The D-Bus message bus daemon, for tests that start a private bus of
      # their own (the file chooser's stand-in portal, ADR 0019). Tests read
      # KERF_DBUS_DAEMON and never connect to the user's session bus. It runs
      # in the build sandbox with a config in a temporary folder and no other
      # setup. Tests only: the package does not use it.
      dbusDaemon = "${pkgs.dbus}/bin/dbus-daemon";

      # ---------------------------------------------------------------------
      # The workspace
      # ---------------------------------------------------------------------

      # Everything cargo and the tests read. A file set, not crane's Rust-only
      # filter: tests read data files, shaders, C++ sources and reference
      # images under crates/, and one test reads AGENTS.md and LICENSE.
      src = lib.fileset.toSource {
        root = ./.;
        fileset = lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./clippy.toml
          ./deny.toml
          ./rust-toolchain.toml
          ./AGENTS.md
          ./LICENSE
          ./crates
          # The sample project, which kerf-cli's tests build again and compare.
          ./samples
        ];
      };

      # ---------------------------------------------------------------------
      # Sample projects
      # ---------------------------------------------------------------------

      # Every `samples/<name>.kerf` is in exactly one of these two lists, by
      # its name without the ending. The package installs each shipped one
      # as `share/kerf/samples/<name>.kerf`; the `sample-validate` check
      # fails, naming the file, for one that is in neither list, and
      # validates every one strictly; `sample-render` draws the shipped ones.
      shippedSamples = [
        "workbench"
        "cabinet"
        "woodshed"
      ];

      # In `samples/` but not in the package, each with the reason.
      unshippedSamples = [
        # The fixture `just check-lists` and `just check-model-files` write
        # their lists and model files from; a test file, not a first project.
        "reference-bench"
      ];

      # The sample the app's start checks open. One is enough there.
      appSample = builtins.head shippedSamples;

      sampleSource = name: ./samples + "/${name}.kerf";

      # The `.kerf` files in `samples/`, read from the directory when the
      # flake is evaluated. A flake sees the files git knows of.
      sampleFiles = lib.filter (file: lib.hasSuffix ".kerf" file) (
        lib.attrNames (lib.filterAttrs (_: type: type == "regular") (builtins.readDir ./samples))
      );
      sampleNames = map (lib.removeSuffix ".kerf") sampleFiles;
      listedSamples = shippedSamples ++ unshippedSamples;
      forgottenSamples = lib.filter (name: !(lib.elem name listedSamples)) sampleNames;

      # A name in a list with no file behind it, or in both lists, is a
      # mistake in this file, so the flake does not evaluate.
      sampleListsHold =
        let
          missing = lib.filter (name: !(lib.elem name sampleNames)) listedSamples;
          both = lib.filter (name: lib.elem name unshippedSamples) shippedSamples;
        in
        if missing != [ ] then
          throw "flake.nix lists samples that samples/ does not hold: ${lib.concatStringsSep ", " missing}"
        else if both != [ ] then
          throw "flake.nix lists samples as shipped and as kept out: ${lib.concatStringsSep ", " both}"
        else
          true;

      # Nix builds and checks always include STEP export.
      stepFeature = "--features kerf-cli/step";

      crateInfo = {
        inherit src;
        pname = "kerf";
        inherit (workspace.package) version;
      };

      commonArgs = crateInfo // {
        strictDeps = true;
        cargoExtraArgs = "--locked --workspace ${stepFeature}";
        # The C++ compiler for the `cxx` bridge comes with stdenv.
        buildInputs = [ occt ];
        env = nativeEnv;
      };

      # All third-party crates, compiled once (release profile) and shared by
      # the package, clippy and the tests.
      cargoArtifacts = craneLib.buildDepsOnly commonArgs;

      kerf = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          # The tests run in their own check.
          doCheck = false;

          # The desktop entry and the icon, for menus and launchers, and the
          # description of the project file's type, so that a file manager
          # opens a project in Kerf. The `desktop-entry` check validates
          # what lands here.
          #
          # The shipped sample projects come with the package as first files
          # to open. The `sample-validate` and `sample-render` checks hold
          # them.
          postInstall =
            assert sampleListsHold;
            ''
              install -D -m 644 ${./packaging/linux/kerf.desktop} "$out/share/applications/kerf.desktop"
              install -D -m 644 ${./packaging/linux/kerf.svg} "$out/share/icons/hicolor/scalable/apps/kerf.svg"
              install -D -m 644 ${./packaging/linux/kerf.xml} "$out/share/mime/packages/kerf.xml"
              ${lib.concatMapStrings (name: ''
                install -D -m 644 ${sampleSource name} "$out/share/kerf/samples/${name}.kerf"
              '') shippedSamples}
              install -D -m 644 ${./LICENSE} "$out/share/licenses/kerf/LICENSE"
            '';

          # winit and wgpu open their libraries by name at run time. Record
          # where those are in each program's run path, so the installed
          # programs need no environment and no wrapper script. This must
          # happen after the fixup phase, whose shrink step removes every run
          # path entry the linker did not ask for.
          postFixup = ''
            patchelf --add-rpath "${appLibraryPath}" "$out/bin/kerf"
            patchelf --add-rpath "${gpuLibraryPath}" "$out/bin/kerf-cli"
          '';

          meta = {
            description = "Design woodworking projects by drag and drop";
            license = lib.licenses.mpl20;
            mainProgram = "kerf";
            platforms = [ system ];
          };
        }
      );

      # ---------------------------------------------------------------------
      # Checks
      # ---------------------------------------------------------------------

      # A check that runs a script against the built package. The programs are
      # on PATH, the library path is empty so a missing run path entry cannot
      # hide, HOME is writable, and KERF_LAVAPIPE_ICD names the software Vulkan
      # driver. `$out` is a folder. Where a check must say exactly what a
      # program sees, it starts the program with `env -i`.
      packageCheck =
        name:
        {
          tools ? [ ],
          script,
        }:
        pkgs.runCommand "kerf-check-${name}"
          {
            nativeBuildInputs = [
              kerf
              pkgs.writableTmpDirAsHomeHook
            ]
            ++ tools;
            env.KERF_LAVAPIPE_ICD = lavapipeIcd;
          }
          ''
            unset LD_LIBRARY_PATH
            mkdir -p "$out"
            ${script}
          '';

      # A shell function for the run path checks: every file name after the
      # program must be in a folder of that program's run path.
      requireInRunpath = ''
        requireInRunpath() {
          local program="$1" runpath soname dir found
          shift
          runpath="$(patchelf --print-rpath "$program")"
          for soname in "$@"; do
            found=""
            while IFS= read -r -d : dir; do
              if [ -e "$dir/$soname" ]; then
                found="$dir"
                break
              fi
            done <<< "$runpath:"
            if [ -z "$found" ]; then
              echo "error: $program: no run path entry holds $soname" >&2
              echo "run path: $runpath" >&2
              exit 1
            fi
            echo "$(basename "$program"): $soname -> $found"
          done
        }
      '';

      # Shell functions for the checks that start the packaged app. Beside
      # the package those checks need a display server that draws to no
      # screen: Xvfb for X11, and for Wayland cage, on wlroots' headless
      # backend with its software renderer. (cage brings a third of what
      # weston brings into the store.)
      #
      # `runApp` holds one run of the app against the plan's rule for
      # "Starts" (docs/milestone-0-plan.md, section 6D): exit status 0 within
      # 60 seconds, 30 frames shown, and none of three phrases in the error
      # output. A missing library does not make the app print those phrases:
      # it ends with status 1 and a line of its own, or it draws through
      # another driver. So the line the app prints is held to its form, to
      # the count of frames and to the adapter as well.
      #
      # The app has no time limit of its own. Under Wayland a window that the
      # compositor never shows gets no frames, and then the 60 seconds are
      # all that ends the run. Under X11 that is not so: the app draws its
      # frames whether or not the window is on the screen, and these checks
      # take the app's word for the count. A review of milestone 0 dumped
      # the X server's screen and found the window on it; no check does.
      startApp = ''
        appProgram=${kerf}/bin/kerf

        # When a check fails, its log also gets what the display servers
        # said. stdenv runs these hooks when a build ends with an error.
        showDisplayServers() {
          local log
          for log in x11-server.log wayland-compositor.log; do
            if [ -s "$log" ]; then
              echo "--- $log"
              cat "$log"
            fi
          done
        }
        failureHooks+=(showDisplayServers)

        # Starts a headless X11 server and sets `display` to its address.
        startX11() {
          # The server keeps its socket here, and makes the folder itself
          # only when it runs as root.
          mkdir -p /tmp/.X11-unix
          Xvfb -displayfd 3 -screen 0 1600x1000x24 -nolisten tcp \
            3> x11-display.txt > x11-server.log 2>&1 &
          x11Server=$!
          for _ in $(seq 300); do
            [ -s x11-display.txt ] && break
            sleep 0.1
          done
          if [ ! -s x11-display.txt ]; then
            echo "error: the X11 server was not ready after 30 seconds" >&2
            exit 1
          fi
          display=":$(cat x11-display.txt)"
          echo "X11 server ready on display $display"
        }

        stopX11() {
          kill "$x11Server" 2> /dev/null || true
          wait "$x11Server" || true
        }

        # Starts a Wayland compositor with one output of 1280 x 720 that is
        # shown nowhere, and sets `waylandDisplay` to its socket's name and
        # `waylandRuntime` to the folder the socket is in. The compositor
        # runs for as long as the command it was given, which writes down
        # its own process number and the socket's name and then waits. The
        # name is written last, because the name is what is waited for here.
        startWayland() {
          waylandRuntime="$TMPDIR/wayland-runtime"
          mkdir -m 700 "$waylandRuntime"
          XDG_RUNTIME_DIR="$waylandRuntime" \
            WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
            cage -- sh -c 'echo "$$" > wayland-holder.txt; echo "$WAYLAND_DISPLAY" > wayland-display.txt; exec sleep infinity' \
            > wayland-compositor.log 2>&1 &
          waylandCompositor=$!
          for _ in $(seq 300); do
            [ -s wayland-display.txt ] && break
            sleep 0.1
          done
          if [ ! -s wayland-display.txt ]; then
            echo "error: the Wayland compositor was not ready after 30 seconds" >&2
            exit 1
          fi
          waylandDisplay="$(cat wayland-display.txt)"
          echo "Wayland compositor ready on $waylandRuntime/$waylandDisplay"
        }

        # The compositor ends when the command it was given ends. Asked to
        # stop before that, it waits for the command for ever, so the
        # command is stopped and not the compositor. A compositor that is
        # still there 10 seconds later is killed, so that the check ends.
        stopWayland() {
          kill "$(cat wayland-holder.txt)" 2> /dev/null || true
          for _ in $(seq 100); do
            kill -0 "$waylandCompositor" 2> /dev/null || break
            sleep 0.1
          done
          if kill -KILL "$waylandCompositor" 2> /dev/null; then
            echo "the Wayland compositor did not end by itself and was killed"
          fi
          wait "$waylandCompositor" || true
        }

        # Runs the app with nothing in its environment but the variables
        # given before `--`, prints what it said, and holds the run against
        # the rule above. The app's arguments must ask for 30 frames.
        #
        # If `kerfOpens` is set, the app was given a project file, and it
        # must say so in a first line, "kerf: opened $kerfOpens", before the
        # line about its frames. Without it the app says the one line.
        #
        #   runApp <label> VARIABLE=value... -- <arguments of kerf>...
        runApp() {
          local label="$1" status=0 started milliseconds lines frames phrase
          local opened="''${kerfOpens:-}" expected=1
          if [ -n "$opened" ]; then
            expected=2
          fi
          local -a environment=()
          shift
          while [ "$1" != "--" ]; do
            environment+=("$1")
            shift
          done
          shift

          started="$(date +%s%N)"
          timeout --kill-after=5 60 env -i "''${environment[@]}" "$appProgram" "$@" \
            > "$label.out" 2> "$label.err" || status=$?
          milliseconds=$(( ($(date +%s%N) - started) / 1000000 ))

          echo "--- $label: kerf $*"
          echo "--- $label: standard output"
          cat "$label.out"
          echo "--- $label: error output"
          cat "$label.err"
          echo "--- $label: exit status $status after $milliseconds ms"

          if [ "$status" -eq 124 ] || { [ "$status" -eq 137 ] && [ "$milliseconds" -ge 60000 ]; }; then
            echo "error: $label: the app was still running after 60 seconds and was stopped." >&2
            echo "It said nothing about that itself: under Wayland a window that the compositor never shows gets no frames." >&2
            exit 1
          fi
          if [ "$status" -ne 0 ]; then
            echo "error: $label: the app ended with status $status" >&2
            exit 1
          fi
          lines="$(grep -c "" "$label.out" || true)"
          if [ "$lines" -ne "$expected" ]; then
            echo "error: $label: standard output must be exactly $expected line(s), and it has $lines" >&2
            exit 1
          fi
          if [ -n "$opened" ] && [ "$(head -n 1 "$label.out")" != "kerf: opened $opened" ]; then
            echo "error: $label: the first line on standard output is not \"kerf: opened $opened\"" >&2
            exit 1
          fi
          if ! grep -q -x -E 'kerf: showed [0-9]+ frames, drawn by .+' "$label.out"; then
            echo "error: $label: the line on standard output is not \"kerf: showed <M> frames, drawn by <adapter>\"" >&2
            exit 1
          fi
          frames="$(tail -n 1 "$label.out" | sed -E 's/^kerf: showed ([0-9]+) frames, .*$/\1/')"
          if [ "$frames" -lt 30 ]; then
            echo "error: $label: the app showed $frames frames, and 30 are required" >&2
            exit 1
          fi
          if ! grep -q -F 'backend Vulkan, type Cpu' "$label.out"; then
            echo "error: $label: the window was not drawn through Vulkan by a CPU device" >&2
            exit 1
          fi
          for phrase in "panicked" "Found no drivers" "cannot open shared object"; do
            if grep -q -F "$phrase" "$label.err"; then
              echo "error: $label: the error output holds \"$phrase\"" >&2
              exit 1
            fi
          done
        }

        # The app's two pictures of its own window, before and after a drag,
        # kept in `$out` for a person to look at. They are compared with
        # nothing that is committed. Each must be a PNG, and the drag must
        # have changed the picture.
        #
        #   runAppForPictures <label> VARIABLE=value...
        runAppForPictures() {
          local label="$1" picture
          shift
          runApp "$label" "$@" -- --exit-after-frames 30 \
            --picture-before "$out/before.png" --drag 60,20 --picture-after "$out/after.png"
          for picture in before after; do
            if [ "$(head -c 8 "$out/$picture.png" | od -An -v -tx1 | tr -d ' \n')" != "89504e470d0a1a0a" ]; then
              echo "error: $label: $picture.png is missing or is not a PNG" >&2
              exit 1
            fi
          done
          if cmp -s "$out/before.png" "$out/after.png"; then
            echo "error: $label: the picture after the drag is the picture before it, byte for byte" >&2
            exit 1
          fi
          echo "--- $label: wrote $out/before.png and $out/after.png, and they differ"
        }
      '';

      # A shell function for the two start checks: the packaged app opens
      # `appSample`, a sample project that ships beside it. The app must say
      # that it opened the file and how many parts it holds, counted here
      # from the file itself. Its picture of its own window is kept as
      # `sample.png`, and must not be the picture of the empty project,
      # `before.png`.
      #
      #   runAppOnSample <label> VARIABLE=value...
      startSample = ''
        runAppOnSample() {
          local label="$1" sample="${kerf}/share/kerf/samples/${appSample}.kerf" parts
          shift
          parts="$(grep -c -x -F '[[part]]' "$sample" || true)"
          if [ "$parts" -lt 1 ]; then
            echo "error: $label: $sample holds no part" >&2
            exit 1
          fi
          kerfOpens="${appSample}.kerf, $parts parts"
          runApp "$label" "$@" -- "$sample" --exit-after-frames 30 \
            --picture-before "$out/sample.png"
          unset kerfOpens
          if [ "$(head -c 8 "$out/sample.png" | od -An -v -tx1 | tr -d ' \n')" != "89504e470d0a1a0a" ]; then
            echo "error: $label: sample.png is missing or is not a PNG" >&2
            exit 1
          fi
          if cmp -s "$out/before.png" "$out/sample.png"; then
            echo "error: $label: the picture of the sample is the picture of the empty project, byte for byte" >&2
            exit 1
          fi
          echo "--- $label: opened $parts parts and wrote $out/sample.png, which is not the empty project's picture"
        }
      '';

      # A shell function for the run path checks: the names a program itself
      # asked the loader for, read from the loader's record of one or more
      # runs (LD_DEBUG=files). The loader writes a line of this kind only
      # when it has to go and look for the file, so a name that another
      # library had already brought in does not appear.
      #
      #   openedBy <program> <record file>...
      openedBy = ''
        openedBy() {
          local program="$1"
          shift
          # grep ends with status 1 when it finds nothing, which is an
          # answer here and not a failure: the caller judges an empty list.
          cat "$@" | { grep -F "dynamically loaded by $program [" || true; } \
            | sed -E 's|^.*file=([^ ]+) \[.*$|\1|' | sort -u
        }
      '';

      checks = {
        # `nix build` itself: both programs, with the STEP feature.
        package = kerf;

        # The three parts of `just check`, with the STEP feature added.
        fmt = craneLib.cargoFmt (crateInfo // { cargoExtraArgs = "--all"; });

        clippy = craneLib.cargoClippy (
          commonArgs
          // {
            inherit cargoArtifacts;
            cargoClippyExtraArgs = "--all-targets -- --deny warnings";
            doInstallCargoArtifacts = false;
          }
        );

        test = craneLib.cargoTest (
          commonArgs
          // {
            inherit cargoArtifacts;
            doInstallCargoArtifacts = false;
            nativeBuildInputs = [ pkgs.writableTmpDirAsHomeHook ];
            # Test programs are not patched the way the package is, so they
            # get the dev shell's library path and driver variable instead.
            #
            # The sandbox has no GPU, so tests that render use Mesa's software
            # Vulkan driver. VK_DRIVER_FILES is set here and not by the tests:
            # changing the environment from Rust is unsafe code, which the
            # workspace denies.
            #
            # WGPU_BACKEND keeps the choice to Vulkan adapters. The renderer
            # takes a GPU's OpenGL driver ahead of a software Vulkan driver,
            # which is right for a user and wrong for a check that must
            # give the same picture on every machine.
            env = nativeEnv // {
              KERF_LAVAPIPE_ICD = lavapipeIcd;
              KERF_DBUS_DAEMON = dbusDaemon;
              VK_DRIVER_FILES = lavapipeIcd;
              WGPU_BACKEND = "vulkan";
              LD_LIBRARY_PATH = appLibraryPath;
            };
          }
        );

        # One version each of wgpu, egui, winit and zbus. See deny.toml.
        deny = craneLib.cargoDeny (crateInfo // { cargoDenyChecks = "bans"; });

        # rustup on Windows and macOS installs what rust-toolchain.toml names.
        # That must be the compiler Nix builds with, or the three systems
        # would test different compilers. Only rustc is compared: nixpkgs
        # builds cargo from the same source release, but its cargo reports
        # the version of the cargo crate, which stays at x.y.0 in a point
        # release (cargo 1.99.0 beside rustc 1.99.1).
        toolchain =
          pkgs.runCommand "kerf-check-toolchain"
            {
              nativeBuildInputs = [ pkgs.rustc ];
              inherit (toolchainFile.toolchain) channel;
            }
            ''
              rustcVersion="$(rustc --version | cut -d ' ' -f 2)"
              echo "rust-toolchain.toml channel: $channel"
              echo "nixpkgs rustc:               $rustcVersion"
              if [ "$channel" != "$rustcVersion" ]; then
                echo "error: rust-toolchain.toml names Rust $channel, but the pinned nixpkgs" >&2
                echo "ships rustc $rustcVersion. Change the channel in rust-toolchain.toml to" >&2
                echo "$rustcVersion, or pin a nixpkgs that ships Rust $channel." >&2
                exit 1
              fi
              touch "$out"
            '';

        # Milestone 0, spike A (docs/milestone-0-plan.md, section 6A): the
        # 1,000 sequences of corpus 1 on both kernels against the exact
        # reference, in a release build. The program exits 0 only if every
        # condition holds. Its table is this check's output. `just
        # spike-kernels <table> --corpus-1-only` is the same run by hand, and
        # without the last word it is the whole of section 6A.
        #
        # The table also holds the time each operation took, so two builds
        # of this check agree in everything but those rows.
        kernels = craneLib.mkCargoDerivation (
          commonArgs
          // {
            inherit cargoArtifacts;
            pnameSuffix = "-kernels";
            doInstallCargoArtifacts = false;
            # The same arguments as the dependency build, so that nothing
            # but the workspace's own code is compiled here.
            buildPhaseCargoCommand = ''
              cargoWithProfile build ${commonArgs.cargoExtraArgs} --example spike_kernels
            '';
            doCheck = true;
            checkPhaseCargoCommand = ''
              "''${CARGO_TARGET_DIR:-target}/release/examples/spike_kernels" table.txt --corpus-1-only
            '';
            installPhaseCommand = ''
              mkdir -p "$out"
              cp table.txt "$out/table.txt"
            '';
          }
        );

        # Spike B (section 6B): "The export runs inside a Nix build and the
        # file is that build's output." The packaged kerf-cli writes the
        # jointed piece and the two legs named "Leg", each with what FreeCAD
        # should find in it. `just spike-step` builds this and opens the
        # files in FreeCAD; FreeCAD is not part of any flake check.
        #
        # stdenv sets SOURCE_DATE_EPOCH, and kerf-cli takes the time in the
        # files' headers from it, so every build writes the same bytes.
        step-export = packageCheck "step-export" {
          script = ''
            write() {
              env -i SOURCE_DATE_EPOCH="$SOURCE_DATE_EPOCH" ${kerf}/bin/kerf-cli "$@"
            }
            write demo-step "$out/jointed.step" --expect "$out/jointed.expect.json"
            write demo-legs "$out/legs.step" --expect "$out/legs.expect.json"

            for piece in jointed legs; do
              if [ "$(head -c 13 "$out/$piece.step")" != "ISO-10303-21;" ]; then
                echo "error: $piece.step does not start as a STEP file does" >&2
                exit 1
              fi
              if [ ! -s "$out/$piece.expect.json" ]; then
                echo "error: $piece.expect.json is missing or empty" >&2
                exit 1
              fi
              if [ "$(tail -n 1 "$out/$piece.step")" != "END-ISO-10303-21;" ]; then
                echo "error: $piece.step does not end as a STEP file does" >&2
                exit 1
              fi
            done

            # What is in each file, as far as text can show without a reader:
            # one solid for each part, under the part's name. FreeCAD reads
            # the solids themselves in `just spike-step`.
            holds() {
              found="$(grep -c -F "$2" "$out/$1.step" || true)"
              if [ "$found" != "$3" ]; then
                echo "error: $1.step holds \"$2\" on $found lines, and it must be on $3" >&2
                exit 1
              fi
            }
            holds jointed "MANIFOLD_SOLID_BREP(" 1
            holds jointed "PRODUCT('Demo part'" 1
            holds legs "MANIFOLD_SOLID_BREP(" 2
            holds legs "PRODUCT('Leg'" 2
          '';
        };

        # Spike C (section 6C), first step: the packaged `shot` on the flake's
        # software driver, "with the library path empty and only the driver
        # manifest set". `env -i` makes that literal: the program sees one
        # variable. The check fails unless the picture was drawn through
        # Vulkan by a CPU device, and if drawing it took over 10 seconds,
        # start-up and the writing of the file included. The PNG is kept,
        # beside the line the program printed.
        #
        # WGPU_BACKEND is not set here, although the `test` check sets it.
        # The sandbox has no GPU and no OpenGL driver, so the software Vulkan
        # driver is the only adapter there is. If that ever stops being true
        # this check fails on the backend, which is what it is for.
        render = packageCheck "render" {
          script = ''
            started="$(date +%s%N)"
            status=0
            timeout 60 env -i VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" \
              ${kerf}/bin/kerf-cli shot "$out/shot.png" > "$out/said.txt" || status=$?
            milliseconds=$(( ($(date +%s%N) - started) / 1000000 ))

            cat "$out/said.txt"
            echo "kerf-cli shot: exit $status after $milliseconds ms"
            if [ "$status" -ne 0 ]; then
              echo "error: kerf-cli shot failed" >&2
              exit 1
            fi
            if ! grep -q -F 'backend Vulkan, type Cpu' "$out/said.txt"; then
              echo "error: the picture was not drawn through Vulkan by a CPU device" >&2
              exit 1
            fi
            if [ "$milliseconds" -gt 10000 ]; then
              echo "error: the render took $milliseconds ms, and the limit is 10 seconds" >&2
              exit 1
            fi
          '';
        };

        # Spike C, second step: that picture against the committed reference.
        # "At most 0.1% of pixels may differ by more than 2/255": see
        # nix/compare-images.py, which first runs its own tests of that rule.
        #
        # The reference is the picture this flake's software driver drew on
        # the development machine. It is replaced only with the user's
        # go-ahead (docs/milestone-0-plan.md, section 8).
        render-reference =
          pkgs.runCommand "kerf-check-render-reference"
            {
              nativeBuildInputs = [ (pkgs.python3.withPackages (ps: [ ps.pypng ])) ];
              compare = ./nix/compare-images.py;
              reference = ./nix/reference/shot.png;
              picture = "${checks.render}/shot.png";
            }
            ''
              python3 "$compare" --self-test
              status=0
              python3 "$compare" --size 1280 720 "$reference" "$picture" > found.txt || status=$?
              cat found.txt
              if [ "$status" -ne 0 ]; then
                echo "error: $picture is not the reference picture nix/reference/shot.png (exit $status)" >&2
                exit 1
              fi
              cp found.txt "$out"
            '';

        # Milestone 1, widened in milestone 4: the sample projects come with
        # the package, and the packaged kerf-cli finds nothing in any file
        # of `samples/` to warn about.
        #
        # First, every `.kerf` file in `samples/` must be in one of the two
        # lists at the top of this file, so that a new sample cannot be left
        # out of the package by forgetting it. Then the package must hold
        # the shipped samples and nothing else, each the file in `samples/`
        # byte for byte: that is the file the workspace's tests read, so
        # what they say of it holds for what is installed. Last, `validate
        # --strict` runs on every file, shipped or kept out; it ends with
        # status 1 if the project has a warning, and the last line of its
        # report counts them. Each report is kept as `<name>.txt`.
        sample-validate = packageCheck "sample-validate" {
          script = ''
            ${lib.concatMapStrings (name: ''
              echo "error: samples/${name}.kerf is neither shipped nor kept out of the package: add \"${name}\" to shippedSamples or unshippedSamples in flake.nix" >&2
            '') forgottenSamples}
            ${lib.optionalString (forgottenSamples != [ ]) "exit 1"}
            echo "every file in samples/ is listed: shipped ${toString shippedSamples}; kept out ${toString unshippedSamples}"

            installed="$(cd ${kerf}/share/kerf/samples && find . -mindepth 1 -printf '%P\n' | sort | tr '\n' ' ')"
            expected="${toString (lib.sort (a: b: a < b) (map (name: "${name}.kerf") shippedSamples))} "
            if [ "$installed" != "$expected" ]; then
              echo "error: the package's share/kerf/samples holds \"$installed\", not \"$expected\"" >&2
              exit 1
            fi

            validateSample() {
              local name="$1" sample="$2" status=0
              env -i ${kerf}/bin/kerf-cli validate --strict "$sample" > "$out/$name.txt" || status=$?
              echo "--- $name: kerf-cli validate --strict $sample"
              cat "$out/$name.txt"
              echo "--- $name: exit $status"
              if [ "$status" -ne 0 ]; then
                echo "error: kerf-cli validate --strict failed on $name" >&2
                exit 1
              fi
              if [ "$(tail -n 1 "$out/$name.txt")" != "no warnings" ]; then
                echo "error: the report on $name does not end with the line \"no warnings\"" >&2
                exit 1
              fi
            }

            ${lib.concatMapStrings (name: ''
              if ! cmp ${kerf}/share/kerf/samples/${name}.kerf ${sampleSource name}; then
                echo "error: the packaged ${name}.kerf is not samples/${name}.kerf byte for byte" >&2
                exit 1
              fi
              echo "the packaged ${name}.kerf is samples/${name}.kerf byte for byte"
              validateSample ${name} ${kerf}/share/kerf/samples/${name}.kerf
            '') shippedSamples}
            ${lib.concatMapStrings (name: ''
              validateSample ${name} ${sampleSource name}
            '') unshippedSamples}
          '';
        };

        # The packaged `shot` draws each shipped sample on the flake's
        # software driver, started as in the `render` check: one variable,
        # the driver's manifest. Each must end with status 0 within a
        # minute, say that it drew parts through Vulkan on a CPU device, and
        # leave a PNG of 1280 x 720. The size is read from the file, by the
        # script that reads it for the Windows and macOS jobs. No two of the
        # pictures may be the same file byte for byte, which would mean a
        # sample was not read.
        #
        # Each picture is kept as `<name>.png` and what `shot` said as
        # `<name>.txt`, for a person to look at. They are compared with
        # nothing that is committed: the only reference picture is the demo
        # part's, in the two checks above.
        sample-render = packageCheck "sample-render" {
          script = ''
            drawSample() {
              local name="$1" sample="${kerf}/share/kerf/samples/$1.kerf" started status=0 milliseconds
              started="$(date +%s%N)"
              timeout 60 env -i VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" \
                ${kerf}/bin/kerf-cli shot "$sample" "$out/$name.png" > "$out/$name.txt" || status=$?
              milliseconds=$(( ($(date +%s%N) - started) / 1000000 ))

              echo "--- $name: kerf-cli shot $sample"
              cat "$out/$name.txt"
              echo "--- $name: exit $status after $milliseconds ms"
              if [ "$status" -ne 0 ]; then
                echo "error: kerf-cli shot failed on $name" >&2
                exit 1
              fi
              if ! grep -q -F 'backend Vulkan, type Cpu' "$out/$name.txt"; then
                echo "error: the picture of $name was not drawn through Vulkan by a CPU device" >&2
                exit 1
              fi
              # "15 parts of <file>", or "14 of the 15 parts of <file>" when
              # a layer is hidden. Not the ground alone.
              if ! grep -q -E ': ([0-9]+ of the )?[0-9]+ parts? of ' "$out/$name.txt"; then
                echo "error: kerf-cli shot does not say that it drew parts of $name" >&2
                exit 1
              fi
              bash ${./.github/scripts/png-size.sh} "$out/$name.png" 1280 720
            }

            names=(${toString shippedSamples})
            for name in "''${names[@]}"; do
              drawSample "$name"
            done
            for ((i = 0; i < ''${#names[@]}; i++)); do
              for ((j = i + 1; j < ''${#names[@]}; j++)); do
                if cmp -s "$out/''${names[i]}.png" "$out/''${names[j]}.png"; then
                  echo "error: the pictures of ''${names[i]} and ''${names[j]} are the same, byte for byte" >&2
                  exit 1
                fi
              done
            done
            echo "the ''${#names[@]} pictures differ from each other"
          '';
        };

        # Acceptance, "Packaging: the run-time search path of each binary
        # lists the libraries it loads at run time", for kerf-cli.
        #
        # Three parts. The names the flake lists are in the run path. The
        # program starts with nothing in its environment, so the libraries
        # it is linked to are found as well. And the program is watched
        # while it draws and exports: the loader writes down every file it
        # is asked for and who asked, and each name that kerf-cli itself
        # asked for must be in a folder of kerf-cli's run path. A library
        # that another library opens (the Vulkan loader opens the driver) is
        # that library's business and is not judged here.
        runpath-cli = packageCheck "runpath-cli" {
          tools = [ pkgs.patchelf ];
          script = ''
            ${requireInRunpath}
            ${openedBy}
            program=${kerf}/bin/kerf-cli

            echo "--- the names the flake lists"
            requireInRunpath "$program" ${lib.escapeShellArgs gpuSonames}

            echo "--- it starts with an empty environment"
            env -i "$program" --help > /dev/null
            echo "kerf-cli --help: exit 0"

            echo "--- the names kerf-cli opens while it works"
            watched() {
              env -i VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" \
                LD_DEBUG=files LD_DEBUG_OUTPUT="$TMPDIR/loader" "$program" "$@"
            }
            watched shot "$TMPDIR/shot.png" > said.txt
            cat said.txt
            watched demo-step "$TMPDIR/jointed.step"
            watched demo-legs "$TMPDIR/legs.step"

            openedBy "$program" "$TMPDIR"/loader.* > opened.txt

            # The picture came through Vulkan, so the record must show
            # kerf-cli opening the Vulkan loader. If it does not, the record
            # was not understood, and an empty list would pass anything.
            if ! grep -q -F 'backend Vulkan' said.txt; then
              echo "error: the picture was not drawn through Vulkan" >&2
              exit 1
            fi
            if ! grep -q -x -F 'libvulkan.so.1' opened.txt; then
              echo "error: the loader's record does not show kerf-cli opening libvulkan.so.1." >&2
              echo "Its wording has changed; bring this check up to date." >&2
              exit 1
            fi

            while IFS= read -r name; do
              case "$name" in
                */*) echo "kerf-cli: opens $name by its full path, which needs no run path" ;;
                *) requireInRunpath "$program" "$name" ;;
              esac
            done < opened.txt
            cp opened.txt "$out/opened.txt"
          '';
        };

        # The same acceptance item for the app, in the same three parts. The
        # app is watched while it shows 30 frames, once under the X11 server
        # and once under the Wayland compositor, and each name that kerf
        # itself asked the loader for must be in a folder of kerf's run
        # path.
        runpath-app = packageCheck "runpath-app" {
          tools = [
            pkgs.patchelf
            pkgs.xvfb
            pkgs.cage
          ];
          script = ''
            ${requireInRunpath}
            ${openedBy}
            ${startApp}

            echo "--- the names the flake lists"
            requireInRunpath "$appProgram" ${lib.escapeShellArgs (gpuSonames ++ windowSonames)}

            echo "--- it starts with an empty environment"
            env -i "$appProgram" --help > /dev/null
            echo "kerf --help: exit 0"

            echo "--- the names kerf opens under X11"
            startX11
            runApp watched-x11 DISPLAY="$display" VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" \
              LD_DEBUG=files LD_DEBUG_OUTPUT="$TMPDIR/loader-x11" -- --exit-after-frames 30
            stopX11
            openedBy "$appProgram" "$TMPDIR"/loader-x11.* > opened-x11.txt

            echo "--- the names kerf opens under Wayland"
            startWayland
            runApp watched-wayland WAYLAND_DISPLAY="$waylandDisplay" XDG_RUNTIME_DIR="$waylandRuntime" \
              VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" \
              LD_DEBUG=files LD_DEBUG_OUTPUT="$TMPDIR/loader-wayland" -- --exit-after-frames 30
            stopWayland
            openedBy "$appProgram" "$TMPDIR"/loader-wayland.* > opened-wayland.txt

            # Each run drew through Vulkan in a window of that display
            # server, so its record must show kerf opening the Vulkan loader
            # and that server's client library. If it does not, the record
            # was not understood, and an empty list would pass anything.
            requireRecorded() {
              local record="$1" name
              shift
              for name in "$@"; do
                if ! grep -q -x -F "$name" "$record"; then
                  echo "error: the loader's record $record does not show kerf opening $name." >&2
                  echo "Its wording has changed; bring this check up to date." >&2
                  exit 1
                fi
              done
            }
            requireRecorded opened-x11.txt libvulkan.so.1 libX11.so.6
            requireRecorded opened-wayland.txt libvulkan.so.1 libwayland-client.so.0

            for server in x11 wayland; do
              echo "--- under $server"
              while IFS= read -r name; do
                case "$name" in
                  */*) echo "kerf: opens $name by its full path, which needs no run path" ;;
                  *) requireInRunpath "$appProgram" "$name" ;;
                esac
              done < "opened-$server.txt"
              cp "opened-$server.txt" "$out/opened-$server.txt"
            done
          '';
        };

        # Spike D, "Starts" (section 6D), under X11: the packaged app with
        # `--exit-after-frames 30` under an X11 server, with the Wayland
        # variable unset. `env -i` gives the app two variables and no more:
        # the display and the software driver's manifest. So the library
        # path is empty, and a library missing from the package cannot hide.
        # `startApp` above has the rule the run is held to.
        #
        # A second run saves the app's own pictures of its window before and
        # after a drag. They are kept as `before.png` and `after.png`.
        start-x11 = packageCheck "start-x11" {
          tools = [ pkgs.xvfb ];
          script = ''
            ${startApp}
            ${startSample}
            startX11
            runApp start DISPLAY="$display" VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" \
              -- --exit-after-frames 30
            runAppForPictures pictures DISPLAY="$display" VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD"
            runAppOnSample sample DISPLAY="$display" VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD"
            stopX11
            cp start.out "$out/said.txt"
            cp sample.out "$out/said-sample.txt"
          '';
        };

        # The same under a Wayland compositor that draws to no screen, with
        # the X11 variable unset. The app gets three variables: the socket's
        # name, the folder the socket is in, and the driver's manifest.
        #
        # The pictures are 1280 x 685 here and 1280 x 800 under X11. There
        # the window has the size the app asks for. Here the compositor
        # gives the window its one output of 1280 x 720, and the app draws
        # its own title bar of 35 pixels in that, as it does under any
        # compositor that leaves the title bar to the program.
        start-wayland = packageCheck "start-wayland" {
          tools = [ pkgs.cage ];
          script = ''
            ${startApp}
            ${startSample}
            startWayland
            runApp start WAYLAND_DISPLAY="$waylandDisplay" XDG_RUNTIME_DIR="$waylandRuntime" \
              VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" -- --exit-after-frames 30
            runAppForPictures pictures WAYLAND_DISPLAY="$waylandDisplay" \
              XDG_RUNTIME_DIR="$waylandRuntime" VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD"
            runAppOnSample sample WAYLAND_DISPLAY="$waylandDisplay" \
              XDG_RUNTIME_DIR="$waylandRuntime" VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD"
            stopWayland
            cp start.out "$out/said.txt"
            cp sample.out "$out/said-sample.txt"
          '';
        };

        # Acceptance, "Packaging: ... the desktop entry passes
        # `desktop-file-validate`, and its program and icon exist".
        #
        # The validator must have nothing to say, warnings included. The
        # program the Exec line names must be in the package, and the Icon
        # name must be a file in the package's icon folders that is
        # well-formed XML. Last, the entry must agree with the app about
        # the window: a desktop finds the entry of a window through the
        # window's app id, on Wayland by the entry's file name and on X11
        # by StartupWMClass.
        #
        # Since milestone 1 the entry also says that Kerf opens project
        # files, and the package describes that type to the desktop
        # (docs/adr/0010-the-project-file.md). Four things must then agree:
        # the type and the ending kerf-io names, the description in
        # share/mime/packages, the entry's MimeType, and what the app takes
        # on its command line. The description is held the way a desktop
        # reads it: `update-mime-database` builds a database from it, and
        # GLib, which GTK programs and most file managers ask, must find
        # the type of a project file in that database beside the standard
        # one.
        desktop-entry =
          pkgs.runCommand "kerf-check-desktop-entry"
            {
              nativeBuildInputs = [
                pkgs.desktop-file-utils
                pkgs.libxml2.bin
              ];
              package = kerf;
              appSource = ./crates/kerf-app/src/main.rs;
              ioSource = ./crates/kerf-io/src/lib.rs;
              # A real project, to be given the name `x.kerf`.
              project = sampleSource appSample;
              # Both are started with `env -i`, so by their full paths.
              updateMimeDatabase = "${pkgs.shared-mime-info}/bin/update-mime-database";
              gio = "${pkgs.glib.bin}/bin/gio";
              # The types every desktop knows before Kerf is installed.
              standardData = "${pkgs.shared-mime-info}/share";
            }
            ''
              entry="$package/share/applications/kerf.desktop"
              if [ ! -f "$entry" ]; then
                echo "error: the package has no share/applications/kerf.desktop" >&2
                exit 1
              fi
              # This check looks at that one entry, so there must be no
              # other that it would pass without having looked at.
              others="$(find "$package/share/applications" -mindepth 1 ! -name kerf.desktop | sort)"
              if [ -n "$others" ]; then
                echo "error: the package installs more under share/applications than kerf.desktop," >&2
                echo "and this check looks at nothing else there:" >&2
                echo "$others" >&2
                exit 1
              fi

              status=0
              desktop-file-validate "$entry" > validator.txt 2>&1 || status=$?
              cat validator.txt
              if [ "$status" -ne 0 ] || [ -s validator.txt ]; then
                echo "error: desktop-file-validate (exit $status) has something to say about the entry" >&2
                exit 1
              fi
              echo "desktop-file-validate: exit 0, nothing to say"

              # One value of one key. Keys are at the start of a line, and
              # the entry has one group.
              value() {
                sed -n "s/^$1=//p" "$entry"
              }

              # The program is the first word of Exec. A bare name is looked
              # for on PATH, which holds the package's bin folder once the
              # package is installed.
              program="$(value Exec | cut -d ' ' -f 1)"
              case "$program" in
                "$package"/*) file="$program" ;;
                /*)
                  echo "error: Exec names $program, which is outside the package" >&2
                  exit 1
                  ;;
                *) file="$package/bin/$program" ;;
              esac
              if [ ! -f "$file" ] || [ ! -x "$file" ]; then
                echo "error: Exec names \"$program\", and the package has no such program ($file)" >&2
                exit 1
              fi
              # A click must start the app, and the package has a second
              # program that shows nothing.
              if [ "$(basename "$file")" != "${kerf.meta.mainProgram}" ]; then
                echo "error: Exec names $program, and the app is ${kerf.meta.mainProgram}" >&2
                exit 1
              fi
              echo "Exec: $program -> $file"

              # A desktop that opens a project puts the file's path where
              # Exec says %f. The app takes one file, named last with no
              # option before it, and its own help must still say so.
              arguments="$(value Exec | cut -s -d ' ' -f 2-)"
              if [ "$arguments" != "%f" ]; then
                echo "error: Exec must hand the app one file, as \"$program %f\". It is \"$(value Exec)\"" >&2
                exit 1
              fi
              usage="$(env -i "$file" --help | sed -n 's/^Usage: //p')"
              case "$usage" in
                *" [FILE]") echo "Exec: %f -> $usage" ;;
                *)
                  echo "error: Exec hands the app a file, and the app's help does not end its usage line" >&2
                  echo "with [FILE]: \"$usage\"" >&2
                  exit 1
                  ;;
              esac

              # An icon name is looked up in the icon theme's folders, with
              # one of the three endings a theme may use.
              icon="$(value Icon)"
              icons=""
              if [ -n "$icon" ] && [ -d "$package/share/icons/hicolor" ]; then
                icons="$(find "$package/share/icons/hicolor" -path '*/apps/*' \
                  \( -name "$icon.svg" -o -name "$icon.png" -o -name "$icon.xpm" \) | sort)"
              fi
              if [ -z "$icons" ]; then
                echo "error: Icon names \"$icon\", and the package has no such icon under share/icons/hicolor" >&2
                exit 1
              fi
              for file in $icons; do
                echo "Icon: $icon -> $file"
                case "$file" in
                  *.svg)
                    if ! xmllint --noout "$file"; then
                      echo "error: $file is not well-formed XML" >&2
                      exit 1
                    fi
                    ;;
                esac
              done

              appId="$(sed -n -E 's/^const APP_ID: &str = "([^"]+)";$/\1/p' "$appSource")"
              if [ -z "$appId" ]; then
                echo "error: cannot read APP_ID from crates/kerf-app/src/main.rs" >&2
                exit 1
              fi
              if [ "$(basename "$entry" .desktop)" != "$appId" ] || [ "$(value StartupWMClass)" != "$appId" ]; then
                echo "error: the window's app id is \"$appId\". The entry must be named $appId.desktop and" >&2
                echo "have StartupWMClass=$appId; it is $(basename "$entry") with StartupWMClass=$(value StartupWMClass)" >&2
                exit 1
              fi
              echo "the window's app id, the entry's name and StartupWMClass: $appId"

              # --- The project file's type.
              #
              # What kerf-io names. Everything below is held against these
              # two, so a change on either side fails here.
              mimeType="$(sed -n -E 's/^pub const MIME_TYPE: &str = "([^"]+)";$/\1/p' "$ioSource")"
              extension="$(sed -n -E 's/^pub const EXTENSION: &str = "([^"]+)";$/\1/p' "$ioSource")"
              if [ -z "$mimeType" ] || [ -z "$extension" ]; then
                echo "error: cannot read MIME_TYPE and EXTENSION from crates/kerf-io/src/lib.rs" >&2
                exit 1
              fi
              echo "kerf-io: a project file ends in .$extension and has the type $mimeType"

              # The entry opens that type and no other.
              if [ "$(value MimeType)" != "$mimeType;" ]; then
                echo "error: the entry's MimeType must be \"$mimeType;\". It is \"$(value MimeType)\"" >&2
                exit 1
              fi
              echo "MimeType: $(value MimeType)"

              description="$package/share/mime/packages/kerf.xml"
              if [ ! -f "$description" ]; then
                echo "error: the package has no share/mime/packages/kerf.xml" >&2
                exit 1
              fi
              # As with the entry: nothing else that would pass unseen. A
              # package also must not install a database of its own, which
              # would collide with every other package's.
              others="$(find "$package/share/mime" -mindepth 1 \
                ! -path "$package/share/mime/packages" ! -path "$description" | sort)"
              if [ -n "$others" ]; then
                echo "error: the package installs more under share/mime than packages/kerf.xml," >&2
                echo "and this check looks at nothing else there:" >&2
                echo "$others" >&2
                exit 1
              fi

              if ! xmllint --noout "$description"; then
                echo "error: $description is not well-formed XML" >&2
                exit 1
              fi
              # `update-mime-database` skips an element it does not know
              # without a word, a misspelt one too. So every element must
              # be one of the five this check goes on to judge, and one of
              # them must be the name a desktop shows for the type.
              inDescription() {
                xmllint --xpath "$1" "$description"
              }
              known="namespace-uri()='http://www.freedesktop.org/standards/shared-mime-info' and (local-name()='mime-info' or local-name()='mime-type' or local-name()='comment' or local-name()='sub-class-of' or local-name()='glob')"
              unknown="$(inDescription "count(//*[not($known)])")"
              if [ "$unknown" != 0 ]; then
                echo "error: the description holds an element that is not mime-info, mime-type, comment," >&2
                echo "sub-class-of or glob ($unknown in all), and this check judges only those five" >&2
                exit 1
              fi
              comment="$(inDescription "normalize-space(//*[local-name()='comment'][not(@*)])")"
              if [ -z "$comment" ]; then
                echo "error: the description has no <comment> in plain English for a desktop to show" >&2
                exit 1
              fi
              echo "the type's name on a desktop: $comment"

              # The database a desktop builds when the package is installed.
              # The tool leaves with status 0 whatever it found, so it must
              # also have nothing to say. Its own folder is on its search
              # path, or it would say that it is not.
              mkdir -p data/mime/packages no-data
              cp "$description" data/mime/packages/kerf.xml
              status=0
              env -i XDG_DATA_HOME="$PWD/no-data" XDG_DATA_DIRS="$PWD/data" \
                "$updateMimeDatabase" "$PWD/data/mime" > updater.txt 2>&1 || status=$?
              cat updater.txt
              if [ "$status" -ne 0 ] || [ -s updater.txt ]; then
                echo "error: update-mime-database (exit $status) has something to say about the description" >&2
                exit 1
              fi
              echo "update-mime-database: exit 0, nothing to say"

              # Exactly the type kerf-io names, found by exactly its ending.
              # A line of globs2 is a weight, a type and a pattern.
              types="$(cat data/mime/types)"
              if [ "$types" != "$mimeType" ]; then
                echo "error: the description must name the one type $mimeType. It names:" >&2
                echo "$types" >&2
                exit 1
              fi
              patterns="$(grep -v '^#' data/mime/globs2 | cut -d : -f 2- || true)"
              if [ "$patterns" != "$mimeType:*.$extension" ]; then
                echo "error: the description must give $mimeType the one pattern *.$extension. It gives:" >&2
                echo "$patterns" >&2
                exit 1
              fi
              echo "the database: $mimeType for *.$extension"

              # What the type says it is a kind of must be a type that the
              # standard database has. The tool does not look.
              while read -r _ parent; do
                if ! grep -q -x -F "$parent" "$standardData/mime/types"; then
                  echo "error: the description makes $mimeType a kind of $parent, which is no standard type" >&2
                  exit 1
                fi
                echo "the database: $mimeType is a kind of $parent"
              done < data/mime/subclasses

              # A real project under the name x.kerf, asked about the way a
              # file manager asks: through GLib, with Kerf's database beside
              # the standard one. The same bytes under another name are the
              # control: they must not come out as a Kerf project.
              typeOf() {
                env -i XDG_DATA_HOME="$PWD/no-data" XDG_DATA_DIRS="$PWD/data:$standardData" GIO_USE_VFS=local \
                  "$gio" info --attributes=standard::content-type "$1" \
                  | sed -n 's/^ *standard::content-type: //p'
              }
              cp "$project" "x.$extension"
              cp "$project" x.toml
              found="$(typeOf "x.$extension")"
              control="$(typeOf x.toml)"
              echo "x.$extension: $found"
              echo "x.toml: $control"
              if [ "$found" != "$mimeType" ]; then
                echo "error: a file named x.$extension has the type \"$found\" on a desktop, and it must be $mimeType" >&2
                exit 1
              fi
              if [ -z "$control" ] || [ "$control" = "$mimeType" ]; then
                echo "error: the same file named x.toml has the type \"$control\": the type is not found by the name" >&2
                exit 1
              fi

              mkdir -p "$out"
              cp "$entry" "$out/kerf.desktop"
              cp "$description" "$out/kerf.xml"
            '';
      };
    in
    {
      packages.${system} = {
        default = kerf;
        # For building the pinned Manifold on its own: nix build .#manifold
        inherit manifold;
      };

      apps.${system}.default = {
        type = "app";
        program = lib.getExe kerf;
        meta.description = "Start the Kerf desktop app";
      };

      checks.${system} = checks;

      devShells.${system}.default = pkgs.mkShell {
        name = "kerf";
        packages = [
          pkgs.cargo
          pkgs.rustc
          pkgs.clippy
          pkgs.rustfmt
          pkgs.rust-analyzer
          pkgs.just
          pkgs.cargo-deny
          pkgs.pkg-config
          pkgs.cmake
          pkgs.gh
        ];

        buildInputs = [ occt ];

        # nixpkgs' compiler wrapper adds -D_FORTIFY_SOURCE to every C and C++
        # compile. glibc's checks behind that macro need the optimiser, and a
        # debug build compiles kerf-step's C++ bridge with -O0, so there the
        # macro does nothing but make glibc warn on every file ("_FORTIFY_SOURCE
        # requires compiling with optimization"). The shell leaves the macro
        # out. This is the dev shell only: `nix build` and every flake check
        # compile in their own derivations, with nixpkgs' full hardening.
        hardeningDisable = [ "fortify" ];

        env = nativeEnv // {
          KERF_LAVAPIPE_ICD = lavapipeIcd;
          KERF_DBUS_DAEMON = dbusDaemon;
        };

        shellHook = ''
          # The source folder is synchronised between machines, so cargo's
          # output must stay out of it. Each checkout has a folder of its
          # own, named by its path: in a shared folder a review of milestone
          # 0 found one checkout running what another had built.
          if [ -z "''${CARGO_TARGET_DIR:-}" ]; then
            checkout="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
            export CARGO_TARGET_DIR="$HOME/.cache/kerf/target-$(printf '%s' "$checkout" | sha256sum | cut -c 1-12)"
            unset checkout
          fi

          # Programs built by cargo are not patched the way the package is, so
          # they find the libraries they open by name through this path.
          export LD_LIBRARY_PATH="${appLibraryPath}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        '';
      };
    };
}
