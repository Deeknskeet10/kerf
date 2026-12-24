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
      # be found through the program's run path. `runpath-cli` also watches
      # kerf-cli run and fails on a name that is opened and is not found
      # that way, so this list cannot fall behind for that program.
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
        ];
      };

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
              VK_DRIVER_FILES = lavapipeIcd;
              WGPU_BACKEND = "vulkan";
              LD_LIBRARY_PATH = appLibraryPath;
            };
          }
        );

        # One version each of wgpu, egui and winit. See deny.toml.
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
            done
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

            cat "$TMPDIR"/loader.* > loader.txt
            grep -F "dynamically loaded by $program [" loader.txt \
              | sed -E 's|^.*file=([^ ]+) \[.*$|\1|' | sort -u > opened.txt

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

        # The same acceptance item for the app, so far by the flake's list
        # only: the names winit and wgpu open are in kerf's run path.
        runpath-app = packageCheck "runpath-app" {
          tools = [ pkgs.patchelf ];
          script = ''
            ${requireInRunpath}
            requireInRunpath ${kerf}/bin/kerf ${lib.escapeShellArgs (gpuSonames ++ windowSonames)}
          '';
        };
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
        };

        shellHook = ''
          # The source folder is synchronised between machines, so cargo's
          # output must stay out of it.
          export CARGO_TARGET_DIR="''${CARGO_TARGET_DIR:-$HOME/.cache/kerf/target}"

          # Programs built by cargo are not patched the way the package is, so
          # they find the libraries they open by name through this path.
          export LD_LIBRARY_PATH="${appLibraryPath}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        '';
      };
    };
}
