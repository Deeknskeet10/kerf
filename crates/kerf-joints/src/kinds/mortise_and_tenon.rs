// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The mortise and tenon, blind or through.
//!
//! The part that meets the other with its end (the rail) grows a tenon
//! past that end; the part it meets (the post) has the mortise cut into
//! the side the rail stands against. The tenon is glued in the mortise
//! and its cheeks bear on the mortise's walls, so the joint resists the
//! rail being racked as well as pulled.
//!
//! # How it is laid out
//!
//! Everything is worked out in the rail's own frame
//! (`docs/adr/0001-frames-and-the-grid.md`). Its end at the joint looks
//! along `n`, which is +Z for its top end and -Z for its bottom; the
//! stored end is the shoulder, and the tenon reaches past it, into the
//! post, by its length. The tenon follows the rail, as a shop cuts it: its
//! cheeks are the rail's broad faces. Its width runs along the rail's
//! wider cross size, the *width axis*, and its thickness across the
//! thinner, the *thickness axis*. Only a square rail leaves the choice to
//! the post: then the width runs along the post's grain, so that the walls
//! beside the mortise are long grain. So a rail into a leg with its width
//! along the leg's grain has its mortise along that grain, and a rail on
//! edge into the side of another rail on edge has an upright tenon and a
//! mortise across the other's grain.
//!
//! - Across the thickness axis the tenon is centred on the rail.
//! - Along the width axis it stands back by the *set-back* from the
//!   rail's side nearer the end of the post where the width runs along the
//!   post's grain (at a corner, the end that is level with the rail), and
//!   nearer the side of the post where it runs across (the side along the
//!   rail's own positive axis on a tie): that is the wood left between the
//!   mortise and that end or side. By default it is centred. With the rail
//!   exactly midway along the post's grain, a set-back the user set is
//!   measured from the post's top, or from its bottom when the joint is set
//!   to measure from the other edge; one worked out centres the tenon by
//!   the rail's own sides, the odd half nanometre to its high side. A
//!   mirror swaps the names top and bottom, so a mirrored copy turns the
//!   other-edge setting over (`docs/adr/0017-a-mirrored-copy.md`); the
//!   rail's own axes across it are images, so its centring and its tie
//!   between sides need nothing.
//! - The mortise is the tenon's own box carried into the post's frame
//!   (`kerf_geom::Stance`), so tenon and mortise are complementary to the
//!   nanometre. Where it runs out through a face of the post, through the
//!   side the rail enters, through the far side of a through tenon, or out
//!   of an open end, it reaches [`crate::REACH`] past that face.
//!
//! # Furniture practice and timber framing
//!
//! Kumiki's cutter (`kumiki/joints/workshop/mixed/mortise_and_tenon_joints.py`,
//! MPL-2.0) is the reference for the frame: tenon and mortise built from
//! one marking frame where the rail's centreline meets the shoulder. Its
//! basic sizes are timber-framing ratios (width three quarters of the
//! rail, length three quarters of the post). Kerf's defaults are the
//! furniture maker's, from Christopher Schwarz, "Tenons Rule! So Here Are
//! the Rules on Tenons", Popular Woodworking, shop blog, 31 March 2006
//! (read on 27 December 2026 at
//! <https://www.popularwoodworking.com/techniques/tenons-rule-so-here-are-the-rules-on-tenons>):
//!
//! - "Traditional texts say the tenon's thickness should be one-third the
//!   thickness of the stock being mortised." American Woodworker gives
//!   the rail's side of it: "the tenon should be no more than one-third of
//!   the total thickness of the rail." ("Q & A: Mortise and Tenon
//!   Dimensions", read on 27 December 2026 at
//!   <https://popularwoodworking.com/projects/q-a-mortise-and-tenon-dimensions>).
//!   Kerf reads the two together as a third of the smaller of the two
//!   sizes across the thickness axis, the rail's and the post's: that
//!   reading is Kerf's own.
//! - "The general rule is that the minimum tenon length is five times its
//!   thickness."
//! - "Make the tenon one-half the width of the rail you're cutting it
//!   on", and "if that tenon's width would be greater than six times its
//!   thickness, then you should split it into two (or more tenons)". Kerf
//!   does not split it; it warns, with American Woodworker's reason: "If
//!   the tenon is more than 3-in. wide it is best to cut multiple tenons
//!   to better accommodate the expansion and contraction of the wood
//!   across the grain." The trigger is Schwarz's six times.
//!
//! American Woodworker gives two more that Kerf warns by: "a tenon should
//! be at least twice as long as it is thick.", for every blind tenon
//! whether or not a longer one fits; and "Keeping the sides of the mortise
//! at least as thick as the tenon produces the strongest possible
//! joinery.", for the walls across the tenon's thickness where they are
//! long grain. A rail flush with the post's face, with the default tenon,
//! leaves a wall exactly as thick as the tenon.
//!
//! A blind tenon of five times its thickness can be longer than the post
//! is deep. Kerf then keeps a quarter of the post's depth behind it, the
//! share Kumiki's basic tenon holds back ("Reserve a quarter of the
//! available insertion depth beyond the tenon's tip",
//! `kumiki/joints/workshop/basic_joints.py`). The tenon is also never
//! thicker than it is wide. Every default is rounded down to a whole 1/16
//! in, so that it stays inside the limit it was worked out for, and none
//! depends on the project's units.
//!
//! These rules are Kerf's own:
//!
//! - The wood left between the mortise and an end of the post is short
//!   grain, and is warned about when it is less than the larger of the
//!   tenon's thickness and 3/8 in. It is measured along whichever of the
//!   tenon's axes runs along the post's grain: its width for a rail on
//!   edge into a leg, its thickness for a rail laid flat. "Unless there's a
//!   haunch, set the tenons at least 3/8 in. below the top of the leg"
//!   (Fine Woodworking, "Strong Tenons in Skinny Legs", seen as a search
//!   result only: the page itself was not opened) is where the 3/8 in
//!   comes from. As first built the rule held only along the width, and
//!   only at less than the tenon's thickness. Where the rail lies level
//!   with the end the set-back cannot help, and the words say what can:
//!   move the rail, or use a half lap.
//! - The wood left behind a blind mortise is warned about when it is less
//!   than a quarter of the post's depth, the share the default keeps.
//! - A tenon shorter than five times its thickness is warned about only
//!   where a longer blind tenon would fit, that is when it is shorter than
//!   the length worked out for that post, and never for a through tenon,
//!   and the words name the length that fits. A stub tenon in thin stock
//!   is ordinary work, not a mistake. Nor is it warned about for a tenon
//!   with pegs: five times is the cabinetmaker's rule for a tenon held by
//!   the glue on its cheeks (Schwarz, in "Nothing is Arbitrary", guesses
//!   at "more gluing surface with less-reliable hide glues"), while in a
//!   pegged joint "a tension load on the tenoned member is transferred
//!   into the mortised member by the pegs acting in double shear" (TFEC
//!   Technical Bulletin No. 01, below). What a pegged tenon's length must
//!   give is the wood past its pegs, which the pegs' own warnings hold:
//!   Schwarz's 1 1/4 in to drawbore, and Nichols's end distance for pegs
//!   of 3/4 in and up. A frame's post stands on its sill on a short
//!   tenon, often as short as that (Timber Frame HQ's sill detail cuts
//!   one 2 in long, read on 30 December 2026 at
//!   <https://timberframehq.com/?p=4264>, seen as a search result only).
//!   The twice-its-thickness warning stays for every blind tenon, pegged
//!   or not.
//! - A mortise across the post's grain is warned about only where it is
//!   both longer than half the post's width that way and deeper than half
//!   its thickness: then it cuts through most of the long grain holding
//!   the post together there.
//!
//! # Haunched
//!
//! "A haunched tenon loses one shoulder in order to gain a shortened
//! tenon section (haunch)", and "rails with haunched tenons allow you to
//! mill a continuous groove in the mating stile" (Chris Hedges, "Expert
//! Answers: Demystifying Haunched Tenons", Woodcraft, 13 February 2019,
//! read on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/magazine/expert-answers-demystifying-haunched-tenons>).
//! With the haunched setting on, the haunch fills the set-back between the
//! tenon and the rail's side towards the end of the post, as thick as the
//! tenon, and the mortise is notched for it, out through that end where
//! the rail is level with it. Its length is a setting. "Ideally, the
//! haunch should nearly match the depth of the panel groove", and "Make
//! the haunch about 1⁄64" shorter than the depth of the groove" ("How to
//! Make a Haunched Mortise and Tenon Joint", Woodsmith, 18 February 2026,
//! read on 28 December 2026 at
//! <https://www.woodsmith.com/article/making-haunched-mortise-and-tenons/>).
//! So it is worked out as the groove the groove kind works out in the post
//! at that face (`super::groove::default_depth`: half the thickness in an
//! edge, a third of the post in a broad face, rounded down to 1/16 in),
//! held to 3/8 in, less 1/64 in, off the 1/16 in grid because that is what
//! the source gives: 23/64 in in a stile 3/4 in thick, whose groove is
//! 3/8 in, and 23/64 in in a leg 1 3/4 in square, whose broad face would
//! take a groove of 9/16 in. The cap is Kerf's own reading: the door
//! article's groove is "1/4" wide and 3/8" deep" (`super::housing`), and no
//! source fetched gives a haunch for a leg. Woodcraft's "Kitchen Table"
//! sets the blade 1/2 in high for the haunch's shoulder, but does not say
//! how long the haunch is. The haunch that fills a groove exactly is the
//! groove's own depth. A joint that does not turn the setting on is cut as
//! it always was, so the rules number stays 1. The haunched tenon is the
//! kind's named entry.
//!
//! # Pegged
//!
//! With the pegs set to one or more, round pegs (`kerf_geom::round`) are
//! driven through the post across the tenon's thickness, from face to face,
//! and through the tenon, in a row across its width, each in the middle of
//! its share of the width. Each is a made accessory that sits in the post
//! and locks the joint (`locks`). None is the default, so a joint saved
//! before has none and is cut as it always was; the rules number stays 1.
//! The pegged tenon, two pegs, is the kind's second entry. Pegs need the
//! tenon on edge, its cheeks along the post's grain: through a tenon laid
//! flat they would run along the grain, and are refused.
//!
//! - **Diameter**: half the tenon's thickness, rounded down to 1/16 in and
//!   held between 3/16 and 1 in, which is Kerf's own reading. Marc
//!   Spagnuolo, answering a reader under "Drawbored Mortise & Tenon" (The
//!   Wood Whisperer, 27 March 2012, read on 28 December 2026 at
//!   <https://thewoodwhisperer.com/videos/drawbored-mortise-tenon/>):
//!   "Consider the 1/4″ or even 3/16″ instead", and of a heavier joint "I
//!   might go with 1/4″ or 3/8″". The Timber Frame Engineering Council's
//!   "Capacity of Pegged Connections" (Technical Bulletin No. 01, J. F.
//!   Miller, 2010, read on 28 December 2026 at
//!   <https://www.tfguild.org/publications/timber-framing/view/111/download>)
//!   works its examples with "1-inch diameter red oak pegs", and its
//!   equations "were developed for pegs between 0.75 inches to 1.25 inches
//!   in diameter". So a 1/2 in furniture tenon takes a 1/4 in peg and a
//!   2 in timber tenon a 1 in peg.
//! - **Wood**: a hard wood, even in a softwood frame, said in the pegs'
//!   note. The same bulletin's "Table 2 – Tabulated peg capacities for
//!   various peg / timber species combinations" (read again on 30 December
//!   2026) lists pegs of red maple, birch, white ash, sugar maple, red oak,
//!   locust and white oak only, in frames from Eastern white pine and
//!   Douglas fir to white oak, and its first example is "two 1-inch
//!   diameter red oak pegs securing a tying joint in a Eastern white pine
//!   frame". The Hokkaido report (林産試験場報 No. 541, section 2.1, see
//!   the keyed scarf) used oak: "栓および込栓はカシである". No source read
//!   says the grain must run straight, though the Wood Whisperer's page
//!   carries a reader saying so; Kerf does not say it.
//! - **From the shoulder**: the larger of 3/8 in and one and a half
//!   diameters, rounded up to 1/16 in. Christopher Schwarz, "Nothing is
//!   Arbitrary" (Popular Woodworking, shop blog, 10 September 2005, read on
//!   28 December 2026 at
//!   <https://popularwoodworking.com/techniques/nothing-is-arbitrary>):
//!   "You have to locate the drawbore hole a certain distance in from the
//!   edge of the mortise. I like 3/8″. Any closer and you risk cracking
//!   your stile when you drive in your wooden peg." The one and a half
//!   diameters, which keeps a timber frame's 1 in peg 1 1/2 in in, is
//!   Kerf's own; set nearer than 3/8 in, it is warned about. On the same
//!   page: "And if your tenon is any shorter than 1-1/4″, then you risk
//!   blowing out the grain in the tenon, ruining your mechanical fit", so a
//!   drawbored tenon shorter than 1 1/4 in is warned about in his words.
//! - **Past the pegs**: Sally Nichols, "Determining End & Edge Distance
//!   Criteria for Tenon Joints in Timber Structures" (master's thesis,
//!   University of Tennessee, 2004, abstract read on 28 December 2026 at
//!   <https://trace.tennessee.edu/utk_gradthes/4687>), tested oak pegs
//!   "in order to develop the full shear strength of the peg": "For 1 inch
//!   diameter pegs loaded in the end direction, the recommended end
//!   distance is approximately 2.8 diameters from the end", and for 3/4 in
//!   pegs "approximately 2.5 diameters". Less than 2.8 diameters of tenon
//!   past the centres of pegs of 1 in and up is warned about, and less than
//!   two and a half past thinner ones. To the edge: "For 1 inch diameter
//!   pegs, the recommended edge distance is approximately 2.6 diameters
//!   from the edge", and "For ¾ inch diameter pegs, the recommended edge
//!   distance is approximately 3 diameters". Only the abstract could be
//!   read, and it gives these for the sizes tested, so the edge is held
//!   to them only for pegs of 3/4 in and up: 3 diameters under 1 in, 2.6
//!   from 1 in. The pegs sit each in the middle of its share of the
//!   tenon's width, so they are twice as far from each other as from the
//!   edges; the abstract says nothing of the spacing between pegs, and
//!   Kerf warns of none. Where one peg in the middle would keep the edge
//!   distance and the row does not, the warning says to use one. Pegs are
//!   cut from dowel rod or riven stock, Spagnuolo's "use a dowel plate to
//!   create my own" and Maguire's "I normally use riven wood for this". A peg hole
//!   that would break out of the tenon's end, or out through the post's
//!   face at the shoulder, is refused, as are pegs that do not fit side by
//!   side across the tenon.
//! - **Drawbore**: "you drill the hole in the tenon so it's slightly
//!   offset toward the shoulder", and "on average, 1/16″ offset is probably
//!   a safe bet" (Spagnuolo, as above), who also gives the range: "A softer
//!   wood and a more demanding application might require a 1/8″ offset",
//!   and "A small door frame made from a dense exotic hardwood might
//!   require only 1/32″". The model is the joint driven home,
//!   at zero clearance (ADR 0013), where the peg is straight and the holes
//!   in line, so the offset is not drawn: it is a setting, 1/16 in by
//!   default, whose only effect is a step in the joint's notes. Kumiki's
//!   peg parameters keep the same value as `tenon_hole_offset` ("You
//!   should usually set this to 1-2mm",
//!   `kumiki/joints/workshop/shavings/build_a_butt.py`).
//!
//! The pegs are drawn flush with the post's faces, and the lists give the
//! blank to cut (a trimmed accessory, ADR 0020): 1 in longer than the post
//! is thick, Kerf's own figure, so that one end can be pointed and both
//! sawn off flush, with a note that says so. "After you cut the pins to
//! length, use a chisel or utility knife to sharpen one end into a blunt
//! point", and once driven "use a flush trim saw to trim the excess pin
//! stock" (Spagnuolo, as above); Richard Maguire, "How To Make Wooden
//! Pegs" (The English Woodworker, 5 September 2016, read on 29 December
//! 2026 at <https://www.theenglishwoodworker.com/?p=6302>): "You need to
//! cut your blank much longer than the thickness of the material you're
//! pegging in to", 4 in for a 2 in top. The point is not drawn.
//!
//! # Wedged
//!
//! A through tenon set to be wedged has its mortise flared at both ends,
//! from some way in from the far face to the far face, and two wedges,
//! made accessories that ride with the rail and lock the joint, fill the
//! flares beside the tenon. They are knocked out through the far face.
//! The "Wedged through tenon" entry sets through and wedged. Not wedged is
//! the default, so a joint saved before is cut as it always was.
//!
//! - **Which ends**: the ends along the post's grain. Ken Burton,
//!   "Expert Answers: Avoiding Splits with Wedged Tenons" (Woodcraft, 10
//!   August 2019, updated 18 May 2026, read on 29 December 2026 at
//!   <https://www.woodcraft.com/blogs/shop-knowledge-guides/expert-answers-avoiding-splits-with-wedged-tenons>):
//!   "wedging slots in through tenons should always be oriented
//!   perpendicular to the grain" of the mortised part, so the wedges press
//!   on its end grain and do not split it.
//! - **Slope and depth**: Tom Caspar, "Wedged Mortise and Tenon"
//!   (American Woodworker, July 2006, posted on Popular Woodworking on 20
//!   June 2014, read on 28 December 2026 at
//!   <https://www.popularwoodworking.com/techniques/wedged-mortise-and-tenon/>):
//!   "The taper leans 3 degrees from square", "up to 8 degrees" in a long
//!   mortise, and "Make the taper about three-fourths the depth of the
//!   mortise". Kerf's flare is 1 in 19, the nearest whole run to 3
//!   degrees, and three quarters of the post's depth, rounded down to
//!   1/16 in. Peter Follansbee drives two wedges ("The Wedged Mortise &
//!   Tenon", Popular Woodworking, 24 October 2023).
//!
//! What Kerf draws is the joint driven home with a straight tenon and a
//! wedge in each flare, the shape of the wood the wedge and the spread
//! tenon fill between them. A real wedge is longer than the flare so that
//! it can be driven and trimmed, a saw kerf thicker, and sits in a kerf
//! sawn into the tenon's end, so the lists give the blank to cut (a
//! trimmed accessory, ADR 0020), with a note: as wide as the tenon is
//! thick, 1 in longer than the flare is deep, Caspar's "Raise the blade to
//! make wedges that are about 1" longer than the tenon" read against the
//! flare the wedge fills, and 1/8 in thicker at its head than the flare is
//! wide there, for the kerf, Burton's slot "(typically a heavy 1/8")".
//! Caspar sets "the thin end of the wedge" to "the same thickness as the
//! tenon's kerfs". Burton resaws his strip to "about twice the width of
//! the slot", which is a wedge for a round tenon with no flare; Kerf's
//! wedge also fills the flare, so it takes Caspar's length and the kerf
//! added to the flare, and not Burton's doubling. A flare
//! too steep for the tenon, or one that would break out of the post, is
//! refused. So are wedges in a blind tenon: a blind, fox-wedged tenon is a
//! real joint, but Kerf does not offer it.
//!
//! The joint is glued and wedged for good. The tenon stands 1/8 in proud by
//! default, to be sawn flush with the wedges, Burton's "make your tenons
//! 1⁄8" – 1⁄4" longer than the seat thickness", so the cut list carries it.
//! A note says where to saw the kerfs: Caspar's relief holes, "1/4" dia.
//! holes centered 1/4" from the edge", the kerfs drawn from "the holes to
//! the tenon's end", aimed at "the hole's inside edge", and the wedges of
//! "straight-grained wood". Caspar gives no depth for the holes; Burton
//! drills his "where the slot will end", near the shoulder, in a tenon
//! that spreads its whole length. Kerf's tenon spreads only over the flare,
//! so the note puts the holes where the flare starts, its own reading.
//! Neither source gives a tenon too thin to take two kerfs, so Kerf says
//! nothing of one.
//!
//! # Tusked
//!
//! A through tenon set to be tusked stands proud of the far face, and a
//! tapered tusk (a key) is driven across it there, along the tenon's
//! width, its flat face hard on the post's far face and its sloped face in
//! a hole through the tenon that matches it. The hole starts a little
//! inside the far face, so the tusk bears on the post and draws the joint
//! tight; the room that leaves inside the post is a void. The tusk is a
//! made accessory that rides with the rail and locks it, knocked out the
//! way it widens. It is an entry, "Tusked tenon", and not a kind of its
//! own: ADR 0021 makes a named entry of the same joint with its settings
//! changed, and a tusked tenon is the mortise and tenon's through tenon
//! with one more setting, cut by the same layout, sizes and mortise. Not
//! tusked is the default, so a joint saved before is cut as it always was.
//!
//! - **Taper**: 1 in 12. The Timber Frame Engineering Council's "Keyed
//!   Through Tenon Joints – Structural Design Guide" (Bulletin No.
//!   2018-08A, Lance Shields and Daniel Hindman, first released May 2017,
//!   revised December 2018, read on 29 December 2026 at
//!   <https://tfguild.org/timber-frame-engineering-council/publications/view/118/download>),
//!   among its "Basic KTT Joint Specifications": "9) Key Taper should be
//!   1:12 or shallower". Woodworker's Journal's "Tusk Tenon Table" (2007)
//!   finds "a slope of 12˚ works well", and Woodsmith (Ted Raife, "Tusk
//!   Tenon & Loose-Wedge Mortise and Tenon Joints", 21 June 2019, read on
//!   29 December 2026 at
//!   <https://www.woodsmith.com/article/loose-wedge-mortise-tenon-joints-basic-tusk-tenon/>)
//!   "a matching shallow bevel of about 5°".
//! - **Wood**: the bulletin's "2) Keys (wedges) shall be fabricated from
//!   clear hardwood stock" and "3) Key slope of grain shall not exceed 1:6
//!   on any face", which Kerf's help reads as clear, straight-grained
//!   hardwood.
//! - **Thickness**: a third of the tenon's, rounded down to 1/16 in.
//!   Thomas Rettie, "Making a Tusk Tenon for Knockdown Furniture" (2002,
//!   read on 29 December 2026 at <https://www.his.com/~tom/sca/tusktenons.pdf>):
//!   "The key should be no more than one-third the thickness of the tenon
//!   it will pass through", and "If the key is too thick, it may split the
//!   cheeks of the tenon": thicker is warned about in those words. Thinner
//!   than 1/4 in, Kerf's own figure, a tusk is too frail to drive and knock
//!   out, and is warned about; at a third of the tenon, that is a tenon
//!   under 3/4 in. Neither Rettie nor Woodsmith gives a tenon's thickness
//!   for a tusk; Rettie keeps "pegs or horizontal wedges" for "when the
//!   tenon is too thin to accommodate a vertical key", which the warning
//!   quotes.
//! - **Width**, along the rail where it leaves the tenon's far edge: 1.1
//!   times the tenon's thickness, rounded up to 1/16 in. The figure is
//!   Kerf's own. The bulletin's "Key depth (at center tenon thickness) to
//!   tenon thickness ratio of 1.1:1 or greater" is for a key through a
//!   timber tenon's cheeks; Kerf's tusk goes through the tenon's edges, as
//!   Rettie's does.
//! - **Which way it goes**: through the tenon's edges, along its width.
//!   The key through the cheeks, the bulletin's, is not offered. A tenon
//!   laid flat, its width across the post's grain, takes its tusk lying
//!   flat, which is warned about: Rettie's "horizontal wedges" are "usually
//!   a less secure configuration", and he would "use two key-mortises per
//!   joint to prevent 'racking'", which Kerf does not cut.
//! - **Inset**: 1/16 in, Kerf's own for the sources' "slightly": Rettie's
//!   key mortise is "slightly closer to the shoulder ... than the depth of
//!   the mortise", and Woodsmith's "inside face of the wedge mortise
//!   extends slightly into the main mortise".
//! - **Standing past**: two thirds of the tenon's width past each of its
//!   edges, to the nearest 1/16 in, after Kumiki's tusk
//!   (`kumiki/joints/workshop/shavings/build_a_butt.py`).
//! - **Proud**: what the hole reaches past the far face at the edge the
//!   tusk is driven from, rounded up to 1/16 in, and the wood to leave past
//!   it, by the scale of the work. In furniture, a tenon under 2 in thick,
//!   1/2 in: "Leave at least 1⁄2" of solid wood beyond the wedge mortise to
//!   reduce the chance of splitting the tenon" (Woodsmith). In a timber
//!   frame, a tenon 2 in thick or more (the bulletin's "8) Tenon thickness
//!   should not be less than 2.0 inches"), 10 in: "it is recommended that
//!   KTT joint tenons have at least two keyholes and that tenon end
//!   distance be at least 10.0 inches beyond the keys ... to prevent
//!   brittle splitting failure" (the bulletin). Less than the figure for
//!   its scale is warned about, naming the scale and the source; a tenon
//!   too short to take the hole is refused. Rettie's "at least 4 or 5
//!   inches to spare on the outside" is a tenon cut long and cut down later
//!   ("You can always cut it down later if you find it too long"), not wood
//!   left past the key, so Kerf does not use it.
//!
//! It is driven from the tenon's high edge along its width axis by the
//! rail's own axes, so it needs nothing turned over in a mirror. A tenon
//! both wedged and tusked is refused: the wedges go into the end the tusk
//! goes through.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Setting, Value};
use kerf_geom::{Extent, Solid};

