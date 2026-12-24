// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Builds the C++ bridge to OpenCASCADE when the `step` feature is on.
//!
//! Without the feature this script does nothing, so the crate then needs no
//! C++ compiler and no OpenCASCADE, and builds on every system.

use std::process::ExitCode;

fn main() -> ExitCode {
    println!("cargo::rerun-if-changed=build.rs");

    #[cfg(feature = "step")]
    if let Err(message) = bridge::build() {
        // One instruction per line: cargo reads each line on its own.
        for line in message.lines() {
            println!("cargo::error={line}");
        }
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

#[cfg(feature = "step")]
mod bridge {
    use std::env;
    use std::path::PathBuf;

    /// The folder that holds OpenCASCADE's headers, such as
    /// `Standard_Version.hxx`.
    const INCLUDE_VARIABLE: &str = "KERF_OCCT_INCLUDE_DIR";
    /// The folder that holds OpenCASCADE's shared libraries, such as
    /// `libTKernel.so`.
    const LIBRARY_VARIABLE: &str = "KERF_OCCT_LIB_DIR";

    /// A header every OpenCASCADE install has. Its presence is how a wrong
    /// include folder is told apart from a missing variable.
    const KNOWN_HEADER: &str = "Standard_Version.hxx";

    /// The OpenCASCADE libraries that `cpp/shim.cc` calls into, lowest
    /// first, each with what the shim takes from it. They are linked
    /// dynamically. Each of them loads the libraries it needs in turn, so
    /// this list holds only what the shim itself names.
    ///
    /// The list was made by looking up every undefined symbol of the
    /// compiled shim in the libraries' export tables, not from memory. When
    /// the shim starts to use a class from another library, the link fails
    /// with "undefined reference" and "DSO missing from command line", and
    /// names the library to add here.
    const LIBRARIES: &[(&str, &str)] = &[
        (
            "TKernel",
            "handles, type descriptors, memory, text, Standard_Failure, Message",
        ),
        ("TKMath", "TopLoc_Location, gp_Trsf, Bnd_Box"),
        ("TKG3d", "GProp_GProps, which holds the volume"),
        ("TKBRep", "TopExp, TopExp_Explorer, the shapes themselves"),
        (
            "TKTopAlgo",
            "BRepCheck, BRepGProp, BRepBndLib, BRepBuilderAPI",
        ),
        ("TKPrim", "BRepPrimAPI_MakeBox, BRepPrimAPI_MakePrism"),
        ("TKBO", "BRepAlgoAPI_Fuse, _Cut and _Common"),
        ("TKShHealing", "ShapeUpgrade_UnifySameDomain"),
        ("TKLCAF", "TDocStd_Document, TDataStd_Name"),
        ("TKXCAF", "XCAFDoc_DocumentTool, XCAFDoc_ShapeTool"),
        (
            "TKXSBase",
            "Interface_InterfaceModel, to go through a STEP model's records",
        ),
        (
            "TKDESTEP",
            "STEPCAFControl_Writer, DESTEP_Parameters, APIHeaderSection_MakeHeader",
        ),
    ];

    /// The folder named by `variable`, or a message that says what to set.
    fn folder(variable: &str, holds: &str) -> Result<PathBuf, String> {
        println!("cargo::rerun-if-env-changed={variable}");
        let how_to_fix = format!(
            "Set {variable} to the folder that holds {holds}.\n\
             The flake sets it inside `nix develop` and in every Nix build. \
             Or build without the feature: STEP export then reports that it \
             was not built."
        );
        let Some(value) = env::var_os(variable).filter(|value| !value.is_empty()) else {
            return Err(format!(
                "kerf-step's `step` feature needs OpenCASCADE, and {variable} is not set.\n\
                 {how_to_fix}"
            ));
        };
        let folder = PathBuf::from(value);
        if !folder.is_dir() {
            return Err(format!(
                "{variable} is `{}`, which is not a folder.\n{how_to_fix}",
                folder.display()
            ));
        }
        Ok(folder)
    }

    /// Compiles the bridge and the shim, and tells cargo what to link.
    pub fn build() -> Result<(), String> {
        let include = folder(INCLUDE_VARIABLE, "OpenCASCADE's headers (*.hxx)")?;
        let libraries = folder(
            LIBRARY_VARIABLE,
            "OpenCASCADE's shared libraries (libTK*.so)",
        )?;
        if !include.join(KNOWN_HEADER).is_file() {
            return Err(format!(
                "{INCLUDE_VARIABLE} is `{}`, but there is no {KNOWN_HEADER} in it.\n\
                 Set it to the folder that holds OpenCASCADE's headers themselves, \
                 which is often `include/opencascade` and not `include`.",
                include.display()
            ));
        }
        // Cargo's instructions are lines of text, so the path must be text.
        let Some(library_folder) = libraries.to_str() else {
            return Err(format!(
                "{LIBRARY_VARIABLE} is `{}`, which is not valid UTF-8, and cargo \
                 cannot pass such a path to the linker.",
                libraries.display()
            ));
        };

        for source in ["src/occt.rs", "cpp/shim.h", "cpp/shim.cc"] {
            println!("cargo::rerun-if-changed={source}");
        }

        // OpenCASCADE's headers are named as an external folder, so warnings
        // inside them are not reported as ours.
        cxx_build::bridge("src/occt.rs")
            .file("cpp/shim.cc")
            .std("c++17")
            .include_external(&include)
            .try_compile("kerf-step-occt")
            .map_err(|error| {
                format!(
                    "the C++ bridge to OpenCASCADE did not compile: {error}\n\
                     Headers were taken from {INCLUDE_VARIABLE} = `{}`.",
                    include.display()
                )
            })?;

        // After the shim's own archive, so the linker already knows which
        // symbols these libraries have to provide.
        println!("cargo::rustc-link-search=native={library_folder}");
        for (library, _what_the_shim_takes) in LIBRARIES {
            println!("cargo::rustc-link-lib=dylib={library}");
        }
        Ok(())
    }
}
