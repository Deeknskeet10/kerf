# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Manifold as static libraries, for the `manifold3d` crate.
#
# nixpkgs ships Manifold 3.5.x. `manifold3d-sys` 4.0.1 calls Manifold through
# hand-written declarations for exactly v4.0.0 and cannot check what it is
# linked to, so the version here must equal the `MANIFOLD_VERSION` constant in
# that crate's build script. The test `links_manifold_4_0_0` in `kerf-geom` is
# the guard.
#
# The flags are the ones the crate's own build script passes to CMake when it
# builds Manifold itself (as it does on Windows and macOS), so all three
# systems get the same configuration: static, C bindings, no parallel backend.
# `MANIFOLD_DOWNLOADS=OFF` makes a missing dependency an error instead of a
# download, which the Nix sandbox would block anyway.
{
  lib,
  stdenv,
  fetchFromGitHub,
  cmake,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "manifold-static";
  version = "4.0.0";

  src = fetchFromGitHub {
    owner = "elalish";
    repo = "manifold";
    tag = "v${finalAttrs.version}";
    hash = "sha256-YY23KZNF4xT//RcO8Mp/r7IDf95frtY21TdXU6ClO+g=";
  };

  nativeBuildInputs = [ cmake ];

  cmakeFlags = [
    (lib.cmakeBool "BUILD_SHARED_LIBS" false)
    (lib.cmakeBool "CMAKE_POSITION_INDEPENDENT_CODE" true)
    (lib.cmakeBool "MANIFOLD_CBIND" true)
    (lib.cmakeBool "MANIFOLD_PAR" false)
    (lib.cmakeBool "MANIFOLD_TEST" false)
    (lib.cmakeBool "MANIFOLD_PYBIND" false)
    (lib.cmakeBool "MANIFOLD_JSBIND" false)
    (lib.cmakeBool "MANIFOLD_DOWNLOADS" false)
  ];

  # The crate's build script requires both archives directly in the folder
  # named by MANIFOLD3D_LIB_DIR. Fail here, with a clear message, if a future
  # Manifold installs them elsewhere or stops building one of them.
  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    for archive in libmanifold.a libmanifoldc.a; do
      if [ ! -f "$out/lib/$archive" ]; then
        echo "manifold: $out/lib/$archive is missing" >&2
        exit 1
      fi
    done
    runHook postInstallCheck
  '';

  meta = {
    description = "Geometry library for topological robustness (static, C bindings, no TBB)";
    homepage = "https://github.com/elalish/manifold";
    license = lib.licenses.asl20;
    platforms = lib.platforms.linux;
  };
})