use crate::boxes::{face, reach_out, solid, step, with_face};
use crate::made_up::{self, inches_64, rail_and_post, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    Refusal, Resolved, Says, Site, Step, Values, Variant, Void, says,
};

use super::{
    END_WOOD, SIXTEENTH, case, down_to_sixteenth, down_to_sixty_fourth, refusal, set_length,
    set_toggle, up_to_sixteenth,
};

mod locks;

/// So far across along a slope of `rise` in `run`: `along * rise / run` to
/// the nearest nanometre, a half going up, if a length can say it. Shared
/// with the other kinds that taper a wedge.
pub(super) fn slope_across(along: Length, slope: (u32, u32)) -> Option<Length> {
    locks::across(along, slope)
}

/// The mortise and tenon.
#[derive(Debug, Clone, Copy, Default)]
pub struct MortiseAndTenon;

/// Keys of the parameters. They never change once a released Kerf has
/// written them.
const THROUGH: &str = "through";
const THICKNESS: &str = "thickness";
const WIDTH: &str = "width";
const LENGTH: &str = "length";
const SET_BACK: &str = "set-back";
const PROUD: &str = "proud";
const DEEPER: &str = "mortise-deeper";
const OTHER_EDGE: &str = "from-other-edge";
const HAUNCHED: &str = "haunched";
const HAUNCH: &str = "haunch-length";
const PEGS: &str = "pegs";
const PEG_DIAMETER: &str = "peg-diameter";
const PEG_FROM_SHOULDER: &str = "peg-from-shoulder";
const DRAWBORE: &str = "drawbore";
const WEDGED: &str = "wedged";
const FLARE: &str = "flare";
const FLARE_DEPTH: &str = "flare-depth";

/// The index of the wedged through tenon's case, its entry's picture.
const WEDGED_CASE: usize = 30;

/// 1 in 19, the flare worked out: Caspar's "The taper leans 3 degrees from
/// square" (the tangent of 3 degrees is one in 19.08).
const FLARE_USUAL: (u32, u32) = (1, 19);

/// 1/8 in, how far a wedged tenon stands proud to be sawn flush: Burton's
/// "make your tenons 1/8" – 1/4" longer than the seat thickness", the
/// least of it.
const WEDGED_PROUD: Length = Length::from_nm(8 * Length::SIXTY_FOURTH_INCH.nm());

/// Caspar's relief hole, "1/4" dia. holes centered 1/4" from the edge".
const RELIEF_HOLE: Length = Length::from_nm(16 * Length::SIXTY_FOURTH_INCH.nm());
const TUSKED: &str = "tusked";
const TUSK_TAPER: &str = "tusk-taper";
const TUSK_THICKNESS: &str = "tusk-thickness";
const TUSK_WIDTH: &str = "tusk-width";
const TUSK_INSET: &str = "tusk-inset";
const TUSK_OTHER_EDGE: &str = "tusk-from-other-edge";

/// The index of the tusked tenon's case, its entry's picture.
const TUSKED_CASE: usize = 34;

/// 1 in 12, the tusk's taper worked out: the Timber Frame Engineering
/// Council's "Key Taper should be 1:12 or shallower".
const TUSK_TAPER_USUAL: (u32, u32) = (1, 12);

/// 1/16 in, how far inside the far face the tusk's hole starts: Kerf's
/// own, for the sources' "slightly".
const TUSK_INSET_USUAL: Length = SIXTEENTH;

/// 1/2 in, the wood left past the tusk's hole in furniture: "Leave at least
/// 1/2" of solid wood beyond the wedge mortise" (Woodsmith).
const PAST_TUSK: Length = Length::from_nm(32 * Length::SIXTY_FOURTH_INCH.nm());

/// 10 in, the tenon past the keys of a timber frame: "tenon end distance
/// be at least 10.0 inches beyond the keys" (TFEC 2018-08A).
const PAST_TUSK_TIMBER: Length = Length::from_nm(10 * Length::NM_PER_INCH);

/// 2 in, the thickness from which a tenon is a timber frame's: "Tenon
/// thickness should not be less than 2.0 inches" (TFEC 2018-08A).
const TIMBER_TENON: Length = Length::from_nm(2 * Length::NM_PER_INCH);

/// 1/4 in, the thinnest tusk Kerf leaves without a word: its own figure.
const TUSK_LEAST: Length = Length::from_nm(16 * Length::SIXTY_FOURTH_INCH.nm());

/// The wood a tusked tenon leaves past the tusk's hole by default, by its
/// scale: Woodsmith's 1/2 in in furniture, the TFEC's 10 in in a timber
/// frame.
const fn past_tusk(thickness: Length) -> Length {
    if thickness.nm() >= TIMBER_TENON.nm() {
        PAST_TUSK_TIMBER
    } else {
        PAST_TUSK
    }
}

/// The index of the haunched tenon's case, its entry's picture.
const HAUNCHED_CASE: usize = 23;
/// The index of the pegged tenon's case, its entry's picture.
const PEGGED_CASE: usize = 26;

/// The most pegs Kerf puts in a row across one tenon.
const MOST_PEGS: u32 = 4;

/// 3/16 in, the thinnest peg worked out: Spagnuolo's smallest ("Consider
/// the 1/4″ or even 3/16″ instead").
const PEG_LEAST: Length = Length::from_nm(12 * Length::SIXTY_FOURTH_INCH.nm());

/// 1 in, the thickest peg worked out: the peg of the Timber Framers
/// Guild's worked examples, inside the 3/4 to 1 1/4 in its equations were
/// developed for.
const PEG_MOST: Length = Length::from_nm(64 * Length::SIXTY_FOURTH_INCH.nm());

