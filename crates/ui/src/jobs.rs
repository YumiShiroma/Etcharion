//! Background work: what runs off the render thread and what it sends back.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Progress of a job that can be cancelled.
///
/// The total is zero for work whose size is unknown; the card then shows a
/// spinner and the elapsed time instead of a bar. Cancellation is cooperative:
/// the worker checks it between units and stops on its own.
#[derive(Debug, Default)]
pub struct Progress {
    total: AtomicUsize,
    done: AtomicUsize,
    cancelled: AtomicBool,
}

impl Progress {
    /// Starts a job of `total` units; zero means "size unknown".
    #[must_use]
    pub fn new(total: usize) -> Self {
        Self {
            total: AtomicUsize::new(total),
            done: AtomicUsize::new(0),
            cancelled: AtomicBool::new(false),
        }
    }

    /// Units the job said it has, or zero when it cannot say.
    #[must_use]
    pub fn total(&self) -> usize {
        self.total.load(Ordering::Relaxed)
    }

    /// Units finished so far.
    #[must_use]
    pub fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }

    /// Marks one unit finished.
    pub fn advance(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    /// Whether the user asked the job to stop.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Asks the job to stop at its next unit.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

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
    /// The worker panicked; the sentence names the job and the payload.
    Crashed(String),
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
                let result = crate::panic_guard::guard("io", work);
                let _ = tx.send(match result {
                    Ok(answer) => answer,
                    Err(error) => IoResult::Crashed(error),
                });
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
