//! Units: a value with a physical dimension, converted by dimension.
//!
//! A unit is seven integer exponents (SI base dimensions) plus a scale to SI, so
//! `10_ft + 1_m` adds 3.048 to 1 and answers in metres — the unit of the left
//! operand, as the device does. Compound results print as SI dimensions
//! (`m*s^-1`); a unit we know by name prints as its symbol (`_ft`).

use std::fmt;

use crate::Number;

/// The SI base dimensions, in order.
pub const DIMENSIONS: [&str; 7] = ["m", "s", "kg", "A", "K", "mol", "cd"];

/// The dimension vector: metres, seconds, kilograms, amperes, kelvin, mole,
/// candela.
pub type Dims = [i8; 7];

/// A unit: its exponents, its scale to SI, and the symbol it was written with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    /// Exponents of the base dimensions.
    pub dims: Dims,
    /// How many SI units one of these is.
    pub scale: f64,
    /// The symbol as typed (`m`, `ft`), when the unit has a name.
    pub symbol: Option<&'static str>,
}

impl Unit {
    /// A unit from its parts.
    #[must_use]
    pub const fn new(dims: Dims, scale: f64, symbol: Option<&'static str>) -> Self {
        Unit {
            dims,
            scale,
            symbol,
        }
    }

    /// The dimension-free unit.
    #[must_use]
    pub const fn none() -> Self {
        Unit::new([0; 7], 1.0, None)
    }

    /// Whether this unit has no dimension, so its value is a plain number.
    #[must_use]
    pub fn is_dimensionless(&self) -> bool {
        self.dims == [0; 7]
    }

    /// The product's unit. Times a plain number the named unit survives, so
    /// `10 * 1_ft` still reads `10_ft`.
    #[must_use]
    pub fn mul(&self, other: &Unit) -> Unit {
        let mut dims = self.dims;
        for (slot, add) in dims.iter_mut().zip(other.dims) {
            *slot = slot.saturating_add(add);
        }
        let symbol = match (self.is_dimensionless(), other.is_dimensionless()) {
            (true, _) => other.symbol,
            (_, true) => self.symbol,
            _ => None,
        };
        Unit::new(dims, self.scale * other.scale, symbol)
    }

    /// The quotient's unit; dividing by a plain number keeps the name.
    #[must_use]
    pub fn div(&self, other: &Unit) -> Unit {
        let mut dims = self.dims;
        for (slot, take) in dims.iter_mut().zip(other.dims) {
            *slot = slot.saturating_sub(take);
        }
        let symbol = if other.is_dimensionless() {
            self.symbol
        } else {
            None
        };
        Unit::new(dims, self.scale / other.scale, symbol)
    }
}

/// A unit exponent as the device prints it: `²`, `³`, or `^n` past nine.
fn superscript(power: u8) -> String {
    match power {
        1 => String::new(),
        2 => "²".into(),
        3 => "³".into(),
        4 => "⁴".into(),
        5 => "⁵".into(),
        6 => "⁶".into(),
        7 => "⁷".into(),
        8 => "⁸".into(),
        9 => "⁹".into(),
        other => format!("^{other}"),
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The device always writes the leading underscore, named or not.
        if let Some(symbol) = self.symbol {
            return write!(f, "_{symbol}");
        }
        if self.is_dimensionless() {
            return Ok(());
        }
        // The device's own form, measured: `_kg·_m²/_s`, with the positive
        // dimensions above the division and the negative ones below.
        let mut parts: Vec<String> = Vec::new();
        let mut below: Vec<String> = Vec::new();
        for (index, name) in DIMENSIONS.iter().enumerate() {
            let exponent = self.dims[index];
            if exponent == 0 {
                continue;
            }
            let target = if exponent > 0 { &mut parts } else { &mut below };
            target.push(format!("_{name}{}", superscript(exponent.unsigned_abs())));
        }
        if parts.is_empty() {
            parts.push("1".to_string());
        }
        f.write_str(&parts.join("·"))?;
        // Measured: each negative dimension gets its own slash, `_m³/_kg/_s²`.
        for part in &below {
            write!(f, "/{part}")?;
        }
        Ok(())
    }
}

/// A value with a unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Quantity {
    /// The number in these units.
    pub value: Number,
    /// The unit.
    pub unit: Unit,
}