/// 1 in, from which a peg is held to Nichols's figures for a 1 in peg.
const PEG_INCH: Length = Length::from_nm(Length::NM_PER_INCH);

/// 3/4 in, the thinnest peg Nichols tested: his edge distances are claimed
/// for pegs of this size and up only.
const PEG_TESTED_LEAST: Length = Length::from_nm(48 * Length::SIXTY_FOURTH_INCH.nm());

/// 1 1/4 in, the shortest tenon to drawbore: Schwarz's "if your tenon is
/// any shorter than 1-1/4″, then you risk blowing out the grain".
const DRAWBORE_TENON_LEAST: Length = Length::from_nm(80 * Length::SIXTY_FOURTH_INCH.nm());

/// 3/8 in, how far in from the edge of the mortise Schwarz bores a
/// drawbore hole ("I like 3/8″").
const PEG_IN_LEAST: Length = Length::from_nm(24 * Length::SIXTY_FOURTH_INCH.nm());

/// 1/16 in, the usual drawbore offset: "on average, 1/16″ offset is
/// probably a safe bet" (Spagnuolo).
const DRAWBORE_USUAL: Length = SIXTEENTH;

/// 3/8 in, the deepest groove a haunch is worked out to fill: the door
/// article's groove for a panel (`super::housing`), and the groove in a
/// 3/4 in stile. The cap is Kerf's own reading.
const HAUNCH_GROOVE_MOST: Length = Length::from_nm(6 * SIXTEENTH.nm());

