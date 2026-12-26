// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The one part the app shows until it can open a project (milestone 1).
//!
//! What the part is, is written once in `kerf_core::demo`: a stock by its
//! name in the catalogue, and a length. No size is written here. `kerf-cli
//! shot` builds the same part by the same steps, so both show the same
//! thing.

use kerf_catalog::Catalog;
use kerf_core::{StockId, demo};
use kerf_geom::{Kernel as _, Mesh, Solid, default_kernel, stock_blank};
use kerf_render::Camera;

use crate::error::AppError;

/// The demo part, ready to draw.
#[derive(Debug, Clone)]
pub struct DemoPart {
    /// Its surface.
    pub mesh: Mesh,
    /// The view the app opens with and comes back to with the Home key.
    pub home: Camera,
}

/// Builds the demo part: its section from the catalogue, its length from
/// `kerf_core::demo`, its surface from the geometry kernel.
///
/// This runs once at start-up, on the main thread, before the window
/// opens. That is right for one board and wrong for a project: from
/// milestone 1 the document's geometry is worked out off the UI thread, and
/// a result that arrives after the document has changed again is dropped
/// (`AGENTS.md`, "Heavy geometry runs off the UI thread").
///
/// # Errors
///
/// A catalogue that will not load or has no such stock, sizes that make no
/// board, or a kernel that gives no mesh.
pub fn build() -> Result<DemoPart, AppError> {
    let catalog = Catalog::builtin()?;
    // The demo part is cut from stock that comes at a set width and thickness.
    let (width, thickness) = catalog
        .stock(&StockId::new(demo::STOCK))
        .and_then(|stock| Some((stock.width.fixed()?, stock.thickness.fixed()?)))
        .ok_or(AppError::NoDemoStock(demo::STOCK))?;
    let blank = stock_blank(width, thickness, demo::LENGTH)?;
    let mesh = default_kernel().evaluate(&Solid::from(blank).to_mm())?;
    let (lowest, highest) = mesh.bounds().ok_or(AppError::EmptyPart)?;
    Ok(DemoPart {
        home: Camera::home(lowest, highest),
        mesh,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part builds, has a surface, and the home view looks at the
    /// middle of it. The sizes themselves are checked where they are
    /// written: in the catalogue and in `kerf_core::demo`.
    #[test]
    fn the_demo_part_builds_and_the_home_view_looks_at_its_middle() {
        let part = build().expect("the demo part builds from the built-in catalogue");
        let (lowest, highest) = part.mesh.bounds().expect("the demo part has a surface");
        for axis in 0..3 {
            assert!(
                highest[axis] > lowest[axis],
                "the part has no size along axis {axis}"
            );
            let middle = (lowest[axis] + highest[axis]) / 2.0;
            assert!(
                (part.home.target_mm[axis] - middle).abs() < 1e-9,
                "axis {axis}: the home view looks at {} and the middle is {middle}",
                part.home.target_mm[axis]
            );
        }
        assert_eq!(part.home, Camera::home(lowest, highest));
    }

    /// The window shows the part the right way round: its width along X,
    /// its thickness along Y and its length up Z (`docs/adr/0001`).
    ///
    /// The catalogue's 2x4 is 3 1/2 in wide and 1 1/2 in thick, which
    /// `kerf-catalog`'s tests hold against the printed table, and the demo
    /// part is 24 in long. In millimetres: 3.5 x 25.4 = 88.9, so 44.45
    /// either side of the middle on X; 1.5 x 25.4 = 38.1, so 19.05 either
    /// side on Y; and 24 x 25.4 = 609.6 up from the bottom end at 0.
    #[test]
    fn the_demo_part_lies_as_the_frame_says() {
        let part = build().expect("the demo part builds from the built-in catalogue");
        let (lowest, highest) = part.mesh.bounds().expect("the demo part has a surface");
        let by_hand = ([-44.45, -19.05, 0.0], [44.45, 19.05, 609.6]);
        for axis in 0..3 {
            assert!(
                (lowest[axis] - by_hand.0[axis]).abs() < 1e-9
                    && (highest[axis] - by_hand.1[axis]).abs() < 1e-9,
                "axis {axis}: the part reaches from {} to {}, and by hand it is {} to {}",
                lowest[axis],
                highest[axis],
                by_hand.0[axis],
                by_hand.1[axis]
            );
        }
    }
}
