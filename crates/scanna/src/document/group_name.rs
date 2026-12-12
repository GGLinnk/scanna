/// A nonempty, case-sensitive group name borrowed from a document or draft.
///
/// # Examples
///
/// ```
/// use scanna::GroupName;
///
/// let name = GroupName::new("  April receipts  ").unwrap();
/// assert_eq!(name.as_str(), "April receipts");
/// assert_ne!(Some(name), GroupName::new("April Receipts"));
/// assert_eq!(GroupName::new("   "), None);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct GroupName<'a>(&'a str);

impl<'a> GroupName<'a> {
    /// Trims surrounding whitespace and returns no group for a blank name.
    pub fn new(name: &'a str) -> Option<Self> {
        let name = name.trim();
        (!name.is_empty()).then_some(Self(name))
    }

    /// Returns the original spelling without surrounding whitespace.
    pub fn as_str(self) -> &'a str {
        self.0
    }
}