impl Quantity {
    /// A value with a unit.
    #[must_use]
    pub fn new(value: Number, unit: Unit) -> Self {
        Quantity { value, unit }
    }

    /// The value in SI.
    #[must_use]
    pub fn to_si(&self) -> f64 {
        self.value.to_f64() * self.unit.scale
    }

    /// Sum, converting the right operand into the left one's unit.
    pub fn add(&self, other: &Quantity) -> Option<Quantity> {
        if self.unit.dims != other.unit.dims {
            return None;
        }
        let factor = other.unit.scale / self.unit.scale;
        // Same unit: add the numbers as they are, so exact stays exact.
        let converted = if (factor - 1.0).abs() < f64::EPSILON {
            other.value.clone()
        } else {
            other.value.mul(&Number::approx(factor))
        };
        Some(Quantity::new(self.value.add(&converted), self.unit))
    }

    /// Difference, converting as [`Self::add`] does.
    pub fn sub(&self, other: &Quantity) -> Option<Quantity> {
        self.add(&Quantity::new(other.value.neg(), other.unit))
    }

    /// Product.
    #[must_use]
    pub fn mul(&self, other: &Quantity) -> Quantity {
        Quantity::new(self.value.mul(&other.value), self.unit.mul(&other.unit))
    }

    /// Quotient, if the divisor is not zero.
    pub fn div(&self, other: &Quantity) -> Result<Quantity, crate::MathError> {
        Ok(Quantity::new(
            self.value.div(&other.value)?,
            self.unit.div(&other.unit),
        ))
    }

    /// The negative.
    #[must_use]
    pub fn neg(&self) -> Quantity {
        Quantity::new(self.value.neg(), self.unit)
    }
}

/// The named units the calculator knows: symbol, dimension exponents, scale to SI.
const UNITS: &[(&str, Dims, f64)] = &[
    // SI base.
    ("m", [1, 0, 0, 0, 0, 0, 0], 1.0),
    ("s", [0, 1, 0, 0, 0, 0, 0], 1.0),
    ("kg", [0, 0, 1, 0, 0, 0, 0], 1.0),
    ("A", [0, 0, 0, 1, 0, 0, 0], 1.0),
    ("K", [0, 0, 0, 0, 1, 0, 0], 1.0),
    ("mol", [0, 0, 0, 0, 0, 1, 0], 1.0),
    ("cd", [0, 0, 0, 0, 0, 0, 1], 1.0),
    // SI derived.
    ("g", [0, 0, 1, 0, 0, 0, 0], 0.001),
    ("Hz", [0, -1, 0, 0, 0, 0, 0], 1.0),
    ("N", [1, -2, 1, 0, 0, 0, 0], 1.0),
    ("J", [2, -2, 1, 0, 0, 0, 0], 1.0),
    ("W", [2, -3, 1, 0, 0, 0, 0], 1.0),
    ("C", [0, 1, 0, 1, 0, 0, 0], 1.0),
    ("V", [2, -3, 1, -1, 0, 0, 0], 1.0),
    ("Pa", [-1, -2, 1, 0, 0, 0, 0], 1.0),
    // Time.
    ("min", [0, 1, 0, 0, 0, 0, 0], 60.0),
    ("hr", [0, 1, 0, 0, 0, 0, 0], 3600.0),
    // Imperial, as the device's unit menus offer.
    ("ft", [1, 0, 0, 0, 0, 0, 0], 0.3048),
    ("in", [1, 0, 0, 0, 0, 0, 0], 0.0254),
    ("mi", [1, 0, 0, 0, 0, 0, 0], 1609.344),
    ("yd", [1, 0, 0, 0, 0, 0, 0], 0.9144),
    ("lb", [0, 0, 1, 0, 0, 0, 0], 0.453_592_37),
];

/// The unit called `symbol` (without its leading underscore).
#[must_use]
pub fn unit(symbol: &str) -> Option<Unit> {
    UNITS
        .iter()
        .find(|(name, ..)| *name == symbol)
        .map(|(name, dims, scale)| Unit::new(*dims, *scale, Some(name)))
}

/// Every unit symbol the calculator knows.
#[must_use]
pub fn unit_names() -> Vec<&'static str> {
    UNITS.iter().map(|(name, ..)| *name).collect()
}