const PARAMS: &[Param] = &[
    Param {
        key: THROUGH,
        label: "Through",
        help: "The tenon goes right through the part it enters and shows on the far side.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: THICKNESS,
        label: "Tenon thickness",
        help: "Between the tenon's cheeks, across the rail's thinner way. A third of the rail, \
               or of the part the mortise is cut in where that is thinner, is the usual rule.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: WIDTH,
        label: "Tenon width",
        help: "Along the rail's wider face, across its grain; on a square rail, along the grain \
               of the other part. Half the rail's width is the usual rule.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Tenon length",
        help: "From the shoulder to the end of a blind tenon. Five times its thickness holds \
               well where it fits, for a tenon held by glue; one with pegs is held by its pegs, \
               and needs only the wood they need past them. Less than twice its thickness holds \
               poorly.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: SET_BACK,
        label: "Set back from the end",
        help: "How far the tenon stands back from the rail's edge that is nearer an end of the \
               other part. It is measured from whichever end is nearer, so it follows the rail \
               when the parts are moved. This is the wood left beyond the mortise there.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: OTHER_EDGE,
        label: "Set back from the other edge",
        help: "The rail is exactly midway along the other part, so no end is nearer: this \
               measures the set-back from the rail's other edge, moving the tenon across. On a \
               mirrored copy it is set the opposite way to its original so that the two match, \
               and \"Work out\" here would undo that.",
        group: "Tenon",
        kind: ParamKind::Toggle,
        // A rail exactly midway is rare; a greyed row in every panel of
        // the joint used most would be clutter.
        only_where_it_applies: true,
    },
    Param {
        key: PROUD,
        label: "Stands proud",
        help: "How far a through tenon stands out of the far side, to be trimmed or shaped. \
               Wedged, by default 1/8 in, to be sawn flush. Tusked, by default far enough for \
               the tusk's hole and the wood past it: 1/2 in for a tenon under 2 in thick, 10 in \
               for a timber frame's.",
        group: "Through",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: DEEPER,
        label: "Mortise deeper by",
        help: "Room left past the end of a blind tenon, for glue and for a tenon cut a little \
               long.",
        group: "Mortise",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: HAUNCHED,
        label: "Haunched",
        help: "A short stub, the haunch, fills the set-back beside the tenon towards the end of \
               the other part, and the mortise is notched for it: it fills the end of a groove \
               run the length of a stile, and keeps a wide rail from twisting.",
        group: "Haunch",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: HAUNCH,
        label: "Haunch length",
        help: "How far the haunch reaches past the shoulder. To fill a panel's groove, 1/64 in \
               shorter than the groove is deep. Kerf makes it 1/64 in short of the groove it \
               would cut in {second} there, a groove held to 3/8 in: 23/64 in in a 3/4 in stile.",
        group: "Haunch",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: PEGS,
        label: "Pegs",
        help: "Round pegs driven through {second} and the tenon, in a row across the tenon, to \
               lock it without glue. None by default.",
        group: "Pegs",
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
    Param {
        key: PEG_DIAMETER,
        label: "Peg diameter",
        help: "Across each peg. Kerf makes it half the tenon's thickness, from 3/16 in to 1 in. \
               Cut the pegs from dowel rod, or rive them from straight-grained stock and drive \
               them through a dowel plate.",
        group: "Pegs",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: PEG_FROM_SHOULDER,
        label: "Pegs from the shoulder",
        help: "From the shoulder to the pegs' centres. At least 3/8 in, so that a peg does not \
               crack the wood beside the mortise, and one and a half diameters.",
        group: "Pegs",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: DRAWBORE,
        label: "Drawbore",
        help: "How much nearer the shoulder the hole through the tenon is bored than the holes \
               through {second}, so that the peg pulls the joint tight. Kerf draws the holes in \
               line, as the joint is once driven home; this is a step in the notes. Kerf makes it \
               1/16 in; Spagnuolo goes to 1/8 in for a softer wood and a demanding joint, and \
               to 1/32 in for a small door frame in a dense hardwood. Nothing for a plain \
               pegged joint.",
        group: "Pegs",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: WEDGED,
        label: "Wedged",
        help: "Flare the ends of a through mortise towards the far side of {second}, and drive \
               two wedges into the tenon's end there to spread it into the flare, so that it \
               cannot pull back out.",
        group: "Wedges",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: FLARE,
        label: "Flare",
        help: "How far each end of the mortise leans out, a rise over a run along the tenon. \
               Kerf makes it 1 in 19, about 3 degrees.",
        group: "Wedges",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    Param {
        key: FLARE_DEPTH,
        label: "Flare depth",
        help: "How far in from the far side of {second} the flare starts. Kerf makes it three \
               quarters of the way through.",
        group: "Wedges",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: TUSKED,
        label: "Tusked",
        help: "Leave the tenon standing well proud of the far side of {second}, and drive a \
               tapered tusk across it there, hard against {second}, so that the joint is held \
               without glue and knocks apart. The tusk goes through the tenon's edges; a key \
               through its cheeks is not offered. Make it of clear, straight-grained hardwood.",
        group: "Tusk",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: TUSK_TAPER,
        label: "Tusk taper",
        help: "How fast the tusk narrows towards its tip, a rise over a run along it. Kerf \
               makes it 1 in 12; steeper, it can work loose.",
        group: "Tusk",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    Param {
        key: TUSK_THICKNESS,
        label: "Tusk thickness",
        help: "Across the tenon's thickness. Kerf makes it a third of the tenon's thickness, \
               the most it should be; thinner than 1/4 in it is too frail to drive.",
        group: "Tusk",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: TUSK_WIDTH,
        label: "Tusk width",
        help: "How wide the tusk is, along the tenon, where it comes out of the tenon's far \
               edge. Kerf makes it 1.1 times the tenon's thickness, a figure of its own.",
        group: "Tusk",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: TUSK_INSET,
        label: "Tusk hole inset",
        help: "How far inside the far face of {second} the tusk's hole through the tenon \
               starts, so that the tusk bears on {second} and draws the joint tight.",
        group: "Tusk",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: TUSK_OTHER_EDGE,
        label: "Tusk from the other edge",
        help: "Drive the tusk in from the tenon's other edge.",
        group: "Tusk",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
];

/// The joint laid out in the rail's frame, as a kind of joint sees it.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The way the rail's end at the joint looks.
    n: Direction,
    /// Where the shoulder is along `n`'s axis.
    shoulder: Length,
    /// The rail's box.
    rail: Extent,
    /// The post's box.
    post: Extent,
    /// The axis the tenon's width runs along: the rail's wider cross
    /// size, or the post's grain for a square rail.
    width_axis: Axis,
    /// The third axis, the tenon's thickness.
    thickness_axis: Axis,
    /// The way to the end or side of the post the set-back is measured
    /// towards, along `width_axis`.
    towards_end: Direction,
    /// Whether the rail stands exactly midway between the post's ends,
    /// with no corner, so that `towards_end` is the post's top only by its
    /// name, until [`Layout::with_midway_choice`] reads the joint's
    /// other-edge setting.
    midway: bool,
    /// How deep the post is along `n`.
    depth: Length,
    /// Whether `width_axis` runs along the post's grain, so that the faces
    /// of the post along it are its ends; across it, they are its sides.
    along_grain: bool,
}

impl Layout {
    /// The rail's size along `axis`.
    fn rail_size(&self, axis: Axis) -> Length {
        crate::boxes::size(self.rail, axis)
    }

    /// The post's size along `axis`.
    fn post_size(&self, axis: Axis) -> Length {
        crate::boxes::size(self.post, axis)
    }

    /// The layout with the end the set-back is measured towards taken from
    /// the joint where the rail stands midway with a set-back the user
    /// set: the post's top, as laid out, unless the joint is set to
    /// measure from the other edge, which is the post's bottom. That looks
    /// the other way along its grain. With the set-back worked out, the
    /// tenon is centred ([`Sizes::centred`]) and the end does not matter.
    fn with_midway_choice(self, values: &Values) -> Self {
        let applies = values.get(OTHER_EDGE).is_some_and(|other| other.applies);
        if applies && values.toggle(OTHER_EDGE) == Some(true) {
            Self {
                towards_end: self.towards_end.reversed(),
                ..self
            }
        } else {
            self
        }
    }
}

/// How the rail meets the post, or why a mortise and tenon cannot join
/// them.
fn layout(site: &Site) -> Result<Layout, Says> {
    let (rail, post) = (site.parts[0], site.parts[1]);
    let (meets, end) = match site.meeting {
        Meeting::Butt { meets, .. } => (meets, None),
        Meeting::Corner { meets, end, .. } => (meets, Some(end)),
        Meeting::Splice { .. } => {
            return Err(says![
                rail.part,
                " and ",
                post.part,
                " meet end to end. A mortise and tenon joins the end of one part to the side \
                 of another."
            ]);
        }
        Meeting::EdgeToEdge { .. } => {
            return Err(says![
                rail.part,
                " and ",
                post.part,
                " lie side by side. A mortise and tenon joins the end of one part to the side \
                 of another."
            ]);
        }
        Meeting::Cross { .. } => {
            return Err(says![
                rail.part,
                " and ",
                post.part,
                " pass through each other. A mortise and tenon needs the end of one part \
                 against the side of the other: move them apart so that they touch."
            ]);
        }
    };
    if !meets.face.is_end() {
        return Err(says![
            rail.part,
            " meets ",
            post.part,
            " with its side, not its end. A tenon is cut on the end of a part."
        ]);
    }
    if rail.category == kerf_core::Category::Sheet {
        return Err(says![
            rail.part,
            " is cut from a sheet, which has no end grain to cut a tenon on."
        ]);
    }
    let n = meets.face.outward();
    let rail_box = site.own_box(0);
    let post_box = site.box_in(1, 0);
    // The tenon follows the rail: its width along the rail's wider cross
    // size, its thickness across the thinner. The rail meets with its end,
    // so its cross sizes are along its own X and Y. Only a square rail
    // leaves it to the post, whose grain then runs along the width.
    let grain = site.grain_in(1, 0);
    let (across_x, across_y) = (
        crate::boxes::size(rail_box, Axis::X),
        crate::boxes::size(rail_box, Axis::Y),
    );
    let width_axis = match across_x.cmp(&across_y) {
        std::cmp::Ordering::Greater => Axis::X,
        std::cmp::Ordering::Less => Axis::Y,
        std::cmp::Ordering::Equal => grain,
    };
    let thickness_axis = Axis::ALL
        .into_iter()
        .find(|axis| *axis != n.axis && *axis != width_axis)
        .unwrap_or(Axis::Y);
    let along_grain = width_axis == grain;
    let towards = |end: Face| site.face_in(1, end, 0);
    let corner_end = end.filter(|end| towards(*end).axis == width_axis);
    let mut midway = false;
    let towards_end = match corner_end {
        Some(end) => towards(end),
        None if along_grain => {
            // The end of the post nearer the rail; the top on a tie, unless
            // the joint is set to measure from the other edge
            // (`Layout::with_midway_choice`).
            let [from_bottom, from_top] = site.from_ends(1);
            midway = from_bottom == from_top;
            towards(if from_bottom < from_top {
                Face::Bottom
            } else {
                Face::Top
            })
        }
        None => {
            // Across the post's grain: the side of the post nearer the
            // rail, along the width axis; the one along the rail's own
            // positive axis on a tie.
            let (plus, minus) = (Direction::plus(width_axis), Direction::minus(width_axis));
            let gap = |outward: Direction| {
                crate::boxes::beyond(face(post_box, outward), face(rail_box, outward), outward)
            };
            if gap(minus) < gap(plus) { minus } else { plus }
        }
    };
    Ok(Layout {
        n,
        shoulder: face(rail_box, n),
        rail: rail_box,
        post: post_box,
        width_axis,
        thickness_axis,
        towards_end,
        midway,
        depth: crate::boxes::size(post_box, n.axis),
        along_grain,
    })
}

/// The length of a blind tenon `thickness` thick into a post `depth`
/// deep, as the kind works it out: Schwarz's five times the thickness,
/// but no more than the three quarters of the depth that Kumiki's quarter
/// held back leaves, rounded down to a whole 1/16 in, and never less than
/// 1/16 in.
fn worked_length(thickness: Length, depth: Length) -> Length {
    let five = Length::from_nm(thickness.nm().saturating_mul(5));
    // A depth is at most 2^41 nm, so three times it fits in 64 bits.
    let three_quarters = down_to_sixteenth(Length::from_nm(depth.nm() * 3 / 4));
    five.min(three_quarters).max(SIXTEENTH)
}

/// The values of one joint, read back from its [`Values`].
#[derive(Debug, Clone, Copy)]
struct Sizes {
    through: bool,
    thickness: Length,
    width: Length,
    /// How far the tenon reaches past the shoulder: its set length when
    /// blind, the post's depth and the proud length when through.
    reach: Length,
    set_back: Length,
    /// Whether the tenon is centred across the rail's width by the rail's
    /// own sides: the rail stands midway and its set-back is worked out.
    centred: bool,
    proud: Length,
    deeper: Length,
    /// How deep the mortise is from the side the rail enters.
    mortise: Length,
    /// How far the haunch reaches past the shoulder, or nothing where the
    /// tenon has none.
    haunch: Option<Length>,
    /// The pegs through the tenon, or nothing where it has none.
    pegs: Option<locks::Pegs>,
    /// The flare of a wedged tenon's mortise, or nothing where it is not
    /// wedged.
    flare: Option<locks::Flare>,
    /// The tusk through what stands past the far face, or nothing where
    /// there is none.
    tusk: Option<locks::Tusk>,
}

/// Reads the sizes back from `values`.
fn sizes(layout: &Layout, values: &Values) -> Sizes {
    let length = |key| values.length(key).unwrap_or(Length::ZERO);
    let through = values.toggle(THROUGH).unwrap_or(false);
    let (proud, deeper) = (length(PROUD), length(DEEPER));
    let (reach, mortise) = if through {
        (
            Length::from_nm(layout.depth.nm() + proud.nm()),
            layout.depth,
        )
    } else {
        (
            length(LENGTH),
            Length::from_nm(length(LENGTH).nm() + deeper.nm()),
        )
    };
    Sizes {
        through,
        thickness: length(THICKNESS),
        width: length(WIDTH),
        reach,
        set_back: length(SET_BACK),
        centred: layout.midway && !values.get(SET_BACK).is_some_and(|set_back| set_back.set),
        proud,
        deeper,
        mortise,
        haunch: (values.toggle(HAUNCHED) == Some(true)).then(|| length(HAUNCH)),
        pegs: values
            .count(PEGS)
            .filter(|count| *count > 0)
            .map(|count| locks::Pegs {
                count,
                diameter: length(PEG_DIAMETER),
                from_shoulder: length(PEG_FROM_SHOULDER),
                drawbore: length(DRAWBORE),
            }),
        flare: (values.toggle(WEDGED) == Some(true)).then(|| locks::Flare {
            slope: values.slope(FLARE).unwrap_or(FLARE_USUAL),
            depth: length(FLARE_DEPTH),
        }),
        tusk: (values.toggle(TUSKED) == Some(true)).then(|| locks::Tusk {
            taper: values.slope(TUSK_TAPER).unwrap_or(TUSK_TAPER_USUAL),
            thickness: length(TUSK_THICKNESS),
            width: length(TUSK_WIDTH),
            inset: length(TUSK_INSET),
            from_low_edge: values.toggle(TUSK_OTHER_EDGE) == Some(true),
        }),
    }
}

/// The tenon's footprint across the rail: its box with no length, at the
/// shoulder.
fn footprint(layout: &Layout, sizes: &Sizes) -> Extent {
    let mut found = Extent {
        min: layout.rail.min.with(layout.n.axis, layout.shoulder),
        max: layout.rail.max.with(layout.n.axis, layout.shoulder),
    };
    // Across the thickness axis, centred on the rail: the half nanometre of
    // an odd difference goes to the high side.
    let axis = layout.thickness_axis;
    let low = layout.rail.min.along(axis).nm()
        + (layout.rail_size(axis).nm() - sizes.thickness.nm()).div_euclid(2);
    found.min = found.min.with(axis, Length::from_nm(low));
    found.max = found
        .max
        .with(axis, Length::from_nm(low + sizes.thickness.nm()));
    // Along the width axis, with the rail midway and its set-back worked
    // out, centred on the rail in the same way: by the rail's own side and
    // not by an end of the post, which only a name tells apart there, so
    // that a mirrored copy, whose own X and Y are the images of its
    // original's, is centred the same way with nothing set.
    let axis = layout.width_axis;
    let spare = layout.rail_size(axis).nm() - sizes.width.nm();
    if sizes.centred && spare >= 0 {
        let low = layout.rail.min.along(axis).nm() + spare.div_euclid(2);
        found.min = found.min.with(axis, Length::from_nm(low));
        found.max = found
            .max
            .with(axis, Length::from_nm(low + sizes.width.nm()));
        return found;
    }
    // Otherwise stood back from the rail's side towards the end.
    let towards = layout.towards_end;
    let near = step(
        face(layout.rail, towards),
        sizes.set_back,
        towards.reversed(),
    );
    let far = step(near, sizes.width, towards.reversed());
    found = with_face(found, towards, near);
    with_face(found, towards.reversed(), far)
}

/// The haunch's footprint: the tenon's across the thickness, and along the
/// width from the rail's side towards the end to 1/64 in inside the
/// tenon's `tenon`.
fn haunch_footprint(layout: &Layout, tenon: Extent) -> Extent {
    let towards = layout.towards_end;
    let near = face(tenon, towards);
    let found = with_face(tenon, towards, face(layout.rail, towards));
    with_face(
        found,
        towards.reversed(),
        step(near, Length::SIXTY_FOURTH_INCH, towards.reversed()),
    )
}

/// The box from the shoulder `from` to `to` past it, over `footprint`.
fn along(layout: &Layout, footprint: Extent, from: Length, to: Length) -> Extent {
    let n = layout.n;
    let one = step(layout.shoulder, from, n);
    let other = step(layout.shoulder, to, n);
    let mut found = footprint;
    found.min = found.min.with(n.axis, one.min(other));
    found.max = found.max.with(n.axis, one.max(other));
    found
}

impl JointKind for MortiseAndTenon {
    fn key(&self) -> &'static str {
        "mortise-and-tenon"
    }

    fn rules(&self) -> u32 {
        1
    }

    /// A rail midway measures its set-back from the post's top, or from
    /// its bottom when set to measure from the other edge, and a mirror
    /// swaps the names top and bottom (ADR 0017): the copy's setting is
    /// turned over, so that it measures from the image of the end the
    /// original measures from. A joint that set nothing measures from the
    /// top, so its copy is set on. The setting is written whether or not
    /// the parts stand midway now, so that it holds wherever they are moved
    /// to later. A value that is not yes or no is kept as it is: it is said
    /// to be wrong, and the joint is not cut, in the copy as in the
    /// original. Every other setting is measured from an end the meeting
    /// names, or across the rail, and is kept.
    fn mirrored(&self, joint: &Joint) -> Vec<Setting> {
        let mut settings = joint.settings.clone();
        match settings
            .iter_mut()
            .find(|setting| setting.key == OTHER_EDGE)
        {
            Some(setting) => {
                if let Value::Toggle(on) = setting.value {
                    setting.value = Value::Toggle(!on);
                }
            }
            None => settings.push(Setting::new(OTHER_EDGE, Value::Toggle(true))),
        }
        settings
    }

    fn name(&self) -> &'static str {
        "Mortise and tenon"
    }

    fn about(&self) -> &'static str {
        "A tenon on the end of one part, glued into a mortise cut in the other. The strong \
         joint for rails into legs and for frames; blind, or through and showing."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(layout) = layout(site) else {
            return Values::default();
        };
        let rail_width = layout.rail_size(layout.width_axis);
        let rail_thickness = layout.rail_size(layout.thickness_axis);
        let post_thickness = layout.post_size(layout.thickness_axis);
        let depth = layout.depth;

        let through_set = set_toggle(joint, THROUGH);
        let through = through_set.unwrap_or(false);
        // Schwarz: half the width of the rail.
        let width_default = down_to_sixteenth(Length::from_nm(rail_width.nm() / 2)).max(SIXTEENTH);
        let width = set_length(joint, WIDTH).unwrap_or(width_default);
        // Schwarz: a third of the stock being mortised, and no thicker than
        // the rail can give, nor than the tenon is wide.
        let third = Length::from_nm(rail_thickness.nm().min(post_thickness.nm()) / 3);
        let thickness_default = down_to_sixteenth(third)
            .max(SIXTEENTH)
            .min(width.max(SIXTEENTH));
        let thickness = set_length(joint, THICKNESS).unwrap_or(thickness_default);
        let length = set_length(joint, LENGTH).unwrap_or_else(|| worked_length(thickness, depth));
        // Centred: the half nanometre of an odd difference goes to the
        // side away from the end, or, with the rail midway, to the rail's
        // own high side (`footprint`); the value shown is the same.
        // A tenon set wider than the rail is wrong of itself; its set-back
        // is then nothing, so that only the width is said to be wrong.
        let set_back_default = Length::from_nm((rail_width.nm() - width.nm()).div_euclid(2).max(0));
        let set_back = set_length(joint, SET_BACK).unwrap_or(set_back_default);
        let other_edge_set = set_toggle(joint, OTHER_EDGE);
        // The tusk: TFEC's 1 in 12 and 1.1 times the tenon's thickness
        // along the rail (Kerf's own), rounded up to 1/16 in; Rettie's third of the
        // tenon's thickness across, rounded down. Tusked, the tenon stands
        // proud by what its hole reaches past the far face at the edge it
        // is driven from, rounded up to 1/16 in, and the wood to leave past it
        // for its scale (`past_tusk`).
        let tusked_set = set_toggle(joint, TUSKED);
        let tusked = tusked_set.unwrap_or(false);
        let tusk_taper = match joint.setting(TUSK_TAPER) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => TUSK_TAPER_USUAL,
        };
        let tusk_thickness = set_length(joint, TUSK_THICKNESS).unwrap_or_else(|| {
            down_to_sixteenth(Length::from_nm(thickness.nm() / 3)).max(SIXTEENTH)
        });
        let tusk_width = set_length(joint, TUSK_WIDTH)
            .unwrap_or_else(|| up_to_sixteenth(Length::from_nm(thickness.nm() * 11 / 10)));
        let tusk_inset = set_length(joint, TUSK_INSET).unwrap_or(TUSK_INSET_USUAL);
        let tusk_other = set_toggle(joint, TUSK_OTHER_EDGE);
        let tusk = locks::Tusk {
            taper: tusk_taper,
            thickness: tusk_thickness,
            width: tusk_width,
            inset: tusk_inset,
            from_low_edge: tusk_other.unwrap_or(false),
        };
        let wedged_set = set_toggle(joint, WEDGED);
        let wedged = wedged_set.unwrap_or(false);
        let proud_default = if tusked {
            // At the usual taper if a length cannot say the tusk's lay at
            // the one set, a taper `check_tusk` refuses; at that taper the
            // lay is within reach (a tusk's width and a twelfth of the
            // tenon's, each at most 2^36 nm), so the last fallback, the
            // tusk's own width, is never taken.
            let usual = locks::Tusk {
                taper: TUSK_TAPER_USUAL,
                ..tusk
            };
            let reach = locks::tusk_lay(width, &tusk)
                .or_else(|| locks::tusk_lay(width, &usual))
                .map_or(tusk.width, |lay| lay.at_entry);
            Length::from_nm(up_to_sixteenth(reach).nm() + past_tusk(thickness).nm())
        } else if wedged {
            WEDGED_PROUD
        } else {
            Length::ZERO
        };
        let proud = set_length(joint, PROUD).unwrap_or(proud_default);
        let deeper = set_length(joint, DEEPER).unwrap_or(Length::ZERO);
        // Woodsmith: the haunch 1/64 in shorter than the groove it fills.
        // The groove is the one the groove kind works out in the post at
        // that face, held to 3/8 in, the deepest groove the sources give
        // for a frame (Kerf's own reading).
        let haunched = set_toggle(joint, HAUNCHED).unwrap_or(false);
        let groove = super::groove::default_depth(layout.post_size(layout.n.axis), post_thickness)
            .min(HAUNCH_GROOVE_MOST);
        let haunch_default = Length::from_nm(groove.nm() - Length::SIXTY_FOURTH_INCH.nm())
            .max(Length::SIXTY_FOURTH_INCH);
        let haunch = set_length(joint, HAUNCH).unwrap_or(haunch_default);
        // The pegs: none unless asked for. Half the tenon's thickness
        // across, from 3/16 to 1 in (Kerf's own reading of its sources), and
        // their centres the larger of Schwarz's 3/8 in and one and a half
        // diameters from the shoulder, rounded up to 1/16 in.
        let pegs_set = match joint.setting(PEGS) {
            Some(Value::Count(count)) => Some(*count),
            _ => None,
        };
        let pegs = pegs_set.unwrap_or(0);
        let peg_default =
            down_to_sixteenth(Length::from_nm(thickness.nm() / 2)).clamp(PEG_LEAST, PEG_MOST);
        let peg = set_length(joint, PEG_DIAMETER).unwrap_or(peg_default);
        let peg_in_default = up_to_sixteenth(Length::from_nm(peg.nm() * 3 / 2)).max(PEG_IN_LEAST);
        let peg_in = set_length(joint, PEG_FROM_SHOULDER).unwrap_or(peg_in_default);
        let drawbore = set_length(joint, DRAWBORE).unwrap_or(DRAWBORE_USUAL);
        // The wedges: Caspar's 3 degrees, as 1 in 19, and his three quarters
        // of the mortise's depth, rounded down to 1/16 in.
        let flare = match joint.setting(FLARE) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => FLARE_USUAL,
        };
        let flare_depth = set_length(joint, FLARE_DEPTH)
            .unwrap_or_else(|| down_to_sixteenth(Length::from_nm(depth.nm() * 3 / 4)));

        let limits = |least: Length, most: Length| Limits::Length {
            least,
            most: most.max(least),
        };
        let length_param = |key, value: Length, limits_of: Limits, applies: bool| Resolved {
            key,
            value: Value::Length(value),
            set: set_length(joint, key).is_some(),
            limits: limits_of,
            applies,
        };
        let shown_length = if through { depth } else { length };
        Values(vec![
            Resolved {
                key: THROUGH,
                value: Value::Toggle(through),
                set: through_set.is_some(),
                limits: Limits::None,
                applies: true,
            },
            length_param(
                THICKNESS,
                thickness,
                limits(SIXTEENTH, rail_thickness),
                true,
            ),
            length_param(WIDTH, width, limits(SIXTEENTH, rail_width), true),
            length_param(
                LENGTH,
                shown_length,
                limits(
                    SIXTEENTH,
                    Length::from_nm(depth.nm() - Length::SIXTY_FOURTH_INCH.nm()),
                ),
                !through,
            ),
            length_param(
                SET_BACK,
                set_back,
                limits(Length::ZERO, Length::from_nm(rail_width.nm() - width.nm())),
                true,
            ),
            Resolved {
                key: OTHER_EDGE,
                value: Value::Toggle(other_edge_set.unwrap_or(false)),
                set: other_edge_set.is_some(),
                limits: Limits::None,
                // With the set-back worked out the tenon is centred, and
                // which edge it is measured from moves nothing.
                applies: layout.midway && set_length(joint, SET_BACK).is_some(),
            },
            length_param(PROUD, proud, limits(Length::ZERO, depth), through),
            length_param(
                DEEPER,
                deeper,
                limits(
                    Length::ZERO,
                    Length::from_nm(depth.nm() - length.nm() - Length::SIXTY_FOURTH_INCH.nm()),
                ),
                !through,
            ),
            Resolved {
                key: HAUNCHED,
                value: Value::Toggle(haunched),
                set: set_toggle(joint, HAUNCHED).is_some(),
                limits: Limits::None,
                applies: true,
            },
            length_param(
                HAUNCH,
                haunch,
                limits(Length::SIXTY_FOURTH_INCH, shown_length),
                haunched,
            ),
            Resolved {
                key: PEGS,
                value: Value::Count(pegs),
                set: pegs_set.is_some(),
                limits: Limits::Count {
                    least: 0,
                    most: MOST_PEGS,
                },
                applies: true,
            },
            length_param(PEG_DIAMETER, peg, limits(SIXTEENTH, width), pegs > 0),
            length_param(
                PEG_FROM_SHOULDER,
                peg_in,
                limits(SIXTEENTH, shown_length),
                pegs > 0,
            ),
            length_param(
                DRAWBORE,
                drawbore,
                limits(Length::ZERO, Length::from_nm(peg.nm() / 2)),
                pegs > 0,
            ),
            Resolved {
                key: WEDGED,
                value: Value::Toggle(wedged),
                set: wedged_set.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: FLARE,
                value: Value::Slope {
                    rise: flare.0,
                    run: flare.1,
                },
                set: joint.setting(FLARE).is_some(),
                limits: Limits::None,
                applies: wedged,
            },
            length_param(FLARE_DEPTH, flare_depth, limits(SIXTEENTH, depth), wedged),
            Resolved {
                key: TUSKED,
                value: Value::Toggle(tusked),
                set: tusked_set.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: TUSK_TAPER,
                value: Value::Slope {
                    rise: tusk_taper.0,
                    run: tusk_taper.1,
                },
                set: joint.setting(TUSK_TAPER).is_some(),
                limits: Limits::None,
                applies: tusked,
            },
            length_param(
                TUSK_THICKNESS,
                tusk_thickness,
                limits(SIXTEENTH, thickness),
                tusked,
            ),
            length_param(TUSK_WIDTH, tusk_width, limits(SIXTEENTH, proud), tusked),
            length_param(TUSK_INSET, tusk_inset, limits(Length::ZERO, depth), tusked),
            Resolved {
                key: TUSK_OTHER_EDGE,
                value: Value::Toggle(tusk_other.unwrap_or(false)),
                set: tusk_other.is_some(),
                limits: Limits::None,
                applies: tusked,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout(site) else {
            return Vec::new();
        };
        let layout = layout.with_midway_choice(values);
        let sizes = sizes(&layout, values);
        check(site, &layout, &sizes)
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site)?.with_midway_choice(values);
        let sizes = sizes(&layout, values);
        let fault = |_| says!["Kerf could not build the tenon's shape. Please report it."];
        let foot = footprint(&layout, &sizes);
        let tenon = along(&layout, foot, Length::ZERO, sizes.reach);
        // The mortise opens through the side the rail enters, so it starts
        // `REACH` back from the shoulder; any other face it runs out
        // through it reaches past as well.
        let back = Length::from_nm(-crate::REACH.nm());
        let mortise = reach_out(along(&layout, foot, back, sizes.mortise), layout.post);
        // The haunch fills the set-back towards the end, and runs on 1/64 in
        // into the tenon so that the two share no face; the notch is the
        // haunch carried, cut past every face of the post it is open at.
        let haunch = match sizes.haunch {
            Some(length) => {
                let foot = haunch_footprint(&layout, foot);
                let kept = along(&layout, foot, Length::ZERO, length);
                let notch = reach_out(along(&layout, foot, back, length), layout.post);
                Some((
                    solid(kept).map_err(fault)?,
                    solid(site.carry(notch, 0, 1)).map_err(fault)?,
                ))
            }
            None => None,
        };
        let mut voids = Vec::new();
        if !sizes.through && sizes.deeper.is_positive() {
            let room = along(&layout, foot, sizes.reach, sizes.mortise);
            voids.push(Void {
                within: 1,
                solid: solid(site.carry(room, 0, 1)).map_err(fault)?,
            });
        }
        // What locks the tenon, if anything: holes taken from the tenon,
        // more taken from the post, and the pieces that go in them.
        let mut tenon_holes = Vec::new();
        let mut post_holes = Vec::new();
        let mut accessories = Vec::new();
        if let Some(pegs) = &sizes.pegs {
            let pegged = locks::pegged(site, &layout, foot, pegs).map_err(fault)?;
            tenon_holes.extend(pegged.tenon_holes);
            post_holes.extend(pegged.post_holes.into_iter().map(|solid| Piece {
                label: "peg hole",
                solid,
            }));
            accessories.extend(pegged.pegs);
        }
        // A wedged tenon's mortise flares towards the far face, and the
        // wedges fill the flares beside the straight tenon.
        let mut flares = Vec::new();
        if let (Some(flare), true) = (&sizes.flare, sizes.through) {
            let flared = locks::flared(site, &layout, foot, mortise, flare).map_err(fault)?;
            flares.push(Piece {
                label: "flare for the wedges",
                solid: flared.flare,
            });
            accessories.extend(flared.wedges);
        }
        // A tusk through what stands past the far face: its hole taken from
        // the tenon, the room it leaves inside the far face, and the tusk.
        if let (Some(tusk), true) = (&sizes.tusk, sizes.through) {
            let tusked = locks::tusked(&layout, foot, tusk).map_err(fault)?;
            tenon_holes.push(tusked.hole);
            voids.push(tusked.room);
            accessories.push(tusked.tusk);
        }
        let mut tenon_solid = solid(tenon).map_err(fault)?;
        if !tenon_holes.is_empty() {
            tenon_solid = Solid::Difference(Box::new(tenon_solid), tenon_holes);
        }
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(layout.n),
                        by: sizes.reach,
                        keeps: vec![Piece {
                            label: "tenon",
                            solid: tenon_solid,
                        }]
                        .into_iter()
                        .chain(haunch.as_ref().map(|(kept, _)| Piece {
                            label: "haunch",
                            solid: kept.clone(),
                        }))
                        .collect(),
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: [Piece {
                        label: "mortise",
                        solid: solid(site.carry(mortise, 0, 1)).map_err(fault)?,
                    }]
                    .into_iter()
                    .chain(haunch.map(|(_, notch)| Piece {
                        label: "notch for the haunch",
                        solid: notch,
                    }))
                    .chain(post_holes)
                    .chain(flares)
                    .collect(),
                },
            ],
            voids,
            accessories,
            steps: vec![Step {
                moves: 0,
                along: layout.n.reversed(),
                travel: sizes.reach,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    fn variants(&self) -> Vec<Variant> {
        vec![
            Variant {
                name: "Haunched tenon",
                about: "A tenon with a short stub, the haunch, beside it towards the end of the \
                    other part, in a notch in the mortise: for a frame's corner, where the \
                    haunch fills the end of the panel's groove. By default it fits Kerf's own \
                    groove in that part, held to 3/8 in, 1/64 in short of its depth.",
                settings: vec![Setting::new(HAUNCHED, Value::Toggle(true))],
                case: HAUNCHED_CASE,
            },
            Variant {
                name: "Pegged tenon",
                about: "A tenon locked by two round pegs driven through the mortised part and the \
                    tenon, as a timber frame and old furniture are held, glued or dry. Kerf \
                    lists the pegs to make, cut long to point and trim flush, and notes how far to offset the tenon's holes to \
                    drawbore it; it draws the joint driven home, holes in line.",
                settings: vec![Setting::new(PEGS, Value::Count(2))],
                case: PEGGED_CASE,
            },
            Variant {
                name: "Wedged through tenon",
                about: "A tenon through the mortised part, glued, its end spread by two wedges \
                        driven from the far side into a mortise flared there: it is put together \
                        for good and cannot pull back out. Kerf draws the wedges in the flares \
                        beside the tenon and lists them to make; saw a kerf in the tenon's end \
                        for each.",
                settings: vec![
                    Setting::new(THROUGH, Value::Toggle(true)),
                    Setting::new(WEDGED, Value::Toggle(true)),
                ],
                case: WEDGED_CASE,
            },
            Variant {
                name: "Tusked tenon",
                about: "A through tenon standing well proud of the far side, held by a tapered \
                        tusk driven across it there, hard against the mortised part: no glue, \
                        and it knocks apart. Kerf lists the tusk to make, of clear \
                        straight-grained hardwood; it offers the tusk through the tenon's edges \
                        only, not a key through its cheeks.",
                settings: vec![
                    Setting::new(THROUGH, Value::Toggle(true)),
                    Setting::new(TUSKED, Value::Toggle(true)),
                ],
                case: TUSKED_CASE,
            },
        ]
    }
}

/// What is wrong with the sizes, and what is worth a warning, from the
/// joint's own arithmetic.
fn check(site: &Site, layout: &Layout, sizes: &Sizes) -> Vec<Finding> {
    let (rail, post) = (site.parts[0].part, site.parts[1].part);
    let mut findings = Vec::new();
    let mut wrong = |about: &'static str, says: Says| {
        findings.push(Finding {
            level: Level::Wrong,
            says,
            about,
        });
    };
    let nothing = |label: &str| says!["The ", label.to_owned(), " must be more than nothing."];
    let mut sound = true;
    for (key, label, value) in [
        (THICKNESS, "tenon's thickness", sizes.thickness),
        (WIDTH, "tenon's width", sizes.width),
        (LENGTH, "tenon's length", sizes.reach),
    ] {
        if !value.is_positive() {
            wrong(key, nothing(label));
            sound = false;
        }
    }
    for (key, label, value) in [
        (PROUD, "length the tenon stands proud", sizes.proud),
        (DEEPER, "extra depth of the mortise", sizes.deeper),
        (SET_BACK, "set-back", sizes.set_back),
    ] {
        if value < Length::ZERO {
            wrong(
                key,
                says!["The ", label.to_owned(), " cannot be less than nothing."],
            );
            sound = false;
        }
    }
    if let Some(haunch) = sizes.haunch {
        if !haunch.is_positive() {
            wrong(HAUNCH, nothing("haunch's length"));
            sound = false;
        } else if haunch >= sizes.reach {
            wrong(
                HAUNCH,
                says![
                    "The haunch, ",
                    haunch,
                    " long, is no shorter than the tenon (",
                    sizes.reach,
                    "): make it shorter, or leave it off."
                ],
            );
            sound = false;
        } else if !sizes.set_back.is_positive() && !sizes.centred {
            wrong(
                HAUNCHED,
                says![
                    "The tenon stands level with the edge of ",
                    rail,
                    " nearer the end of ",
                    post,
                    ", so there is no set-back for a haunch to fill: set the tenon back, or leave \
                     the haunch off."
                ],
            );
            sound = false;
        }
    }
    if !sound {
        return findings;
    }

    let rail_width = layout.rail_size(layout.width_axis);
    let rail_thickness = layout.rail_size(layout.thickness_axis);
    let over = |value: Length, limit: Length| Length::from_nm(value.nm() - limit.nm());
    if sizes.width > rail_width {
        wrong(
            WIDTH,
            says![
                "The tenon is ",
                over(sizes.width, rail_width),
                " wider than ",
                rail,
                "."
            ],
        );
        return findings;
    }
    if sizes.thickness > rail_thickness {
        wrong(
            THICKNESS,
            says![
                "The tenon is ",
                over(sizes.thickness, rail_thickness),
                " thicker than ",
                rail,
                "."
            ],
        );
        return findings;
    }
    let past_edge = Length::from_nm(sizes.set_back.nm() + sizes.width.nm() - rail_width.nm());
    if past_edge.is_positive() {
        wrong(
            SET_BACK,
            says![
                "The tenon runs ",
                past_edge,
                " past the edge of ",
                rail,
                ": set it back less."
            ],
        );
        return findings;
    }

    let foot = footprint(layout, sizes);
    // The walls of the mortise across the thickness axis.
    let thickness_axis = layout.thickness_axis;
    let wall = |outward: Direction| {
        crate::boxes::beyond(face(layout.post, outward), face(foot, outward), outward)
    };
    let walls = [
        wall(Direction::plus(thickness_axis)),
        wall(Direction::minus(thickness_axis)),
    ];
    if walls.iter().all(|wall| !wall.is_positive()) {
        wrong(
            THICKNESS,
            if sizes.through {
                says![
                    "The mortise would cut ",
                    post,
                    " in two: the tenon is as thick as ",
                    post,
                    " or thicker."
                ]
            } else {
                says![
                    "The mortise would leave no wood at either side of it in ",
                    post,
                    "."
                ]
            },
        );
        return findings;
    }
    if let Some(open) = walls.iter().find(|wall| !wall.is_positive()) {
        let past = Length::from_nm(-open.nm());
        wrong(
            THICKNESS,
            if past.is_positive() {
                says![
                    "The tenon comes ",
                    past,
                    " out past the side of ",
                    post,
                    "."
                ]
            } else {
                says![
                    "The mortise would break out through the side of ",
                    post,
                    "."
                ]
            },
        );
        return findings;
    }

    // Along the width axis: the wood left at each end of the mortise,
    // towards the post's ends where the width runs along its grain and
    // towards its sides where it runs across.
    let (side, long) = if layout.along_grain {
        ("end", "long")
    } else {
        ("side", "wide")
    };
    let towards = layout.towards_end;
    let end_wood = crate::boxes::beyond(face(layout.post, towards), face(foot, towards), towards);
    let other_way = towards.reversed();
    let other_wood = crate::boxes::beyond(
        face(layout.post, other_way),
        face(foot, other_way),
        other_way,
    );
    if !end_wood.is_positive() && !other_wood.is_positive() {
        wrong(
            WIDTH,
            if sizes.through {
                says![
                    "The mortise would cut ",
                    post,
                    " in two: the tenon is as wide as ",
                    post,
                    " is ",
                    long,
                    "."
                ]
            } else if layout.along_grain {
                says!["The mortise would run the whole length of ", post, "."]
            } else {
                says!["The mortise would run the whole width of ", post, "."]
            },
        );
        return findings;
    }
    for wood in [end_wood, other_wood] {
        if wood < Length::ZERO {
            wrong(
                SET_BACK,
                says![
                    "The tenon comes ",
                    Length::from_nm(-wood.nm()),
                    " out past the ",
                    side,
                    " of ",
                    post,
                    "."
                ],
            );
            return findings;
        }
    }

    // Along the rail: how deep the tenon and the mortise go.
    if !sizes.through {
        let depth = layout.depth;
        if sizes.reach > depth {
            wrong(
                LENGTH,
                says![
                    "The tenon is ",
                    over(sizes.reach, depth),
                    " longer than ",
                    post,
                    " is deep. Make it shorter, or make it a through tenon."
                ],
            );
            return findings;
        }
        if sizes.reach == depth {
            wrong(
                LENGTH,
                says![
                    "The tenon is as long as ",
                    post,
                    " is deep. Make it shorter, or make it a through tenon."
                ],
            );
            return findings;
        }
        if sizes.mortise >= depth {
            wrong(
                DEEPER,
                says!["The mortise leaves no wood on the far side of ", post, "."],
            );
            return findings;
        }
    }

    let mut warn = |about: &'static str, says: Says| {
        findings.push(Finding {
            level: Level::Warning,
            says,
            about,
        });
    };
    if !sizes.through {
        let behind = Length::from_nm(layout.depth.nm() - sizes.mortise.nm());
        if behind.nm().saturating_mul(4) < layout.depth.nm() {
            warn(
                DEEPER,
                says![
                    "The mortise leaves ",
                    behind,
                    " of wood on the far side of ",
                    post,
                    "."
                ],
            );
        }
    }
    // Only where a longer blind tenon would fit: a stub tenon in thin
    // stock is ordinary work, and a through tenon is as long as it can be.
    // Never for a tenon with pegs: the pegs hold it, not the glue on its
    // cheeks, and their own warnings say what length they need past them.
    // The words name the length that fits.
    let twice = Length::from_nm(sizes.thickness.nm().saturating_mul(2));
    let five = Length::from_nm(sizes.thickness.nm().saturating_mul(5));
    let fits = worked_length(sizes.thickness, layout.depth).min(five);
    if !sizes.through && sizes.pegs.is_none() && sizes.reach < fits {
        warn(
            LENGTH,
            says![
                "The tenon goes ",
                sizes.reach,
                " into ",
                post,
                ", less than five times its thickness: a tenon up to ",
                fits,
                " fits here and holds better."
            ],
        );
    }
    // American Woodworker: at least twice as long as it is thick, whether
    // a longer one fits or not.
    if !sizes.through && sizes.reach < twice {
        warn(
            LENGTH,
            says![
                "The tenon is only ",
                sizes.reach,
                " long, less than twice its thickness (",
                twice,
                "). A tenon that short has too little glue face to hold: make it longer, or \
                 choose another joint."
            ],
        );
    }
    if sizes.width.nm() > sizes.thickness.nm().saturating_mul(6) {
        warn(
            WIDTH,
            says![
                "The tenon is ",
                sizes.width,
                " wide and ",
                sizes.thickness,
                " thick, more than six times as wide as it is thick. The rail shrinks and \
                 swells across its width and the mortise does not, so a tenon that wide works \
                 loose: make it narrower with a haunch beside it, a haunched tenon, or cut it as \
                 two tenons with a gap between them, which Kerf does not draw yet."
            ],
        );
    }

    // The wood left between the mortise and an end of the post, along
    // whichever axis runs along the post's grain: the tenon's width or its
    // thickness. One rule for both: at least the tenon's thickness, and
    // never less than 3/8 in.
    let need = sizes.thickness.max(END_WOOD);
    let short_end = |wood: Length, on_width: bool| {
        if on_width {
            says![
                "The mortise leaves only ",
                wood,
                " of wood at the end of ",
                post,
                ", less than ",
                need,
                ". That short grain can split out: set the tenon further back, move ",
                rail,
                " away from the end of ",
                post,
                ", or use a half lap."
            ]
        } else {
            says![
                "The mortise leaves only ",
                wood,
                " of wood at the end of ",
                post,
                ", less than ",
                need,
                ". That short grain can split out: move ",
                rail,
                " away from the end of ",
                post,
                ", or use a half lap."
            ]
        }
    };
    if layout.along_grain {
        for wood in [end_wood, other_wood] {
            if wood == Length::ZERO {
                warn(
                    SET_BACK,
                    says![
                        "The mortise is open at the end of ",
                        post,
                        ". Short grain there splits easily: set the tenon back from the end."
                    ],
                );
            } else if wood < need {
                warn(SET_BACK, short_end(wood, true));
            }
        }
        // Across the tenon's thickness the walls of the mortise are long
        // grain: American Woodworker keeps them at least as thick as the
        // tenon.
        if let Some(wall) = walls.iter().min().copied()
            && wall < sizes.thickness
        {
            warn(
                THICKNESS,
                says![
                    "The mortise leaves only ",
                    wall,
                    " of wood beside it in ",
                    post,
                    ", thinner than the tenon is thick (",
                    sizes.thickness,
                    "). The walls of a mortise want to be at least as thick as the tenon: make \
                     the tenon thinner, or move ",
                    rail,
                    " in from the face of ",
                    post,
                    "."
                ],
            );
        }
    } else {
        for wood in [end_wood, other_wood] {
            // Beside a mortise across the grain the wood is long grain:
            // only a mortise open at the side is worth a word.
            if wood == Length::ZERO {
                warn(
                    SET_BACK,
                    says![
                        "The mortise is open at the side of ",
                        post,
                        ": set the tenon back from it."
                    ],
                );
            }
        }
        // The tenon's thickness runs along the post's grain: the walls
        // across it are the wood at the post's ends.
        if let Some(wood) = walls.iter().min().copied()
            && wood < need
        {
            warn(THICKNESS, short_end(wood, false));
        }
        // Kerf's own: a mortise across the grain that is both longer than
        // half the post's width that way and deeper than half its
        // thickness cuts through most of the long grain there.
        let across = layout.post_size(layout.width_axis);
        if sizes.width.nm().saturating_mul(2) > across.nm()
            && sizes.mortise.nm().saturating_mul(2) > layout.depth.nm()
        {
            warn(
                WIDTH,
                says![
                    "The mortise runs ",
                    sizes.width,
                    " across the grain of ",
                    post,
                    ", more than half its ",
                    across,
                    " width, and ",
                    sizes.mortise,
                    " deep, more than half its ",
                    layout.depth,
                    " thickness. That cuts through most of the long grain holding ",
                    post,
                    " together there: make the tenon narrower or shorter."
                ],
            );
        }
    }
    if let Some(pegs) = &sizes.pegs {
        check_pegs(site, &foot, layout, sizes, pegs, &mut findings);
    }
    if let Some(flare) = &sizes.flare {
        check_flare(site, &foot, layout, sizes, flare, &mut findings);
    }
    if let Some(tusk) = &sizes.tusk {
        check_tusk(site, &foot, layout, sizes, tusk, &mut findings);
    }
    findings
}

