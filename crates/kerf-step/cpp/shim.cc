// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The only file in Kerf that includes OpenCASCADE.

#include "kerf-step/cpp/shim.h"
#include "kerf-step/src/occt.rs.h"

#include <exception>
#include <stdexcept>
#include <string>

#include <BRepAlgoAPI_Cut.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepGProp.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <GProp_GProps.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <STEPControl_StepModelType.hxx>
#include <STEPControl_Writer.hxx>
#include <Standard_Failure.hxx>
#include <Standard_Type.hxx>
#include <Standard_Version.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Solid.hxx>
#include <gp_Pnt.hxx>

// docs/milestone-0-plan.md pins OpenCASCADE 7.9. Another release may throw
// other types or write another file, so it has to be tested before it is
// allowed here.
#if OCC_VERSION_MAJOR != 7 || OCC_VERSION_MINOR != 9
#error "kerf-step is written for and tested with OpenCASCADE 7.9. KERF_OCCT_INCLUDE_DIR names another release."
#endif

namespace kerf_step {

namespace {

TopoDS_Shape make_box(const BoxMm &box) {
  // Throws Standard_DomainError when the box has no size along an axis.
  return BRepPrimAPI_MakeBox(gp_Pnt(box.min[0], box.min[1], box.min[2]),
                             gp_Pnt(box.max[0], box.max[1], box.max[2]))
      .Shape();
}

} // namespace

double write_box_cut_step(const BoxMm &stock, const BoxMm &cut,
                          rust::Str path) {
  const TopoDS_Shape stock_shape = make_box(stock);
  const TopoDS_Shape cut_shape = make_box(cut);

  BRepAlgoAPI_Cut operation(stock_shape, cut_shape);
  if (!operation.IsDone() || operation.HasErrors()) {
    throw std::runtime_error("OpenCASCADE could not make the cut");
  }

  // A cut gives a compound that holds the solids. Written as it is, the file
  // would hold a compound and not a solid, so the one solid is taken out.
  TopoDS_Solid solid;
  int solids = 0;
  for (TopExp_Explorer each(operation.Shape(), TopAbs_SOLID); each.More();
       each.Next()) {
    if (solids == 0) {
      solid = TopoDS::Solid(each.Current());
    }
    ++solids;
  }
  if (solids != 1) {
    throw std::runtime_error("the cut left " + std::to_string(solids) +
                             " solids, and exactly 1 is needed");
  }
  if (!BRepCheck_Analyzer(solid).IsValid()) {
    throw std::runtime_error("the cut left a solid that is not valid");
  }

  GProp_GProps properties;
  BRepGProp::VolumeProperties(solid, properties);

  // The writer's unit is millimetres unless it is told otherwise.
  STEPControl_Writer writer;
  if (writer.Transfer(solid, STEPControl_AsIs) != IFSelect_RetDone) {
    throw std::runtime_error("OpenCASCADE could not turn the solid into STEP");
  }
  const std::string file(path.data(), path.size());
  if (writer.Write(file.c_str()) != IFSelect_RetDone) {
    throw std::runtime_error("OpenCASCADE could not write the file " + file);
  }

  return properties.Mass();
}

std::string describe_current_exception() noexcept {
  try {
    throw;
  } catch (const Standard_Failure &failure) {
    // The type name says the most: OpenCASCADE often throws with no message.
    std::string text = failure.DynamicType()->Name();
    const char *message = failure.GetMessageString();
    if (message != nullptr && message[0] != '\0') {
      text += ": ";
      text += message;
    }
    return text;
  } catch (const std::exception &error) {
    return error.what();
  } catch (...) {
    return "a C++ exception of an unknown type";
  }
}

} // namespace kerf_step
