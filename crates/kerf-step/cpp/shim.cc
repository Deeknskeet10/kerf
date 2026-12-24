// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The only file in Kerf that includes OpenCASCADE.

#include "kerf-step/cpp/shim.h"
#include "kerf-step/src/occt.rs.h"

#include <cmath>
#include <cstddef>
#include <exception>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include <APIHeaderSection_MakeHeader.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepCheck.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepCheck_ListIteratorOfListOfStatus.hxx>
#include <BRepCheck_ListOfStatus.hxx>
#include <BRepCheck_Result.hxx>
#include <BRepGProp.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <Bnd_Box.hxx>
#include <DESTEP_Parameters.hxx>
#include <GProp_GProps.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <Message.hxx>
#include <Message_Messenger.hxx>
#include <Message_PrinterOStream.hxx>
#include <STEPCAFControl_Writer.hxx>
#include <STEPControl_StepModelType.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <Standard_Failure.hxx>
#include <Standard_Type.hxx>
#include <Standard_Version.hxx>
#include <StepData_StepModel.hxx>
#include <StepRepr_NextAssemblyUsageOccurrence.hxx>
#include <TCollection_ExtendedString.hxx>
#include <TCollection_HAsciiString.hxx>
#include <TDF_Label.hxx>
#include <TDF_LabelMap.hxx>
#include <TDataStd_Name.hxx>
#include <TDocStd_Document.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Solid.hxx>
#include <UnitsMethods_LengthUnit.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>
#include <gp_Dir.hxx>
#include <gp_Pln.hxx>
#include <gp_Pnt.hxx>
#include <gp_Trsf.hxx>
#include <gp_Vec.hxx>

// docs/milestone-0-plan.md pins OpenCASCADE 7.9. Another release may throw
// other types or write another file, so it has to be tested before it is
// allowed here.
#if OCC_VERSION_MAJOR != 7 || OCC_VERSION_MINOR != 9
#error "kerf-step is written for and tested with OpenCASCADE 7.9. KERF_OCCT_INCLUDE_DIR names another release."
#endif