/// What is wrong with a tusk, and what is worth a warning.
fn check_tusk(
    site: &Site,
    foot: &Extent,
    layout: &Layout,
    sizes: &Sizes,
    tusk: &locks::Tusk,
    findings: &mut Vec<Finding>,
) {
    let post = site.parts[1].part;
    let mut say = |level: Level, about: &'static str, says: Says| {
        findings.push(Finding { level, says, about });
    };
    if !sizes.through {
        say(
            Level::Wrong,
            TUSKED,
            says![
                "A tusk is driven through the tenon where it stands past the far side of ",
                post,
                ", so a tusked tenon must go through: turn on Through, or leave the tusk off."
            ],
        );
        return;
    }
    if sizes.flare.is_some() {
        say(
            Level::Wrong,
            TUSKED,
            says![
                "A tenon is wedged or tusked, not both: the wedges are driven into the end the \
                 tusk goes through. Leave one off."
            ],
        );
        return;
    }
    let (rise, run) = tusk.taper;
    if rise == 0 || run == 0 || rise >= run {
        say(
            Level::Wrong,
            TUSK_TAPER,
            says![format!(
                "A taper of {rise} in {run} is not one a tusk can have: make it a gentle slope, \
                 less than one in one and more than none."
            )],
        );
        return;
    }
    if !tusk.thickness.is_positive() || tusk.thickness >= sizes.thickness {
        say(
            Level::Wrong,
            TUSK_THICKNESS,
            says![
                "A tusk ",
                tusk.thickness,
                " thick leaves nothing of the tenon, which is ",
                sizes.thickness,
                " thick, on either side of its hole: make it thinner."
            ],
        );
        return;
    }
    if tusk.inset < Length::ZERO || tusk.inset >= layout.depth {
        say(
            Level::Wrong,
            TUSK_INSET,
            says![
                "The tusk's hole must start inside the far face of ",
                post,
                ", which is ",
                layout.depth,
                " deep: set its inset between nothing and that."
            ],
        );
        return;
    }
    let width = crate::boxes::size(*foot, layout.width_axis);
    let Some(lay) = locks::tusk_lay(width, tusk) else {
        // Not reached: a taper gentler than one in one, as checked above,
        // widens the tusk by less than the tenon's width and the tusk past
        // it, well within reach. Refused in the taper's words if it were.
        say(
            Level::Wrong,
            TUSK_TAPER,
            says![format!(
                "A taper of {rise} in {run} is not one a tusk can have: make it a gentle slope, \
                 less than one in one and more than none."
            )],
        );
        return;
    };
    if !lay.at_tip.is_positive() {
        say(
            Level::Wrong,
            TUSK_WIDTH,
            says![
                "A tusk ",
                tusk.width,
                " wide where it leaves the tenon tapers to nothing before its tip: make it \
                 wider, or its taper gentler."
            ],
        );
        return;
    }
    if sizes.proud <= lay.at_entry {
        say(
            Level::Wrong,
            PROUD,
            says![
                "The tenon stands ",
                sizes.proud,
                " proud of ",
                post,
                ", but the tusk's hole reaches ",
                super::up_to_sixty_fourth(lay.at_entry),
                " past it: let the tenon stand further proud, or make the tusk narrower."
            ],
        );
        return;
    }
    let left = Length::from_nm(sizes.proud.nm() - lay.at_entry.nm());
    // The wood left, rounded down to 1/64 in so that it is printed exactly
    // and never claims more than there is.
    let left_shown =
        Length::from_nm(left.nm() - left.nm().rem_euclid(Length::SIXTY_FOURTH_INCH.nm()));
    if sizes.thickness >= TIMBER_TENON {
        if left < PAST_TUSK_TIMBER {
            say(
                Level::Warning,
                PROUD,
                says![
                    "Only ",
                    left_shown,
                    " of the tenon is left past the tusk's hole. In a timber frame, with a tenon \
                     2\" thick or more, the Timber Frame Engineering Council asks for at least \
                     10\" of tenon beyond the keys, to prevent it splitting: let the tenon stand \
                     further proud."
                ],
            );
        }
    } else if left < PAST_TUSK {
        say(
            Level::Warning,
            PROUD,
            says![
                "Only ",
                left_shown,
                " of the tenon is left past the tusk's hole. In furniture, with a tenon under \
                 2\" thick, Woodsmith leaves at least 1/2\" of solid wood beyond it, so that \
                 driving the tusk does not split the end off: let the tenon stand further proud."
            ],
        );
    }
    if tusk.thickness.nm() * 3 > sizes.thickness.nm() {
        say(
            Level::Warning,
            TUSK_THICKNESS,
            says![
                "The tusk is ",
                tusk.thickness,
                " thick, more than a third of the tenon's ",
                sizes.thickness,
                ": \"If the key is too thick, it may split the cheeks of the tenon\" (Rettie). \
                 Make it no more than a third."
            ],
        );
    } else if tusk.thickness < TUSK_LEAST {
        say(
            Level::Warning,
            TUSK_THICKNESS,
            says![
                "The tusk is ",
                tusk.thickness,
                " thick, too thin to drive home and knock out again without breaking it: make \
                 it at least ",
                TUSK_LEAST,
                ". A tusk is no more than a third of the tenon, so that takes a tenon ",
                Length::from_nm(3 * TUSK_LEAST.nm()),
                " thick or more: cut the tenon thicker, from thicker stock, or lock it with pegs \
                 instead, as Rettie does \"when the tenon is too thin to accommodate a vertical \
                 key\"."
            ],
        );
    }
    if !layout.along_grain {
        say(
            Level::Warning,
            TUSKED,
            says![
                "The tenon lies flat, so the tusk through its edges lies flat too. Rettie keeps \
                 a horizontal wedge for a tenon too thin for an upright one, \"although this is \
                 usually a less secure configuration\": turn the rail on edge if you can."
            ],
        );
    }
}

