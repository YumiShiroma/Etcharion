//! Background work: what runs off the render thread and what it sends back.

/// Long work that runs off the render thread.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum JobKind {
    /// Design-rule checks.
    Dfm,
    /// Connectivity extraction.
    Nets,
}

/// What a worker sends back.
pub(crate) enum JobResult {
    /// A finished DFM report.
    Dfm(etcharion_dfm::Report),
    /// A net count and how many objects joined it.
    Nets {
        /// Number of nets.
        count: usize,
        /// Objects connected to at least one net.
        objects: usize,
    },
    /// The job could not start or finish.
    Failed(String),
}
