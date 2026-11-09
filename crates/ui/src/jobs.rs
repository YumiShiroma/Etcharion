//! Background work: what runs off the render thread and what it sends back.

use std::path::PathBuf;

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

/// A file task that does not need the board snapshot.
#[derive(Debug)]
pub(crate) enum IoResult {
    /// A report was written to `path`.
    ReportSaved {
        /// Where it was meant to go.
        path: PathBuf,
        /// Whether the write succeeded.
        result: Result<(), String>,
    },
    /// A report was sent to the printer.
    ReportPrinted {
        /// How many rows the sheet carried.
        rows: usize,
        /// Whether `lp` accepted it.
        result: Result<(), String>,
    },
    /// A Gerber file was read for the aperture import window.
    Apertures {
        /// The file that was read.
        path: PathBuf,
        /// Its apertures, or why it could not be read.
        result: Result<Vec<etcharion_project::FileAperture>, String>,
    },
    /// The worker stopped without an answer.
    Lost,
}

/// Why a file task did not start.
pub(crate) enum IoStart {
    /// The task is running.
    Started,
    /// Another file task still holds the slot.
    Busy,
    /// The thread could not be created.
    Failed(String),
}

/// The one file task allowed at a time, and how it reports.
///
/// These tasks are short and user-initiated, so one slot is enough; letting
/// them queue behind each other would make a save wait for a print. The slot
/// clears as soon as the answer is read, not when the next frame runs.
#[derive(Debug, Default)]
pub(crate) struct Io {
    rx: Option<crossbeam_channel::Receiver<IoResult>>,
}

impl Io {
    /// Starts `work` on its own thread unless another file task is running.
    pub(crate) fn start(&mut self, work: impl FnOnce() -> IoResult + Send + 'static) -> IoStart {
        if self.rx.is_some() {
            return IoStart::Busy;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        match std::thread::Builder::new()
            .name("io".to_owned())
            .spawn(move || {
                let _ = tx.send(work());
            }) {
            Ok(_) => {
                self.rx = Some(rx);
                IoStart::Started
            }
            Err(error) => IoStart::Failed(error.to_string()),
        }
    }

    /// Takes the answer once the worker has one.
    pub(crate) fn poll(&mut self) -> Option<IoResult> {
        let receiver = self.rx.as_ref()?;
        match receiver.try_recv() {
            Ok(result) => {
                self.rx = None;
                Some(result)
            }
            Err(crossbeam_channel::TryRecvError::Empty) => None,
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.rx = None;
                Some(IoResult::Lost)
            }
        }
    }

    /// Whether a task is still running.
    pub(crate) fn busy(&self) -> bool {
        self.rx.is_some()
    }
}