/// What is wrong with a wedged tenon's flare.
fn check_flare(
    site: &Site,
    foot: &Extent,
    layout: &Layout,
    sizes: &Sizes,
    flare: &locks::Flare,
    findings: &mut Vec<Finding>,
) {
    let post = site.parts[1].part;
    let mut wrong = |about: &'static str, says: Says| {
        findings.push(Finding {
            level: Level::Wrong,
            says,
            about,
        });
    };
    if !sizes.through {
        wrong(
            WEDGED,
            says![
                "Kerf wedges only a through tenon; a blind, fox-wedged tenon is not offered. Turn \
                 on Through, or leave the wedges off."
            ],
        );
        return;
    }
    let (rise, run) = flare.slope;
    let steep = || {
        says![format!(
            "A flare of {rise} in {run} is not one the wedges can fill: make it a gentle \
             slope, less than one in one and more than none."
        )]
    };
    if rise == 0 || run == 0 || rise >= run {
        wrong(FLARE, steep());
        return;
    }
    if !flare.depth.is_positive() || flare.depth > layout.depth {
        wrong(
            FLARE_DEPTH,
            says![
                "The flare must start inside ",
                post,
                ", which is ",
                layout.depth,
                " deep, and run some way: set its depth between nothing and that."
            ],
        );
        return;
    }
    let spread = crate::boxes::size(*foot, locks::spread_axis(site, layout));
    // Not `None`: a slope gentler than one in one, as checked above, over
    // a depth within the post's widens by less than that depth. Refused in
    // the slope's words if it were.
    let (Some(widen), Some((low, high))) = (
        locks::flare_at_face(flare),
        locks::wood_past_flare(site, layout, *foot, flare),
    ) else {
        wrong(FLARE, steep());
        return;
    };
    if widen.nm() * 2 >= spread.nm() {
        wrong(
            FLARE,
            says![
                "A flare of ",
                widen,
                " at each end is too steep or too deep for a tenon ",
                spread,
                " across: the wedges would be thicker than half the tenon. Make the flare \
                 gentler or shallower."
            ],
        );
        return;
    }
    let least = low.min(high);
    if !least.is_positive() {
        wrong(
            FLARE,
            says![
                "The flared mortise would break out of ",
                post,
                ": a flare of ",
                widen,
                " at each end leaves no wood beside it. Make the flare gentler or shallower, or \
                 the tenon narrower."
            ],
        );
        return;
    }
    findings.push(Finding {
        level: Level::Note,
        says: says![
            "The wedges are listed as blanks to cut: each ",
            locks::WEDGE_ALLOWANCE,
            " longer than the flare is deep, and ",
            locks::WEDGE_KERF,
            " thicker at its head than the flare is wide there, for the saw kerf it is driven \
             into. Once the glue is dry, saw off what stands past the tenon and plane it flush."
        ],
        about: WEDGED,
    });
    findings.push(Finding {
        level: Level::Note,
        says: says![
            "Before glue-up, drill a ",
            RELIEF_HOLE,
            " hole through the tenon for each wedge, centred ",
            RELIEF_HOLE,
            " in from its edge and ",
            Length::from_nm(flare.depth.nm() + sizes.proud.nm()),
            " from its end, where the flare starts, and saw a kerf from the end to the hole's \
             inside edge, so that the strip beside it bends into the flare and does not split. \
             Make the wedges of straight-grained wood. Kerf draws neither the holes nor the \
             kerfs."
        ],
        about: WEDGED,
    });
}

