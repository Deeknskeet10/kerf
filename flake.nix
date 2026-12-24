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
      # `package-runpath` check requires every one of them to be found through
      # the program's run path.
      gpuSonames = [
        "libvulkan.so.1"
        "libEGL.so.1"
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
      # driver. A new check is one entry in `checks` below:
      #
      #   render = packageCheck "render" {
      #     tools = [ pkgs.imagemagick ];
      #     script = ''
      #       VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" kerf-cli shot "$out/shot.png"
      #     '';
      #   };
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

        # The installed programs start, and every library they open by name
        # at run time is found through their own run path.
        package-runpath = packageCheck "runpath" {
          tools = [ pkgs.patchelf ];
          script = ''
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

            requireInRunpath ${kerf}/bin/kerf ${lib.escapeShellArgs (gpuSonames ++ windowSonames)}
            requireInRunpath ${kerf}/bin/kerf-cli ${lib.escapeShellArgs gpuSonames}

            # Starts and exits 0 with an empty library path. This proves the
            # libraries it is linked to (not opened by name) are found too.
            kerf-cli --help > /dev/null
            echo "kerf-cli --help: exit 0"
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