namespace kerf_step {

namespace {

// ---------------------------------------------------------------------------
// Building a solid from its tree.
//
// A null shape stands for the empty solid throughout. OpenCASCADE has no
// shape for "nothing": a boolean operation that leaves nothing gives a
// compound with nothing in it, and must not be handed a null shape. So the
// operations below are never called with an empty side, and what they give
// back is made null when no solid is in it.
// ---------------------------------------------------------------------------

bool is_empty(const TopoDS_Shape &shape) {
  return shape.IsNull() || !TopExp_Explorer(shape, TopAbs_SOLID).More();
}

// `count` of the numbers, starting at `first`. Rust builds the nodes so that
// this never fails; it is checked all the same, because reading past the end
// of the numbers would be a fault no handler can catch.
const double *numbers_at(rust::Slice<const double> numbers, std::size_t first,
                         std::size_t count) {
  if (first > numbers.size() || count > numbers.size() - first) {
    throw std::out_of_range("a node names numbers that were not given");
  }
  return numbers.data() + first;
}

// The last `count` solids made, in the order they were made, taken off the
// list.
std::vector<TopoDS_Shape> take(std::vector<TopoDS_Shape> &made,
                               std::size_t count) {
  if (count > made.size()) {
    throw std::invalid_argument(
        "a node combines more solids than were made before it");
  }
  const auto first = made.end() - static_cast<std::ptrdiff_t>(count);
  std::vector<TopoDS_Shape> taken(first, made.end());
  made.erase(first, made.end());
  return taken;
}

// Six numbers: the corner with the lowest X, Y and Z, then the opposite one.
TopoDS_Shape make_box(const double *corners) {
  // Throws Standard_DomainError when the box has no size along an axis.
  return BRepPrimAPI_MakeBox(gp_Pnt(corners[0], corners[1], corners[2]),
                             gp_Pnt(corners[3], corners[4], corners[5]))
      .Shape();
}

// Three numbers for each corner of the outline, as points in space, then
// three for the push that carries the outline to the far end. The corners
// run counter-clockwise seen from the end they are pushed toward.
TopoDS_Shape make_prism(const double *points, std::size_t corners) {
  BRepBuilderAPI_MakePolygon outline;
  for (std::size_t corner = 0; corner < corners; ++corner) {
    const double *point = points + 3 * corner;
    outline.Add(gp_Pnt(point[0], point[1], point[2]));
  }
  outline.Close();
  if (!outline.IsDone()) {
    throw std::runtime_error("OpenCASCADE could not close a prism's outline");
  }

  const double *push = points + 3 * corners;
  const gp_Vec along(push[0], push[1], push[2]);
  // The plane is given, not found from the corners, so that it looks the way
  // the prism is pushed. Seen from that side the outline runs
  // counter-clockwise, which makes it the outer edge of the face.
  const gp_Pln plane(gp_Pnt(points[0], points[1], points[2]), gp_Dir(along));
  BRepBuilderAPI_MakeFace face(plane, outline.Wire(), Standard_True);
  if (!face.IsDone()) {
    throw std::runtime_error(
        "OpenCASCADE could not make a face from a prism's outline");
  }
  return BRepPrimAPI_MakePrism(face.Face(), along).Shape();
}

// Twelve numbers: the three rows of a rotation, each followed by that row's
// part of the shift.
gp_Trsf rigid_move(const double *rows) {
  gp_Trsf move;
  move.SetValues(rows[0], rows[1], rows[2], rows[3], rows[4], rows[5], rows[6],
                 rows[7], rows[8], rows[9], rows[10], rows[11]);
  // SetValues takes any matrix, and splits it into a scale and a rotation.
  // Rust has checked that this one is a rotation, so the scale differs from
  // one only by rounding. Anything else here means the check was skipped;
  // the comparison is written so that a scale that is not a number fails
  // it too.
  if (!(std::abs(move.ScaleFactor() - 1.0) <= 1e-6)) {
    throw std::invalid_argument("a move is not a rotation and a shift");
  }
  // A shape's location must hold no scale at all, however near to one: the
  // calls below that place a shape ask OpenCASCADE to throw if it finds
  // one. So what rounding left of it is set aside.
  move.SetScaleFactor(1.0);
  return move;
}

// One boolean operation on two solids, neither of them empty.
template <typename Operation>
TopoDS_Shape combine(const TopoDS_Shape &first, const TopoDS_Shape &second,
                     const char *what) {
  Operation operation(first, second);
  if (!operation.IsDone() || operation.HasErrors()) {
    std::ostringstream said;
    operation.DumpErrors(said);
    throw std::runtime_error(std::string("OpenCASCADE could not ") + what +
                             ": " + said.str());
  }
  const TopoDS_Shape result = operation.Shape();
  return is_empty(result) ? TopoDS_Shape() : result;
}

// The solid a tree stands for, or a null shape if nothing is left of it.
//
// The nodes are in postfix order, so the tree is worked off with a list of
// the solids made so far, and without recursion: how deep a tree is nested
// costs no stack here.
//
// Solids are combined two at a time, in the order they were given. One
// operation on the whole list would be quicker, but OpenCASCADE's rules for
// several solids on one side that overlap each other are harder to state
// than "the first, then each of the others in turn".
TopoDS_Shape build(rust::Slice<const Node> nodes,
                   rust::Slice<const double> numbers) {
  std::vector<TopoDS_Shape> made;
  for (const Node &node : nodes) {
    switch (node.kind) {
    case NodeKind::Cuboid:
      made.push_back(make_box(numbers_at(numbers, node.numbers, 6)));
      break;
    case NodeKind::Prism: {
      // Checked before the multiplication, so that it cannot overflow.
      if (node.count < 3 || node.count > numbers.size()) {
        throw std::invalid_argument(
            "a prism's outline has too few corners, or more than were given");
      }
      made.push_back(make_prism(
          numbers_at(numbers, node.numbers, 3 * node.count + 3), node.count));
      break;
    }
    case NodeKind::Union: {
      TopoDS_Shape all;
      for (const TopoDS_Shape &each : take(made, node.count)) {
        if (is_empty(each)) {
          continue;
        }
        all = all.IsNull() ? each
                           : combine<BRepAlgoAPI_Fuse>(all, each,
                                                       "join two solids");
      }
      made.push_back(all);
      break;
    }
    case NodeKind::Difference: {
      // The cutters lie on top of the solid they cut.
      if (node.count >= made.size()) {
        throw std::invalid_argument(
            "a node cuts a solid that was not made before it");
      }
      const std::vector<TopoDS_Shape> cutters = take(made, node.count);
      TopoDS_Shape left = take(made, 1)[0];
      for (const TopoDS_Shape &cutter : cutters) {
        if (is_empty(left)) {
          break;
        }
        if (!is_empty(cutter)) {
          left = combine<BRepAlgoAPI_Cut>(left, cutter,
                                          "cut one solid out of another");
        }
      }
      made.push_back(is_empty(left) ? TopoDS_Shape() : left);
      break;
    }
    case NodeKind::Intersection: {
      if (node.count == 0) {
        throw std::invalid_argument("a node is an intersection of nothing");
      }
      TopoDS_Shape shared;
      bool first = true;
      for (const TopoDS_Shape &each : take(made, node.count)) {
        if (first) {
          shared = each;
          first = false;
        } else if (!is_empty(shared)) {
          shared = is_empty(each)
                       ? TopoDS_Shape()
                       : combine<BRepAlgoAPI_Common>(
                             shared, each, "find what two solids share");
        }
      }
      made.push_back(is_empty(shared) ? TopoDS_Shape() : shared);
      break;
    }
    case NodeKind::Moved: {
      const gp_Trsf move = rigid_move(numbers_at(numbers, node.numbers, 12));
      const TopoDS_Shape inner = take(made, 1)[0];
      // A rigid move changes no geometry: the shape is given a location.
      made.push_back(is_empty(inner) ? TopoDS_Shape()
                                     : inner.Moved(TopLoc_Location(move), Standard_True));
      break;
    }
    default:
      throw std::invalid_argument("a node is of a kind this shim does not know");
    }
  }
  if (made.size() != 1) {
    throw std::invalid_argument("a tree does not come down to one solid");
  }
  return made[0];
}

// ---------------------------------------------------------------------------
// Judging what was built.
// ---------------------------------------------------------------------------

// How many solids a shape holds, and the first of them.
std::size_t count_solids(const TopoDS_Shape &shape, TopoDS_Solid &first) {
  std::size_t solids = 0;
  if (shape.IsNull()) {
    return solids;
  }
  for (TopExp_Explorer each(shape, TopAbs_SOLID); each.More(); each.Next()) {
    if (solids == 0) {
      first = TopoDS::Solid(each.Current());
    }
    ++solids;
  }
  return solids;
}

// The one solid in a shape that an operation was meant to leave as one.
TopoDS_Solid only_solid(const TopoDS_Shape &shape, const char *after) {
  TopoDS_Solid solid;
  const std::size_t solids = count_solids(shape, solid);
  if (solids != 1) {
    throw std::runtime_error(std::string(after) + " left " +
                             std::to_string(solids) +
                             " solids where there was one");
  }
  return solid;
}

// The same solid with no location of its own.
//
// A tree whose outermost node is a move gives a solid that carries the move
// as a location. Written like that, the file would hold the part as it was
// before the move, and the move would be folded into where the part stands.
// So the move is worked into the geometry here, and the part in the file is
// the part in its own frame, standing where the caller said.
TopoDS_Solid without_location(const TopoDS_Solid &solid) {
  if (solid.Location().IsIdentity()) {
    return solid;
  }
  const gp_Trsf move = solid.Location().Transformation();
  const TopoDS_Shape bare = solid.Located(TopLoc_Location());
  BRepBuilderAPI_Transform worked(bare, move, Standard_True);
  if (!worked.IsDone()) {
    throw std::runtime_error(
        "OpenCASCADE could not work a move into a solid's geometry");
  }
  return only_solid(worked.Shape(), "working a move into the geometry");
}

double volume_of(const TopoDS_Shape &shape) {
  GProp_GProps properties;
  BRepGProp::VolumeProperties(shape, properties);
  return properties.Mass();
}

void add_names(const BRepCheck_ListOfStatus &found,
               std::set<std::string> &names) {
  for (BRepCheck_ListIteratorOfListOfStatus each(found); each.More();
       each.Next()) {
    if (each.Value() == BRepCheck_NoError) {
      continue;
    }
    std::ostringstream name;
    BRepCheck::Print(each.Value(), name);
    std::string text = name.str();
    while (!text.empty() && (text.back() == '\n' || text.back() == ' ')) {
      text.pop_back();
    }
    names.insert(text);
  }
}

// Empty if OpenCASCADE calls the solid valid. Otherwise what it objects to:
// the names of its own checks that failed, in alphabetical order.
std::string faults_of(const TopoDS_Solid &solid) {
  const BRepCheck_Analyzer analyzer(solid);
  if (analyzer.IsValid()) {
    return std::string();
  }
  const char *const unexplained =
      "OpenCASCADE calls it invalid and gives no reason";
  // Whatever goes wrong while the reasons are gathered, the solid is still
  // invalid, and that is what must be reported.
  try {
    std::set<std::string> names;
    for (const TopAbs_ShapeEnum kind :
         {TopAbs_SOLID, TopAbs_SHELL, TopAbs_FACE, TopAbs_WIRE, TopAbs_EDGE,
          TopAbs_VERTEX}) {
      for (TopExp_Explorer each(solid, kind); each.More(); each.Next()) {
        const Handle(BRepCheck_Result) &result =
            analyzer.Result(each.Current());
        if (result.IsNull()) {
          continue;
        }
        add_names(result->Status(), names);
        // A fault of a piece within a larger piece, such as a wire that
        // does not close within its face, is kept under the larger piece.
        for (result->InitContextIterator(); result->MoreShapeInContext();
             result->NextShapeInContext()) {
          add_names(result->StatusOnShape(), names);
        }
      }
    }
    std::string text;
    for (const std::string &name : names) {
      text += text.empty() ? "" : ", ";
      text += name;
    }
    return text.empty() ? unexplained : text;
  } catch (...) {
    return unexplained;
  }
}

// Coplanar faces that touch become one face, and edges in one line become
// one edge, so that the number of faces is the number a person would count.
// A cut that ends in a face of the part, or a tenon joined to an end, would
// otherwise leave that face in pieces.
//
// This must change neither the volume nor the validity. Validity is checked
// by the caller; the volume is checked here.
TopoDS_Solid merge_flat_faces(const TopoDS_Solid &solid) {
  ShapeUpgrade_UnifySameDomain merge(solid, Standard_True, Standard_True,
                                     Standard_False);
  merge.Build();
  const TopoDS_Solid merged =
      only_solid(merge.Shape(), "merging the coplanar faces");

  const double before = volume_of(solid);
  const double after = volume_of(merged);
  if (!(std::abs(after - before) <= 1e-9 * std::abs(before))) {
    throw std::runtime_error(
        "merging the coplanar faces changed the volume from " +
        std::to_string(before) + " to " + std::to_string(after) + " mm3");
  }
  return merged;
}

// A name as OpenCASCADE keeps one. Only plain ASCII comes this way: the
// assembly's fixed name and the stand-ins for the parts' names.
TCollection_ExtendedString text_of(rust::Str name) {
  const std::string text(name.data(), name.size());
  return TCollection_ExtendedString(text.c_str(), Standard_True);
}

Outcome refuse(Verdict verdict, std::size_t part, std::size_t pieces,
               const std::string &reason) {
  Outcome outcome{};
  outcome.verdict = verdict;
  outcome.part = part;
  outcome.pieces = pieces;
  outcome.reason = rust::String(reason);
  return outcome;
}

// What OpenCASCADE measures of a part where it stands.
Report measure(const TopoDS_Solid &solid, const TopoDS_Shape &placed) {
  Report report{};

  GProp_GProps properties;
  BRepGProp::VolumeProperties(placed, properties);
  report.volume_mm3 = properties.Mass();
  const gp_Pnt centre = properties.CentreOfMass();
  report.centre_of_mass_mm = {centre.X(), centre.Y(), centre.Z()};

  TopTools_IndexedMapOfShape faces;
  TopExp::MapShapes(solid, TopAbs_FACE, faces);
  report.faces = static_cast<std::size_t>(faces.Extent());

  // From the geometry itself, not from a mesh, and with nothing added for
  // tolerance.
  Bnd_Box box;
  BRepBndLib::AddOptimal(placed, box, Standard_False, Standard_False);
  if (box.IsVoid()) {
    throw std::runtime_error("OpenCASCADE found no bounds for a part");
  }
  box.SetGap(0.0);
  double low_x, low_y, low_z, high_x, high_y, high_z;
  box.Get(low_x, low_y, low_z, high_x, high_y, high_z);
  report.min_mm = {low_x, low_y, low_z};
  report.max_mm = {high_x, high_y, high_z};
  return report;
}

} // namespace

Outcome export_step(rust::Slice<const Part> parts,
                    rust::Slice<const Node> nodes,
                    rust::Slice<const double> numbers, rust::Str assembly_name,
                    rust::Str time_stamp) {
  // OpenCASCADE reports the progress of a transfer on standard output. A
  // program that prints the file there would have it spoiled, so the printer
  // is taken away. It belongs to the whole process, and taking it away twice
  // does no harm.
  Message::DefaultMessenger()->RemovePrinters(
      STANDARD_TYPE(Message_PrinterOStream));

  // A document of OpenCASCADE's "XDE" kind is what carries names into a STEP
  // file. It lives in memory only, and its format name is never used.
  const Handle(TDocStd_Document) document =
      new TDocStd_Document(TCollection_ExtendedString("BinXCAF"));
  // The solids are in millimetres. Said here, on the document, so that the
  // writer does not look for the unit in OpenCASCADE's process-wide
  // settings.
  XCAFDoc_DocumentTool::SetLengthUnit(document, 1.0,
                                      UnitsMethods_LengthUnit_Millimeter);
  const Handle(XCAFDoc_ShapeTool) shapes =
      XCAFDoc_DocumentTool::ShapeTool(document->Main());

  // The file holds one assembly, and every part is a component of it. That
  // is how a STEP file says where each of several parts stands.
  const TDF_Label assembly = shapes->NewShape();
  TDataStd_Name::Set(assembly, text_of(assembly_name));

  TDF_LabelMap prototypes;
  rust::Vec<Report> reports;
  for (std::size_t index = 0; index < parts.size(); ++index) {
    const Part &part = parts[index];
    if (part.first_node > nodes.size() ||
        part.nodes > nodes.size() - part.first_node) {
      throw std::out_of_range("a part names nodes that were not given");
    }
    const TopoDS_Shape built = build(
        rust::Slice<const Node>(nodes.data() + part.first_node, part.nodes),
        numbers);

    // A boolean operation gives a compound that holds the solids. Written
    // as it is, the file would hold a compound and not a solid, so the one
    // solid is taken out.
    TopoDS_Solid solid;
    const std::size_t pieces = count_solids(built, solid);
    if (pieces == 0) {
      return refuse(Verdict::Empty, index, 0, std::string());
    }
    if (pieces > 1) {
      return refuse(Verdict::Split, index, pieces, std::string());
    }
    solid = without_location(solid);
    std::string faults = faults_of(solid);
    if (!faults.empty()) {
      return refuse(Verdict::Invalid, index, 1, faults);
    }
    solid = merge_flat_faces(solid);
    faults = faults_of(solid);
    if (!faults.empty()) {
      return refuse(Verdict::Invalid, index, 1,
                    "after its coplanar faces were merged: " + faults);
    }

    // Every part is written the same way: the solid in its own frame, and
    // one placed copy of it in the assembly. That holds for a part that
    // stands at the origin unturned as well, which gets a placement that
    // moves nothing.
    const TopLoc_Location place(rigid_move(part.placement.data()));
    reports.push_back(measure(solid, solid.Located(place, Standard_True)));

    // A placed part is two entries in the document: the solid without its
    // place (the prototype), and a component of the assembly that refers to
    // it and holds the place. The prototype becomes a product in the file
    // and the component becomes a use of that product, and a reader may
    // show either name. An entry that is given no name gets OpenCASCADE's
    // own, such as "SOLID". So both are named.
    //
    // The name that comes in here is not the part's own. It is a short
    // stand-in of plain letters, digits and hyphens, and Rust writes the real
    // name over it in the text that goes back (src/text.rs says why).
    const TDF_Label prototype = shapes->AddShape(solid, Standard_False);
    if (prototype.IsNull() || prototypes.Contains(prototype)) {
      // The same entry twice would mean OpenCASCADE took two parts for one
      // shape, and the file would hold one product where two were meant.
      throw std::runtime_error(
          "OpenCASCADE did not keep a part as an entry of its own");
    }
    prototypes.Add(prototype);
    const TDF_Label component = shapes->AddComponent(assembly, prototype, place);
    if (component.IsNull()) {
      throw std::runtime_error(
          "OpenCASCADE did not add a part to the assembly");
    }
    const TCollection_ExtendedString name = text_of(part.name);
    TDataStd_Name::Set(prototype, name);
    TDataStd_Name::Set(component, name);
  }
  // The assembly's own shape is made from its components only when asked.
  shapes->UpdateAssemblies();

  // Names are all this file carries besides the solids. The writer's other
  // extras are turned off, so that none of that code runs.
  STEPCAFControl_Writer writer;
  writer.SetNameMode(Standard_True);
  writer.SetColorMode(Standard_False);
  writer.SetLayerMode(Standard_False);
  writer.SetPropsMode(Standard_False);
  writer.SetSHUOMode(Standard_False);
  writer.SetDimTolMode(Standard_False);
  writer.SetMaterialMode(Standard_False);
  // The parameters are handed over, so that the writer does not read them
  // from OpenCASCADE's process-wide settings. These two are OpenCASCADE's
  // defaults, written out because the file depends on them.
  DESTEP_Parameters parameters;
  parameters.WriteUnit = UnitsMethods_LengthUnit_Millimeter;
  parameters.WriteSchema = DESTEP_Parameters::WriteMode_StepSchema_AP214IS;
  if (!writer.Transfer(document, parameters, STEPControl_AsIs)) {
    throw std::runtime_error("OpenCASCADE could not turn the parts into STEP");
  }

  const Handle(StepData_StepModel) model = writer.ChangeWriter().Model();
  if (model.IsNull()) {
    throw std::runtime_error("OpenCASCADE made no STEP model");
  }

  // Each use of a part in the assembly carries a number, and OpenCASCADE
  // takes it from a counter that runs for as long as the process does
  // (STEPConstruct_Assembly.cxx). The same parts written twice by one
  // process would get different numbers, and the two files would differ. So
  // the uses are numbered again here, from one, in the order they stand in
  // the file.
  std::size_t uses = 0;
  for (Standard_Integer index = 1; index <= model->NbEntities(); ++index) {
    const Handle(StepRepr_NextAssemblyUsageOccurrence) use =
        Handle(StepRepr_NextAssemblyUsageOccurrence)::DownCast(
            model->Value(index));
    if (!use.IsNull()) {
      ++uses;
      use->SetId(new TCollection_HAsciiString(static_cast<Standard_Integer>(uses)));
    }
  }
  if (uses != parts.size()) {
    throw std::runtime_error("OpenCASCADE wrote " + std::to_string(uses) +
                             " uses of a part in the assembly for " +
                             std::to_string(parts.size()) + " parts");
  }

  // The header was made when the writer was, with the time of that moment.
  // The caller's time replaces it, so that the same parts give the same
  // file.
  APIHeaderSection_MakeHeader header(model);
  if (!header.IsDone()) {
    throw std::runtime_error("OpenCASCADE made a STEP model with no header");
  }
  const std::string stamp(time_stamp.data(), time_stamp.size());
  header.SetTimeStamp(new TCollection_HAsciiString(stamp.c_str()));

  std::ostringstream file;
  if (writer.WriteStream(file) != IFSelect_RetDone || !file) {
    throw std::runtime_error("OpenCASCADE could not write the STEP text");
  }

  Outcome outcome{};
  outcome.verdict = Verdict::Written;
  outcome.part = 0;
  outcome.pieces = 0;
  try {
    outcome.text = rust::String(file.str());
  } catch (const std::invalid_argument &) {
    throw std::runtime_error(
        "OpenCASCADE wrote STEP text that is not valid UTF-8");
  }
  outcome.reports = std::move(reports);
  return outcome;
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
