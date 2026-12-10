#![doc = include_str!("../README.md")]

pub mod alignment;
pub mod builder;
pub mod cell;
pub mod constraint;
pub mod padding;
pub mod row;
pub mod style;
pub mod table;
pub mod vertical_alignment;

use core::fmt;

pub use alignment::Alignment;
pub use builder::TableBuilder;
pub use cell::Cell;
pub use constraint::{InvalidPercentage, Percentage, WidthConstraint};
pub use padding::Padding;
pub use row::Row;
pub use style::TableStyle;
pub use table::Table;
pub use vertical_alignment::VerticalAlignment;

/// Error for parsing the crate's string enums (`Alignment`, `TableStyle`,
/// `VerticalAlignment`).
///
/// `Display`/`Error` are hand-written to keep the library zero-dependency —
/// the same reasoning as [`InvalidPercentage`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownVariant {
    /// The enum being parsed, e.g. `"Alignment"`.
    pub enum_name: &'static str,
    /// The input that matched no variant.
    pub input: String,
}

impl fmt::Display for UnknownVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown {} variant: `{}`", self.enum_name, self.input)
    }
}

impl std::error::Error for UnknownVariant {}

/// Error for index arguments beyond the end of a row or column list.
/// Insert positions may be `0..=len` — inserting at `len` appends — so the
/// bound in the error is the length the index must not exceed.
///
/// Hand-written `Display`/`Error` for the zero-dependency reason above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexOutOfBounds {
    /// The index that was requested.
    pub index: usize,
    /// The length the index had to stay within (exclusive).
    pub len: usize,
}

impl fmt::Display for IndexOutOfBounds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "index {} out of bounds: must be <= {}",
            self.index, self.len
        )
    }
}

impl std::error::Error for IndexOutOfBounds {}
