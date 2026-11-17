//! Placed components and their pins.
//!
//! A component is placement plus connectivity: a reference, a footprint, a
//! position and rotation, and pins that may name a net. It is deliberately not
//! a footprint definition — that lives in the library — and not a netlist; the
//! netlist is derived and may disagree with an imported one, which is exactly
//! what a comparison should expose.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::board::LayerSide;
use crate::geometry::Point;
use crate::units::Deg;

/// One pin of a placed component.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentPin {
    /// Pin number or name as the source writes it.
    pub number: String,
    /// Net this pin belongs to, when the source says so.
    pub net: Option<String>,
    /// Absolute position in nanometres.
    pub position: Point,
    /// Pin rotation.
    pub rotation: Deg,
}

impl ComponentPin {
    /// Creates a pin.
    #[must_use]
    pub fn new(number: impl Into<String>, position: Point) -> Self {
        Self {
            number: number.into(),
            net: None,
            position,
            rotation: Deg::ZERO,
        }
    }
}

/// A component placed on the board.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    /// Reference designator, such as `R24`.
    pub reference: String,
    /// Value or part number.
    pub value: String,
    /// Footprint name.
    pub footprint: String,
    /// Which side carries it.
    pub side: LayerSide,
    /// Placement origin in nanometres.
    pub position: Point,
    /// Rotation in degrees.
    pub rotation: Deg,
    /// Pins in source order.
    pub pins: Vec<ComponentPin>,
    /// Additional source properties.
    pub properties: BTreeMap<String, String>,
}

impl Default for Component {
    fn default() -> Self {
        Self {
            reference: String::new(),
            value: String::new(),
            footprint: String::new(),
            side: LayerSide::Top,
            position: Point::ORIGIN,
            rotation: Deg::ZERO,
            pins: Vec::new(),
            properties: BTreeMap::new(),
        }
    }
}

impl Component {
    /// The centre of the part's pads, in absolute nanometres.
    ///
    /// `position` is the placement origin: a CAD export writes pin 1 or the
    /// package anchor there, which is where the machine drops the part, not
    /// where its body sits. A centroid overlay and a pick-and-place table want
    /// the middle of the land pattern, so it is taken from the box of the pins;
    /// a part with no pins has only its position to offer.
    #[must_use]
    pub fn centroid(&self) -> Point {
        let mut iter = self.pins.iter().map(|pin| pin.position);
        let Some(first) = iter.next() else {
            return self.position;
        };
        let mut low = first;
        let mut high = first;
        for pin in iter {
            low = Point::new(low.x.min(pin.x), low.y.min(pin.y));
            high = Point::new(high.x.max(pin.x), high.y.max(pin.y));
        }
        Point::new(
            crate::Nm::new((low.x.get() + high.x.get()) / 2),
            crate::Nm::new((low.y.get() + high.y.get()) / 2),
        )
    }

    /// Creates a component with no pins.
    #[must_use]
    pub fn new(
        reference: impl Into<String>,
        value: impl Into<String>,
        footprint: impl Into<String>,
        side: LayerSide,
        position: Point,
        rotation: Deg,
    ) -> Self {
        Self {
            reference: reference.into(),
            value: value.into(),
            footprint: footprint.into(),
            side,
            position,
            rotation,
            pins: Vec::new(),
            properties: BTreeMap::new(),
        }
    }

    /// Pins that name a net.
    #[must_use]
    pub fn connected_pins(&self) -> usize {
        self.pins.iter().filter(|pin| pin.net.is_some()).count()
    }
}

#[cfg(test)]
mod tests {
    fn pin(x: i64, y: i64) -> ComponentPin {
        ComponentPin::new("1", Point::new(crate::Nm::new(x), crate::Nm::new(y)))
    }

    #[test]
    fn the_centroid_is_the_middle_of_the_pins_not_the_placement_point() {
        // An ODB++ `CMP` point is pin 1 on many real parts: a quad flat pack
        // written at a corner put the crosshair on the corner pad.
        let mut component = Component::new(
            "U1",
            "",
            "QFN",
            LayerSide::Top,
            Point::new(crate::Nm::new(0), crate::Nm::new(0)),
            Deg::ZERO,
        );
        for (x, y) in [
            (0, 0),
            (10_000_000, 0),
            (0, 4_000_000),
            (10_000_000, 4_000_000),
        ] {
            component.pins.push(pin(x, y));
        }
        let centre = component.centroid();
        assert_eq!(centre.x.get(), 5_000_000);
        assert_eq!(centre.y.get(), 2_000_000);
    }

    #[test]
    fn a_part_without_pins_has_its_position_as_the_centroid() {
        let component = Component::new(
            "TP1",
            "",
            "",
            LayerSide::Top,
            Point::new(crate::Nm::new(1_000_000), crate::Nm::new(2_000_000)),
            Deg::ZERO,
        );
        assert_eq!(component.centroid(), component.position);
    }

    use super::*;
    use crate::units::Nm;

    #[test]
    fn connected_pins_ignore_unconnected_ones() {
        let mut component = Component::new(
            "R1",
            "10k",
            "R0402",
            LayerSide::Top,
            Point::new(Nm::new(1_000_000), Nm::new(2_000_000)),
            Deg::ZERO,
        );
        let mut first = ComponentPin::new("1", Point::ORIGIN);
        first.net = Some("GND".to_owned());
        component.pins.push(first);
        component.pins.push(ComponentPin::new("2", Point::ORIGIN));
        assert_eq!(component.connected_pins(), 1);
    }
}