/// What is wrong with the pegs, what is worth a warning, and the step in
/// the notes for a drawbore.
fn check_pegs(
    site: &Site,
    foot: &Extent,
    layout: &Layout,
    sizes: &Sizes,
    pegs: &locks::Pegs,
    findings: &mut Vec<Finding>,
) {
    let mut say = |level: Level, about: &'static str, says: Says| {
        findings.push(Finding { level, says, about });
    };
    let post = site.parts[1].part;
    let (diameter, from) = (pegs.diameter, pegs.from_shoulder);
    if layout.thickness_axis == site.grain_in(1, 0) {
        say(
            Level::Wrong,
            PEGS,
            says![
                "The tenon lies flat in ",
                post,
                ", so a peg through its cheeks would run along the grain of ",
                post,
                ": pegs need the tenon on edge, its cheeks along the grain."
            ],
        );
        return;
    }
    if !diameter.is_positive() {
        say(
            Level::Wrong,
            PEG_DIAMETER,
            says!["The pegs' diameter must be more than nothing."],
        );
        return;
    }
    if pegs.drawbore < Length::ZERO {
        say(
            Level::Wrong,
            DRAWBORE,
            says!["The drawbore cannot be less than nothing."],
        );
        return;
    }
    if pegs.count > MOST_PEGS {
        say(
            Level::Wrong,
            PEGS,
            says![format!(
                "Kerf puts at most {MOST_PEGS} pegs in a row across one tenon."
            )],
        );
        return;
    }
    let radius = diameter.nm() / 2;
    if from.nm() <= radius {
        say(
            Level::Wrong,
            PEG_FROM_SHOULDER,
            says![
                "The peg holes, ",
                diameter,
                " across with their centres ",
                from,
                " from the shoulder, would break out through the face of ",
                post,
                ": set them further in."
            ],
        );
        return;
    }
    if from.nm() + radius >= sizes.reach.nm() {
        say(
            Level::Wrong,
            PEG_FROM_SHOULDER,
            says![
                "The peg holes, ",
                diameter,
                " across with their centres ",
                from,
                " from the shoulder, would break out of the end of the tenon, which is ",
                sizes.reach,
                " long: set them nearer the shoulder, or make the tenon longer."
            ],
        );
        return;
    }
    let width = crate::boxes::size(*foot, layout.width_axis);
    let count = i64::from(pegs.count);
    if width.nm() <= diameter.nm() * count {
        say(
            Level::Wrong,
            PEGS,
            says![
                format!("{} pegs ", pegs.count),
                diameter,
                " across do not fit side by side in the tenon's ",
                width,
                " width: use fewer pegs, or thinner ones."
            ],
        );
        return;
    }
    // Nichols, "Determining End & Edge Distance Criteria for Tenon Joints
    // in Timber Structures" (2004), abstract: about 2.5 diameters of tenon
    // past a 3/4 in peg's centre, and 2.8 past a 1 in peg's, to develop its
    // full strength. Kerf holds pegs under 1 in to the first, as it always
    // has, and pegs of 1 in and up to the second.
    let left = Length::from_nm(sizes.reach.nm() - from.nm());
    let (enough, times) = if diameter >= PEG_INCH {
        (Length::from_nm(diameter.nm() * 28 / 10), "2.8")
    } else {
        (Length::from_nm(diameter.nm() * 5 / 2), "two and a half")
    };
    if left < enough {
        say(
            Level::Warning,
            PEG_FROM_SHOULDER,
            says![
                "Only ",
                down_to_sixty_fourth(left),
                format!(
                    " of the tenon is left past the pegs' centres, less than {times} times their \
                     diameter. In tests of oak pegs in tenons, a 3/4\" peg needed about two and a \
                     half diameters there, and a 1\" peg about 2.8, to develop its full strength \
                     before the end of the tenon split out: set the pegs nearer the shoulder, or \
                     make the tenon longer."
                ),
            ],
        );
    }
    // The same abstract: about 3 diameters from a 3/4 in peg's centre to
    // the tenon's edge, and 2.6 from a 1 in peg's. Only for the sizes it
    // tested, 3/4 in and up; pegs of 1 in and up are held to the second.
    // Each peg is in the middle of its share of the width, so the pegs are
    // twice as far from each other as from the edges, and the edges are
    // what hold them; the abstract gives nothing on the spacing itself.
    if diameter >= PEG_TESTED_LEAST {
        let (edge_most, edge_times) = if diameter >= PEG_INCH {
            (diameter.nm() * 26 / 10, "2.6")
        } else {
            (diameter.nm() * 3, "3")
        };
        let edge = Length::from_nm(width.nm() / (2 * count));
        if edge.nm() < edge_most {
            let one_does = count > 1 && width.nm() / 2 >= edge_most;
            let change = if one_does {
                "use one peg, in the middle of the tenon"
            } else {
                "use fewer or thinner pegs, or make the tenon wider"
            };
            say(
                Level::Warning,
                PEGS,
                says![
                    "The pegs' centres are only ",
                    down_to_sixty_fourth(edge),
                    format!(
                        " from the tenon's edges, less than {edge_times} times their diameter. In \
                         tests of oak pegs in tenons, a 3/4\" peg needed about 3 diameters to the \
                         edge, and a 1\" peg about 2.6, to develop its full strength: {change}."
                    ),
                ],
            );
        }
    }
    if from < PEG_IN_LEAST {
        say(
            Level::Warning,
            PEG_FROM_SHOULDER,
            says![
                "The pegs are ",
                from,
                " from the shoulder, nearer than the 3/8\" a drawbore hole is kept in from the \
                 edge of a mortise: any closer and driving the peg can crack ",
                post,
                " there."
            ],
        );
    }
    if pegs.drawbore.is_positive() {
        if sizes.reach < DRAWBORE_TENON_LEAST {
            say(
                Level::Warning,
                DRAWBORE,
                says![
                    "The tenon is only ",
                    sizes.reach,
                    " long to drawbore. Schwarz: \"if your tenon is any shorter than 1-1/4″, then \
                     you risk blowing out the grain in the tenon, ruining your mechanical fit.\" \
                     Make the tenon longer, or set the drawbore to nothing and glue the joint."
                ],
            );
        }
        say(
            Level::Note,
            DRAWBORE,
            says![
                "Drawbore the pegs: bore the hole through the tenon ",
                pegs.drawbore,
                " nearer the shoulder than the holes through ",
                post,
                ", so that driving each peg draws the shoulder tight."
            ],
        );
    }
    say(
        Level::Note,
        PEGS,
        says![
            "Cut each peg ",
            locks::PEG_ALLOWANCE,
            " longer than ",
            post,
            " is thick, point one end to drive it, and saw both ends flush once it is home. \
             Kerf draws it flush and does not draw the point. Make the pegs of a hard wood, \
             even in a softwood frame: the Timber Frame Engineering Council tables pegs of \
             maple, birch, ash, oak and locust in frames of pine and fir as well as oak, and the \
             Hokkaido tests used oak pins."
        ],
    );
}

