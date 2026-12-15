//! Filename syntax can be checked before the user chooses the destination folder.

use super::defaults::MAX_COUNTER_WIDTH;

/// The first issue in a relative [filename template](crate::OutputPlan::template).
///
/// Component numbers start at one and include the filename itself.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TemplateError {
    /// The entire template is empty.
    #[error("Enter a filename such as Scan {{counter}}.")]
    Empty,
    /// A separator left a folder or filename empty.
    #[error("Enter a name in part {part}. Use / only between names.")]
    MissingName {
        /// One-based path component.
        part: usize,
    },
    /// A name consists entirely of spaces and dots.
    #[error("Give part {part} a name with more than dots and spaces.")]
    DotsOrSpaces {
        /// One-based path component.
        part: usize,
    },
    /// A literal character is unsafe in a portable filename.
    #[error("Remove {character:?} from part {part}. Use / between folders.")]
    Character {
        /// One-based path component.
        part: usize,
        /// Character from the template before expansion.
        character: char,
    },
    /// A closing brace has no matching opening brace.
    #[error("Remove the extra closing brace or add an opening brace before the field.")]
    UnexpectedClose,
    /// A field extends to the end of the filename.
    #[error("Close the filename field with a right brace.")]
    MissingClose,
    /// A folder separator occurs inside a field.
    #[error("Keep / outside the braces. Use a dash between date parts.")]
    SeparatorInField,
    /// An opening brace occurs inside another field.
    #[error("Close each field before starting the next one.")]
    NestedField,
    /// Empty braces do not identify a field.
    #[error("Name the field inside the braces, for example {{group}}.")]
    EmptyField,
    /// The field name or its modifier is unknown.
    #[error("Unknown filename field {{{field}}}. Use a listed field such as {{group}}.")]
    UnknownField {
        /// Contents of the braces.
        field: String,
    },
    /// The counter width could not be read as an unsigned integer.
    #[error("Use a whole number for the counter width, for example {{counter:03}}.")]
    CounterNumber(#[source] std::num::ParseIntError),
    /// The requested number of digits falls outside the supported range.
    #[error("Use 1 to {MAX_COUNTER_WIDTH} digits for the counter.")]
    CounterWidth {
        /// Requested minimum number of digits.
        width: usize,
    },
    /// A custom date or time format contains no directives.
    #[error("Include a % directive in the format for {{{field}}}.")]
    MissingDirective {
        /// Date or time field without its format.
        field: String,
    },
    /// The date or time format could not be parsed.
    #[error("Check the % directives in {{{field}}}.")]
    DateSyntax {
        /// Field including the requested format.
        field: String,
        /// Cause reported by the date format parser.
        #[source]
        source: time::error::InvalidFormatDescription,
    },
    /// A valid format cannot represent the date or time.
    #[error("Choose another date format for {{{field}}}.")]
    DateValue {
        /// Field including the requested format.
        field: String,
        /// Cause reported by the date formatter.
        #[source]
        source: time::error::Format,
    },
}
