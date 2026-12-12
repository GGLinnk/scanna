/// A system print queue available for direct submission.
#[derive(Clone, Debug)]
pub struct Printer {
    /// Queue identifier for a print request.
    pub name: String,
    /// Whether the system prefers this queue.
    pub is_default: bool,
}