/// The made-up joints of this kind.
fn cases(kind: &MortiseAndTenon) -> Vec<Case> {
    // Made-up stock, on the 1/64 in grid. The first rail and post are the
    // sizes of the woodworking reviewer's worked example, 1 1/2 by 3 1/2 in
    // into 3 1/2 in square; the rest are odd sixty-fourths, so that a part
    // is off centre by half a nanometre in its frame.
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let odd_rail = stock("odd-rail", inches_64(223), inches_64(97));
    let odd_post = stock("odd-post", inches_64(225), inches_64(225));
    let frame = stock("frame", inches_64(157), inches_64(47));
    let stile = stock("stile", inches_64(189), inches_64(47));
    let beam = stock("beam", inches_64(605), inches_64(459));
    let timber = stock("timber", inches_64(617), inches_64(617));
    let one_by = stock("one-by", inches_64(224), inches_64(48));
    let narrow = stock("narrow-board", inches_64(160), inches_64(48));
    let apron = stock("apron", inches_64(256), inches_64(48));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    let door = |settings: Vec<kerf_core::Setting>| door(kind, settings);
    let schwarz = |settings: Vec<kerf_core::Setting>, top: i64| {
        made_up::joined(
            kind,
            vec![rail.clone(), post.clone()],
            rail_and_post(
                &rail,
                &post,
                inches_64(1280),
                inches_64(1920),
                inches_64(top),
                false,
            ),
            settings,
        )
    };
    let tie_post = |settings: Vec<kerf_core::Setting>| {
        made_up::joined(
            kind,
            vec![rail.clone(), post.clone()],
            rail_and_post(
                &rail,
                &post,
                inches_64(1280),
                inches_64(224),
                inches_64(224),
                false,
            ),
            settings,
        )
    };
    // A rail exactly midway up a post, 848/64 in from either end of the
    // 1920/64 in post (849/64 of 1921/64 for the odd sizes): only the name
    // of an end says which the set-back is measured from. The odd
    // rail's default tenon is 108/64 in wide in 223/64, so the default
    // set-back, half of an odd 115/64 in, is half a nanometre off centre.
    let midway_odd = |settings: Vec<kerf_core::Setting>| {
        made_up::joined(
            kind,
            vec![odd_rail.clone(), odd_post.clone()],
            rail_and_post(
                &odd_rail,
                &odd_post,
                inches_64(1279),
                inches_64(1921),
                inches_64(1072),
                false,
            ),
            settings,
        )
    };
    let other_edge = || set(OTHER_EDGE, Value::Toggle(true));
    // The first case is the one the app's tests and pictures take for the
    // kind, so new cases go at the end.
    vec![
        case("rail into a post, defaults", schwarz(Vec::new(), 1664)),
        case(
            "rail level with the top of a post, defaults",
            schwarz(Vec::new(), 1920),
        ),
        case(
            "through tenon, flush with the far side",
            schwarz(vec![set(THROUGH, Value::Toggle(true))], 1664),
        ),
        case(
            "through tenon standing 1/8 in proud",
            schwarz(
                vec![set(THROUGH, Value::Toggle(true)), set(PROUD, length(8))],
                1664,
            ),
        ),
        case(
            "blind tenon in a mortise 1/8 in deeper",
            schwarz(vec![set(DEEPER, length(8))], 1664),
        ),
        case(
            "tenon as thick and wide as the rail",
            schwarz(
                vec![set(THICKNESS, length(96)), set(WIDTH, length(224))],
                1664,
            ),
        ),
        case(
            "corner, tenon flush with the end of the post",
            schwarz(vec![set(SET_BACK, Value::Length(Length::ZERO))], 1920),
        ),
        // A post exactly as long as the rail is wide: the rail is level with
        // both its ends, and only the corner's stored end says which the
        // tenon stands back from.
        case(
            "corner at both ends of a post as long as the rail is wide, defaults",
            tie_post(Vec::new()),
        ),
        case(
            "corner at both ends of a post as long as the rail is wide, tenon flush with an end",
            tie_post(vec![set(SET_BACK, Value::Length(Length::ZERO))]),
        ),
        case(
            "the longest blind tenon",
            schwarz(
                vec![set(
                    LENGTH,
                    Value::Length(Length::from_nm(
                        inches_64(224).nm() - Length::SIXTY_FOURTH_INCH.nm(),
                    )),
                )],
                1664,
            ),
        ),
        case(
            "odd sizes, rail into a post",
            made_up::joined(
                kind,
                vec![odd_rail.clone(), odd_post.clone()],
                rail_and_post(
                    &odd_rail,
                    &odd_post,
                    inches_64(1279),
                    inches_64(1921),
                    inches_64(1601),
                    false,
                ),
                Vec::new(),
            ),
        ),
        case(
            "odd sizes, rail laid flat at the top of a post",
            made_up::joined(
                kind,
                vec![odd_rail.clone(), odd_post.clone()],
                rail_and_post(
                    &odd_rail,
                    &odd_post,
                    inches_64(1279),
                    inches_64(1921),
                    inches_64(1921),
                    true,
                ),
                Vec::new(),
            ),
        ),
        case(
            "thin frame rail into a stile",
            made_up::joined(
                kind,
                vec![frame.clone(), stile.clone()],
                rail_and_post(
                    &frame,
                    &stile,
                    inches_64(800),
                    inches_64(1500),
                    inches_64(1300),
                    false,
                ),
                Vec::new(),
            ),
        ),
        case(
            "heavy beam into a timber post",
            made_up::joined(
                kind,
                vec![beam.clone(), timber.clone()],
                rail_and_post(
                    &beam,
                    &timber,
                    inches_64(5000),
                    inches_64(6000),
                    inches_64(5500),
                    false,
                ),
                Vec::new(),
            ),
        ),
        case(
            "heavy beam through a timber post, proud",
            made_up::joined(
                kind,
                vec![beam.clone(), timber.clone()],
                rail_and_post(
                    &beam,
                    &timber,
                    inches_64(5000),
                    inches_64(6000),
                    inches_64(6000),
                    false,
                ),
                vec![set(THROUGH, Value::Toggle(true)), set(PROUD, length(64))],
            ),
        ),
        case(
            "a rail on edge into the side of a rail on edge, level with it",
            on_edge(kind, &rail),
        ),
        case(
            "a thin rail laid flat level with the top of a post, little wood above",
            made_up::joined(
                kind,
                vec![one_by.clone(), post.clone()],
                rail_and_post(
                    &one_by,
                    &post,
                    inches_64(1280),
                    inches_64(1920),
                    inches_64(1920),
                    true,
                ),
                Vec::new(),
            ),
        ),
        case("rail midway up a post, defaults", schwarz(Vec::new(), 1072)),
        case(
            "rail midway up a post, tenon flush with an edge",
            schwarz(vec![set(SET_BACK, Value::Length(Length::ZERO))], 1072),
        ),
        case(
            "rail midway up a post, tenon flush with the other edge",
            schwarz(
                vec![set(SET_BACK, Value::Length(Length::ZERO)), other_edge()],
                1072,
            ),
        ),
        case(
            "odd sizes, rail midway up a post, defaults",
            midway_odd(Vec::new()),
        ),
        case(
            "odd sizes, rail midway up a post, other edge on but no set-back set",
            midway_odd(vec![other_edge()]),
        ),
        // A board laid flat, centred across the post: 160/64 in of board in
        // 224/64 in of post leaves 32/64 in either side, so neither side is
        // nearer, and a set-back is measured from the side along the
        // board's own positive axis, which a mirror carries as it is.
        case(
            "board laid flat, centred across a post, set back 1/4 in from a side",
            made_up::joined(
                kind,
                vec![narrow.clone(), post.clone()],
                rail_and_post(
                    &narrow,
                    &post,
                    inches_64(1280),
                    inches_64(1920),
                    inches_64(1664),
                    true,
                ),
                vec![set(SET_BACK, length(16))],
            ),
        ),
        // A door's top rail into its stile, the rail level with the
        // stile's top: the haunch fills the set-back towards the top.
        case(
            "a door's rail into its stile at the top, a haunched tenon",
            door(vec![set(HAUNCHED, Value::Toggle(true))]),
        ),
        case(
            "a haunched tenon, the haunch set 1/4 in long",
            door(vec![
                set(HAUNCHED, Value::Toggle(true)),
                set(HAUNCH, length(16)),
            ]),
        ),
        // An apron 4 by 3/4 in into a leg 1 3/4 in square, level with its
        // top: the groove a leg takes in a broad face is a third of it, held
        // to 3/8 in for the haunch.
        case(
            "an apron into a leg at its top, a haunched tenon",
            made_up::joined(
                kind,
                vec![apron.clone(), leg.clone()],
                rail_and_post(
                    &apron,
                    &leg,
                    inches_64(768),
                    inches_64(1792),
                    inches_64(1792),
                    false,
                ),
                vec![set(HAUNCHED, Value::Toggle(true))],
            ),
        ),
        // The pegged tenon's picture: a short rail into a short post.
        case(
            "a pegged tenon, two pegs, rail into a post",
            short(vec![set(PEGS, Value::Count(2))]),
        ),
        case(
            "a pegged tenon, one peg, no drawbore, in odd sizes",
            made_up::joined(
                kind,
                vec![odd_rail.clone(), odd_post.clone()],
                rail_and_post(
                    &odd_rail,
                    &odd_post,
                    inches_64(1279),
                    inches_64(1921),
                    inches_64(1601),
                    false,
                ),
                vec![
                    set(PEGS, Value::Count(1)),
                    set(DRAWBORE, Value::Length(Length::ZERO)),
                ],
            ),
        ),
        case(
            "a through tenon with four pegs, in a heavy timber",
            made_up::joined(
                kind,
                vec![beam.clone(), timber.clone()],
                rail_and_post(
                    &beam,
                    &timber,
                    inches_64(5000),
                    inches_64(6000),
                    inches_64(5500),
                    false,
                ),
                vec![
                    set(THROUGH, Value::Toggle(true)),
                    set(PEGS, Value::Count(4)),
                ],
            ),
        ),
        case(
            "a door's haunched tenon with a peg",
            door(vec![
                set(HAUNCHED, Value::Toggle(true)),
                set(PEGS, Value::Count(1)),
            ]),
        ),
        // The wedged tenon's picture: the rail comes from the far side, so
        // that the face its tenon comes through, with the wedges, faces the
        // camera.
        case(
            "a wedged through tenon, rail into a post from the far side",
            short_from_far_side(vec![
                set(THROUGH, Value::Toggle(true)),
                set(WEDGED, Value::Toggle(true)),
            ]),
        ),
        case(
            "a wedged through tenon laid flat, in odd sizes, standing proud",
            made_up::joined(
                kind,
                vec![odd_rail.clone(), odd_post.clone()],
                rail_and_post(
                    &odd_rail,
                    &odd_post,
                    inches_64(1279),
                    inches_64(1921),
                    inches_64(1601),
                    true,
                ),
                vec![
                    set(THROUGH, Value::Toggle(true)),
                    set(PROUD, Value::Length(inches_64(9))),
                    set(WEDGED, Value::Toggle(true)),
                ],
            ),
        ),
        case(
            "a wedged and pegged through tenon in a heavy timber, a steep shallow flare",
            made_up::joined(
                kind,
                vec![beam.clone(), timber.clone()],
                rail_and_post(
                    &beam,
                    &timber,
                    inches_64(5000),
                    inches_64(6000),
                    inches_64(5500),
                    false,
                ),
                vec![
                    set(THROUGH, Value::Toggle(true)),
                    set(WEDGED, Value::Toggle(true)),
                    set(FLARE, Value::Slope { rise: 1, run: 8 }),
                    set(FLARE_DEPTH, Value::Length(inches_64(97))),
                    set(PEGS, Value::Count(2)),
                ],
            ),
        ),
        case(
            "a tusked tenon, rail into a post",
            short(vec![
                set(THROUGH, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
            ]),
        ),
        // The tusked tenon's picture: a rail thick enough that a third of
        // its tenon is a 1/4 in tusk.
        case(
            "a tusked tenon, a thick rail into a post",
            thick_short(vec![
                set(THROUGH, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
            ]),
        ),
        case(
            "a tusked tenon laid flat, in odd sizes, driven from the other edge",
            made_up::joined(
                kind,
                vec![odd_rail.clone(), odd_post.clone()],
                rail_and_post(
                    &odd_rail,
                    &odd_post,
                    inches_64(1279),
                    inches_64(1921),
                    inches_64(1601),
                    true,
                ),
                vec![
                    set(THROUGH, Value::Toggle(true)),
                    set(TUSKED, Value::Toggle(true)),
                    set(TUSK_OTHER_EDGE, Value::Toggle(true)),
                ],
            ),
        ),
        case(
            "a tusked and pegged tenon in a heavy timber, a steep taper",
            made_up::joined(
                kind,
                vec![beam.clone(), timber.clone()],
                rail_and_post(
                    &beam,
                    &timber,
                    inches_64(5000),
                    inches_64(6000),
                    inches_64(5500),
                    false,
                ),
                vec![
                    set(THROUGH, Value::Toggle(true)),
                    set(TUSKED, Value::Toggle(true)),
                    set(TUSK_TAPER, Value::Slope { rise: 1, run: 6 }),
                    set(TUSK_INSET, Value::Length(inches_64(3))),
                    set(PEGS, Value::Count(2)),
                ],
            ),
        ),
    ]
}

/// A rail 3 1/2 by 1 1/2 in and 10 in long, on edge into a post 3 1/2 in
/// square and 20 in tall, its upper edge 16 in up: short, for a picture.
fn short(settings: Vec<kerf_core::Setting>) -> Result<kerf_core::Document, String> {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    made_up::joined(
        &MortiseAndTenon,
        vec![rail.clone(), post.clone()],
        rail_and_post(
            &rail,
            &post,
            inches_64(640),
            inches_64(1280),
            inches_64(1024),
            false,
        ),
        settings,
    )
}

/// The rail and post of [`short`], shorter, and the rail behind the post: a
/// rail 5 in long lying along the world's -Y, on edge, its upper edge 5 1/2
/// in up, its bottom end against the back face of a post 8 in tall, at y =
/// -1 3/4 in, so that its tenon comes through the post's front face, at y =
/// 1 3/4 in, which the view's camera at +X and +Y sees broadside.
fn short_from_far_side(settings: Vec<kerf_core::Setting>) -> Result<kerf_core::Document, String> {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let facing =
        made_up::lying(made_up::plus(Axis::Z), made_up::minus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        made_up::part_at(
            1,
            "Rail",
            &rail,
            inches_64(320),
            facing,
            kerf_core::Point3::new(inches_64(-48), inches_64(-112 - 320), inches_64(128)),
        ),
        made_up::part(
            2,
            "Post",
            &post,
            inches_64(512),
            made_up::STANDING,
            kerf_core::Point3::default(),
        ),
    ];
    made_up::joined(&MortiseAndTenon, vec![rail, post], parts, settings)
}

/// As [`short`], with a rail 3 1/2 by 2 1/4 in: its tenon 3/4 in thick.
fn thick_short(settings: Vec<kerf_core::Setting>) -> Result<kerf_core::Document, String> {
    let rail = stock("thick-rail", inches_64(224), inches_64(144));
    let post = stock("post", inches_64(224), inches_64(224));
    made_up::joined(
        &MortiseAndTenon,
        vec![rail.clone(), post.clone()],
        rail_and_post(
            &rail,
            &post,
            inches_64(640),
            inches_64(1280),
            inches_64(1024),
            false,
        ),
        settings,
    )
}

/// A door's top rail, 2 1/2 by 3/4 in and 6 in long, on edge against the
/// edge of its stile, the same stock and 10 in tall, the rail's upper edge
/// level with the stile's top and their faces level.
fn door(
    kind: &MortiseAndTenon,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let frame = stock("door-frame", inches_64(160), inches_64(48));
    made_up::joined(
        kind,
        vec![frame.clone()],
        rail_and_post(
            &frame,
            &frame,
            inches_64(384),
            inches_64(640),
            inches_64(640),
            false,
        ),
        settings,
    )
}

/// A cross rail on edge with its end on the back face of an apron on
/// edge, both of `rail`, level with it top and bottom: the tenon stands
/// upright and the mortise runs across the apron's grain.
fn on_edge(kind: &MortiseAndTenon, rail: &kerf_core::Stock) -> Result<kerf_core::Document, String> {
    let edge_up = |grain| made_up::lying(made_up::plus(Axis::Z), made_up::plus(grain));
    let thickness = rail.thickness.starting();
    made_up::joined(
        kind,
        vec![rail.clone()],
        vec![
            made_up::part_at(
                1,
                "Cross rail",
                rail,
                inches_64(1152),
                edge_up(Axis::Y).ok_or("no facing")?,
                kerf_core::Point3::new(inches_64(640), thickness, Length::ZERO),
            ),
            made_up::part_at(
                2,
                "Apron",
                rail,
                inches_64(1920),
                edge_up(Axis::X).ok_or("no facing")?,
                kerf_core::Point3::default(),
            ),
        ],
        Vec::new(),
    )
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &MortiseAndTenon) -> Vec<Refusal> {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    let schwarz = |settings: Vec<kerf_core::Setting>| {
        made_up::joined(
            kind,
            vec![rail.clone(), post.clone()],
            rail_and_post(
                &rail,
                &post,
                inches_64(1280),
                inches_64(1920),
                inches_64(1664),
                false,
            ),
            settings,
        )
    };
    let splice = {
        let facing =
            made_up::lying(made_up::plus(Axis::Z), made_up::plus(Axis::X)).unwrap_or_default();
        let parts = vec![
            made_up::part(
                1,
                "Rail",
                &rail,
                inches_64(640),
                facing,
                kerf_core::Point3::default(),
            ),
            made_up::part(
                2,
                "Post",
                &rail,
                inches_64(640),
                facing,
                kerf_core::Point3::new(inches_64(640), Length::ZERO, Length::ZERO),
            ),
        ];
        made_up::joined(kind, vec![rail.clone()], parts, Vec::new())
    };
    vec![
        refusal(
            "a tenon wider than the rail",
            schwarz(vec![set(WIDTH, length(232))]),
            "The tenon is 1/8\" wider than Rail.",
        ),
        refusal(
            "a tenon thicker than the rail",
            schwarz(vec![set(THICKNESS, length(224))]),
            "The tenon is 2\" thicker than Rail.",
        ),
        refusal(
            "a through tenon as thick as the post it goes through",
            made_up::joined(
                kind,
                vec![post.clone()],
                rail_and_post(
                    &post,
                    &post,
                    inches_64(1280),
                    inches_64(1920),
                    inches_64(1664),
                    false,
                ),
                vec![
                    set(THROUGH, Value::Toggle(true)),
                    set(THICKNESS, length(224)),
                ],
            ),
            "The mortise would cut Post in two: the tenon is as thick as Post or thicker.",
        ),
        refusal(
            "a blind tenon longer than the post is deep",
            schwarz(vec![set(LENGTH, length(240))]),
            "The tenon is 1/4\" longer than Post is deep. Make it shorter, or make it a through tenon.",
        ),
        refusal(
            "a blind mortise to the far side",
            schwarz(vec![set(DEEPER, length(64))]),
            "The mortise leaves no wood on the far side of Post.",
        ),
        refusal(
            "rails end to end",
            splice,
            "Rail and Post meet end to end. A mortise and tenon joins the end of one part to the side of another.",
        ),
        refusal(
            "a length given as a number",
            schwarz(vec![set(LENGTH, Value::Count(3))]),
            "The setting \"Tenon length\" holds the wrong sort of value: it takes a length.",
        ),
        refusal(
            "a haunch with the tenon level with the rail's edge",
            door(
                kind,
                vec![set(HAUNCHED, Value::Toggle(true)), set(SET_BACK, length(0))],
            ),
            "The tenon stands level with the edge of Rail nearer the end of Post, so there is \
             no set-back for a haunch to fill: set the tenon back, or leave the haunch off.",
        ),
        refusal(
            "a haunch as long as the tenon",
            door(
                kind,
                vec![set(HAUNCHED, Value::Toggle(true)), set(HAUNCH, length(80))],
            ),
            "The haunch, 1 1/4\" long, is no shorter than the tenon (1 1/4\"): make it \
             shorter, or leave it off.",
        ),
        refusal(
            "a peg whose hole runs out of the end of the tenon",
            schwarz(vec![
                set(PEGS, Value::Count(1)),
                set(PEG_FROM_SHOULDER, length(152)),
            ]),
            "The peg holes, 1/4\" across with their centres 2 3/8\" from the shoulder, would \
             break out of the end of the tenon, which is 2 1/2\" long: set them nearer the \
             shoulder, or make the tenon longer.",
        ),
        refusal(
            "a peg whose hole runs out through the face of the post",
            schwarz(vec![
                set(PEGS, Value::Count(1)),
                set(PEG_FROM_SHOULDER, length(8)),
            ]),
            "The peg holes, 1/4\" across with their centres 1/8\" from the shoulder, would \
             break out through the face of Post: set them further in.",
        ),
        refusal(
            "four pegs that do not fit across the tenon",
            schwarz(vec![
                set(PEGS, Value::Count(4)),
                set(PEG_DIAMETER, length(28)),
            ]),
            "4 pegs 7/16\" across do not fit side by side in the tenon's 1 3/4\" width: use \
             fewer pegs, or thinner ones.",
        ),
        refusal(
            "five pegs",
            schwarz(vec![set(PEGS, Value::Count(5))]),
            "Kerf puts at most 4 pegs in a row across one tenon.",
        ),
        refusal(
            "pegs of no diameter",
            schwarz(vec![
                set(PEGS, Value::Count(1)),
                set(PEG_DIAMETER, length(0)),
            ]),
            "The pegs' diameter must be more than nothing.",
        ),
        refusal(
            "a drawbore of less than nothing",
            schwarz(vec![set(PEGS, Value::Count(1)), set(DRAWBORE, length(-1))]),
            "The drawbore cannot be less than nothing.",
        ),
        refusal(
            "pegs through a tenon laid flat",
            made_up::joined(
                kind,
                vec![rail.clone(), post.clone()],
                rail_and_post(
                    &rail,
                    &post,
                    inches_64(1280),
                    inches_64(1920),
                    inches_64(1664),
                    true,
                ),
                vec![set(PEGS, Value::Count(2))],
            ),
            "The tenon lies flat in Post, so a peg through its cheeks would run along the \
             grain of Post: pegs need the tenon on edge, its cheeks along the grain.",
        ),
        refusal(
            "wedges in a blind tenon",
            schwarz(vec![set(WEDGED, Value::Toggle(true))]),
            "Kerf wedges only a through tenon; a blind, fox-wedged tenon is not offered. Turn on \
             Through, or leave the wedges off.",
        ),
        refusal(
            "a flare that breaks out of the post",
            made_up::joined(
                kind,
                vec![rail.clone(), post.clone()],
                rail_and_post(
                    &rail,
                    &post,
                    inches_64(1280),
                    inches_64(1920),
                    inches_64(1920),
                    false,
                ),
                vec![
                    set(THROUGH, Value::Toggle(true)),
                    set(WEDGED, Value::Toggle(true)),
                    set(WIDTH, length(192)),
                    set(FLARE, Value::Slope { rise: 1, run: 4 }),
                ],
            ),
            "The flared mortise would break out of Post: a flare of 21/32\" at each end \
             leaves no wood beside it. Make the flare gentler or shallower, or the tenon \
             narrower.",
        ),
        refusal(
            "a flare too steep for the tenon",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(WEDGED, Value::Toggle(true)),
                set(FLARE, Value::Slope { rise: 1, run: 2 }),
            ]),
            "A flare of 1 5/16\" at each end is too steep or too deep for a tenon 1 3/4\" \
             across: the wedges would be thicker than half the tenon. Make the flare gentler \
             or shallower.",
        ),
        refusal(
            "a flare as steep as one in one",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(WEDGED, Value::Toggle(true)),
                set(FLARE, Value::Slope { rise: 1, run: 1 }),
            ]),
            "A flare of 1 in 1 is not one the wedges can fill: make it a gentle slope, less \
             than one in one and more than none.",
        ),
        refusal(
            "a flare deeper than the post",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(WEDGED, Value::Toggle(true)),
                set(FLARE_DEPTH, length(225)),
            ]),
            "The flare must start inside Post, which is 3 1/2\" deep, and run some way: set \
             its depth between nothing and that.",
        ),
        refusal(
            "a tusk through a blind tenon",
            schwarz(vec![set(TUSKED, Value::Toggle(true))]),
            "A tusk is driven through the tenon where it stands past the far side of Post, so \
             a tusked tenon must go through: turn on Through, or leave the tusk off.",
        ),
        refusal(
            "a tenon both wedged and tusked",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(WEDGED, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
            ]),
            "A tenon is wedged or tusked, not both: the wedges are driven into the end the \
             tusk goes through. Leave one off.",
        ),
        refusal(
            "a tusk as thick as the tenon",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
                set(TUSK_THICKNESS, length(32)),
            ]),
            "A tusk 1/2\" thick leaves nothing of the tenon, which is 1/2\" thick, on either \
             side of its hole: make it thinner.",
        ),
        refusal(
            "a tusk that tapers to nothing",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
                set(TUSK_WIDTH, length(4)),
                set(TUSK_TAPER, Value::Slope { rise: 1, run: 4 }),
            ]),
            "A tusk 1/16\" wide where it leaves the tenon tapers to nothing before its tip: \
             make it wider, or its taper gentler.",
        ),
        refusal(
            "a tenon too short for its tusk",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
                set(PROUD, length(32)),
            ]),
            "The tenon stands 1/2\" proud of Post, but the tusk's hole reaches 23/32\" past \
             it: let the tenon stand further proud, or make the tusk narrower.",
        ),
        refusal(
            "a tusk taper as steep as one in one",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
                set(TUSK_TAPER, Value::Slope { rise: 2, run: 1 }),
            ]),
            "A taper of 2 in 1 is not one a tusk can have: make it a gentle slope, less than \
             one in one and more than none.",
        ),
        refusal(
            "a tusk hole that starts outside the post",
            schwarz(vec![
                set(THROUGH, Value::Toggle(true)),
                set(TUSKED, Value::Toggle(true)),
                set(TUSK_INSET, length(224)),
            ]),
            "The tusk's hole must start inside the far face of Post, which is 3 1/2\" deep: \
             set its inset between nothing and that.",
        ),
    ]
}
