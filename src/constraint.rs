use core::fmt;

/// A percentage in `1..=100`, constructible only through validation.
///
/// `Display`/`Error` are hand-written to keep the library zero-dependency;
/// pulling in thiserror for one error type would cost a proc-macro tree for
/// no gain (house rule 22: prefer the standard library). Revisit when the
/// crate gains its first dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Percentage(u8);

impl Percentage {
    /// Validates that `value` is in `1..=100`.
    ///
    /// # Errors
    /// Returns [`InvalidPercentage`] when `value` is 0 or greater than 100.
    pub fn new(value: u8) -> Result<Self, InvalidPercentage> {
        Self::try_from(value)
    }

    /// The validated percentage value in `1..=100`.
    #[must_use]
    pub fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Percentage {
    type Error = InvalidPercentage;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if (1..=100).contains(&value) {
            Ok(Self(value))
        } else {
            Err(InvalidPercentage(value))
        }
    }
}

/// The error returned when a percentage is outside `1..=100`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidPercentage(u8);

impl fmt::Display for InvalidPercentage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "percentage must be in 1..=100, got {}", self.0)
    }
}

impl std::error::Error for InvalidPercentage {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WidthConstraint {
    #[default]
    Auto,
    Fixed(usize),
    Min(usize),
    Max(usize),
    Proportional(Percentage),
    Wrap(usize),
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "tests assert; working code returns errors"
)]
mod tests {
    use crate::WidthConstraint;
    use crate::constraint::{InvalidPercentage, Percentage};

    // Goal: Percentage accepts only 1..=100, via constructor and TryFrom.
    #[test]
    fn percentage_validates_range() {
        assert!(Percentage::new(1).is_ok());
        assert!(Percentage::new(100).is_ok());
        assert_eq!(Percentage::new(0), Err(InvalidPercentage(0)));
        assert_eq!(Percentage::new(101), Err(InvalidPercentage(101)));
        assert_eq!(Percentage::try_from(50), Ok(Percentage::new(50).unwrap()));
        assert_eq!(
            Percentage::try_from(101).unwrap_err().to_string(),
            "percentage must be in 1..=100, got 101"
        );
    }

    // Goal: WidthConstraint::Proportional keeps equality and the standard
    // derived Debug shape.
    #[test]
    fn variants_equality() {
        let p = Percentage::new(50).unwrap();
        let cases = [
            (WidthConstraint::Auto, WidthConstraint::Auto, true),
            (WidthConstraint::Fixed(10), WidthConstraint::Fixed(10), true),
            (
                WidthConstraint::Fixed(10),
                WidthConstraint::Fixed(20),
                false,
            ),
            (WidthConstraint::Min(5), WidthConstraint::Min(5), true),
            (WidthConstraint::Max(20), WidthConstraint::Max(20), true),
            (
                WidthConstraint::Proportional(p),
                WidthConstraint::Proportional(p),
                true,
            ),
            (WidthConstraint::Wrap(10), WidthConstraint::Wrap(10), true),
            (WidthConstraint::Auto, WidthConstraint::Fixed(10), false),
        ];
        for (a, b, expected) in cases {
            assert_eq!(a == b, expected);
        }
    }

    #[test]
    fn debug_trait() {
        assert_eq!(format!("{:?}", WidthConstraint::Auto), "Auto");
        assert_eq!(format!("{:?}", WidthConstraint::Fixed(10)), "Fixed(10)");
        assert_eq!(format!("{:?}", WidthConstraint::Min(5)), "Min(5)");
        assert_eq!(format!("{:?}", WidthConstraint::Max(20)), "Max(20)");
        assert_eq!(
            format!(
                "{:?}",
                WidthConstraint::Proportional(Percentage::new(50).unwrap())
            ),
            "Proportional(Percentage(50))"
        );
        assert_eq!(format!("{:?}", WidthConstraint::Wrap(15)), "Wrap(15)");
    }
}
