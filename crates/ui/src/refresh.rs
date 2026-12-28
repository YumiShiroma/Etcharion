//! The board-derived work that runs off the frame thread.
//!
//! A click that edits the board used to pay for everything derived from it
//! before the frame could end: `Scene::build`, `BoardGpu::new`,
//! `PickIndex::build`, the connectivity extraction and the pin report. On a
//! synthetic 38 060-object board the last two measured 1 230 ms in debug, and
//! the first three 30–200 ms, so the window froze after every edit. Both now go
//! to a worker with an `Arc<Board>` snapshot, exactly as the loader already
//! did, and the answer comes back over `crossbeam-channel` to be installed when
//! it is read.
//!
//! One rule makes a late answer safe to install: a [`Worker`] serves the newest
//! board only. A second request drops the first request's receiver, so a slow
//! answer about the board that just left the screen has nowhere to land, and the
//! superseded worker is asked to stop at its next stage instead of finishing
//! work nobody will see.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use eframe::egui;
use etcharion_model::{Board, LayerColors};
use etcharion_ops::Report;
use etcharion_render::{BoardBuffers, BoardGpu, PickIndex, Scene};

use crate::Shell;
use crate::shared::BoardKey;

/// What the scene worker sends back.
pub(crate) struct Geometry {
    /// The board the build describes.
    pub(crate) key: BoardKey,
    /// The built scene, ready for the paint callback.
    pub(crate) scene: Scene,
    /// The pick index over the same board.
    pub(crate) index: PickIndex,
    /// Objects the board held, for the exit summary.
    pub(crate) objects: usize,
    /// The board's bounds, copied before the pass moves.
    pub(crate) bounds: [f32; 4],
    /// Instances the pass drew, for the exit summary.
    pub(crate) drawn_instances: usize,
    /// Layer colours the scene was built with, so an install that follows a
    /// recolour can tell which layers moved behind its back.
    pub(crate) colours: Vec<LayerColors>,
    /// Handles for the in-place recolour, captured before the pass moves.
    pub(crate) buffers: Option<BoardBuffers>,
    /// The pass itself. `None` only in tests, which have no device.
    pub(crate) gpu: Option<BoardGpu>,
}

/// The connectivity answers and the pin report of one board.
pub(crate) struct Nets {
    /// The board the answers describe.
    pub(crate) key: BoardKey,
    /// Net identifier per `(layer, object)`.
    pub(crate) map: BTreeMap<(usize, usize), u32>,
    /// Objects in each net, indexed by the identifier.
    pub(crate) sizes: Vec<usize>,
    /// The pin report the nets table prints.
    pub(crate) report: Arc<Report>,
    /// Number of nets, for the status line.
    pub(crate) count: usize,
}

/// The one worker slot of a kind, and the board it should be serving.
///
/// A slot takes one request at a time. A newer request replaces the receiver of
/// the older one, so only the newest answer can be read — the rule that keeps an
/// edit made while a build ran from installing stale answers — and sets the
/// older worker's cancel flag so it stops at its next stage.
pub(crate) struct Worker<T> {
    rx: Option<crossbeam_channel::Receiver<Result<T, String>>>,
    /// The board the running worker was asked about.
    latest: Option<BoardKey>,
    /// Stops the running worker when a newer request replaces it.
    cancel: Option<Arc<AtomicBool>>,
    /// When the running request started, for the status line.
    started: Option<Instant>,
}

impl<T> Default for Worker<T> {
    fn default() -> Self {
        Self {
            rx: None,
            latest: None,
            cancel: None,
            started: None,
        }
    }
}

/// Whether a build thread could not be created.
#[derive(Debug)]
pub(crate) struct SpawnFailed(pub(crate) String);

impl<T: Send + 'static> Worker<T> {
    /// Runs `build` on a named thread and reports its answer into the slot.
    ///
    /// The build receives the flag that says a newer board has replaced this
    /// one, so a long pass can stop between its stages. A panic inside the
    /// build becomes a message on the status line instead of a worker that
    /// walked off, the rule the DFM and connect jobs follow.
    pub(crate) fn start(
        &mut self,
        name: &str,
        key: BoardKey,
        build: impl FnOnce(Arc<AtomicBool>) -> Result<T, String> + Send + 'static,
    ) -> Result<(), SpawnFailed> {
        self.abandon();
        let (tx, rx) = crossbeam_channel::bounded(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancel);
        let spawned = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let result =
                    crate::panic_guard::guard("worker", move || build(stop)).unwrap_or_else(Err);
                let _ = tx.send(result);
            });
        match spawned {
            Ok(_) => {
                self.cancel = Some(cancel);
                self.latest = Some(key);
                self.started = Some(Instant::now());
                self.rx = Some(rx);
                Ok(())
            }
            Err(error) => {
                self.rx = None;
                self.latest = None;
                Err(SpawnFailed(error.to_string()))
            }
        }
    }

    /// The board the running worker serves.
    pub(crate) fn latest(&self) -> Option<BoardKey> {
        self.latest
    }

    /// Whether an answer is still expected.
    pub(crate) fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// When the running request started, for the elapsed line.
    pub(crate) fn started(&self) -> Option<Instant> {
        self.started
    }

    /// The flag the running build checks, so a test can see it raised.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn stop_flag(&self) -> Option<Arc<AtomicBool>> {
        self.cancel.clone()
    }

    /// Takes the one answer the worker has, if it has arrived.
    ///
    /// The slot is empty afterwards: one build reports once, so a delivered
    /// answer does not have to be drained on later frames.
    pub(crate) fn poll(&mut self) -> Option<Result<T, String>> {
        let receiver = self.rx.as_ref()?;
        match receiver.try_recv() {
            Ok(reply) => {
                self.rx = None;
                self.started = None;
                Some(reply)
            }
            Err(crossbeam_channel::TryRecvError::Empty) => None,
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.rx = None;
                self.started = None;
                Some(Err("the worker stopped without an answer".to_owned()))
            }
        }
    }

    /// Forgets the running request and stops its worker.
    pub(crate) fn abandon(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.rx = None;
        self.started = None;
    }
}

/// Builds the scene, the pass and the index of a board snapshot.
///
/// This is the whole of what `Shell::rebuild` used to run in the click frame.
pub(crate) fn build_geometry(
    device: &eframe::egui_wgpu::wgpu::Device,
    queue: &eframe::egui_wgpu::wgpu::Queue,
    format: eframe::egui_wgpu::wgpu::TextureFormat,
    board: &Board,
    hidden: &BTreeMap<String, std::collections::BTreeSet<u32>>,
    key: BoardKey,
) -> Geometry {
    let scene = Scene::build_with(board, hidden);
    let gpu = BoardGpu::new(device, queue, format, &scene);
    Geometry {
        key,
        objects: board.object_count(),
        bounds: gpu.bounds(),
        drawn_instances: gpu.drawn_instances(),
        colours: board.layers.iter().map(|layer| layer.colors).collect(),
        buffers: Some(gpu.buffers()),
        index: PickIndex::build(board),
        scene,
        gpu: Some(gpu),
    }
}

impl Shell {
    /// Rebuilds the scene, the pick index and the GPU buffers after an edit.
    ///
    /// Nothing board-derived happens on this thread: the work goes to the
    /// `scene` worker with an `Arc<Board>` snapshot and lands through
    /// [`Self::poll_refresh`]. The layer rows and the selection overlay are
    /// read from the board in front, so they move now; the geometry on screen
    /// keeps the previous revision until the new pass has been built and
    /// uploaded, which costs one frame at most in release and is the whole
    /// point of the change.
    pub(crate) fn rebuild(&mut self) {
        if self.mode == crate::Mode::Stencil {
            self.refresh_stencil_summary();
        }
        self.rebuild_layers();
        self.refresh_overlay();
        let key = self.board.key();
        let board = self.board.snapshot();
        let hidden = self.ui.drill.hidden.clone();
        let device = self.render_state.device.clone();
        let queue = self.render_state.queue.clone();
        let format = self.render_state.target_format;
        let started = self.frame.scene_worker.start("scene", key, move |_| {
            Ok(build_geometry(
                &device, &queue, format, &board, &hidden, key,
            ))
        });
        if let Err(SpawnFailed(message)) = started {
            self.saved = Some(format!("scene: {message}"));
        }
    }

    /// Queues a freshly built pass for the paint callback.
    ///
    /// A full scene supersedes any layer-stack permutation queued for the old
    /// pass, so the queue is cleared in the same step and a stale order can
    /// never be applied to another board.
    pub(crate) fn queue_gpu(&mut self, gpu: BoardGpu) -> bool {
        let queued = self
            .pending_gpu
            .lock()
            .map(|mut pending| {
                *pending = Some(gpu);
                true
            })
            .unwrap_or(false);
        if let Ok(mut pending) = self.pending_layers.lock() {
            *pending = None;
        }
        queued
    }

    /// Applies a pure layer-stack move to the rendered scene without rebuilding.
    ///
    /// A layer's vertex ranges already name their slices of the buffers, so
    /// reordering the ranges changes the draw order without retriangulating a
    /// single pour. The pick index is remapped and the live GPU pass takes the
    /// same permutation; a drag lands on the canvas at once.
    pub(crate) fn layer_moved(&mut self, from: usize, to: usize) {
        self.rebuild_layers();
        self.refresh_overlay();
        let count = self.board.layers.len();
        if from >= count || to >= count || from == to {
            self.rebuild();
            return;
        }
        let mut new_to_old: Vec<usize> = (0..count).collect();
        let moved = new_to_old.remove(from);
        new_to_old.insert(to, moved);
        let mut old_to_new = vec![0u32; count];
        for (new_index, &old_index) in new_to_old.iter().enumerate() {
            old_to_new[old_index] = new_index as u32;
        }
        if !self.scene.reorder_layers(&new_to_old) {
            self.rebuild();
            return;
        }
        self.index.remap_layers(&old_to_new);
        if let Some(buffers) = &mut self.buffers {
            buffers.reorder_layers(&new_to_old);
        }
        if let Ok(mut pending) = self.pending_layers.lock() {
            // Compose with a move queued since the last frame: the callback
            // still holds the order before the first one.
            let next = match pending.as_ref() {
                Some(existing) => new_to_old.iter().map(|&old| existing[old]).collect(),
                None => new_to_old,
            };
            *pending = Some(next);
        }
        self.label_cache.clear();
    }

    /// Asks the worker for the connectivity and the pin report of the board.
    ///
    /// The operator starts this with Extract nets in DFM, and nothing else does:
    /// a load, a document switch, an edit and a panel build only forget the
    /// answers of the board that moved. A request already in flight for this
    /// board is left alone, and a board whose answers are in place asks for
    /// nothing.
    pub(crate) fn refresh_nets(&mut self) {
        self.net_cache.forget(&self.board);
        self.net_report.forget(&self.board);
        if self.net_cache.covers(&self.board) {
            return;
        }
        let key = self.board.key();
        if self.frame.nets_worker.busy() && self.frame.nets_worker.latest() == Some(key) {
            return;
        }
        let board = self.board.snapshot();
        let started = self
            .frame
            .nets_worker
            .start("netlist", key, move |stop| build_nets(&board, key, &stop));
        if let Err(SpawnFailed(message)) = started {
            self.saved = Some(format!("nets: {message}"));
        }
    }

    /// Installs whatever the two workers finished, and keeps the frame asking
    /// while one is still running.
    pub(crate) fn poll_refresh(&mut self, ctx: &egui::Context) {
        if let Some(reply) = self.frame.scene_worker.poll() {
            match reply {
                Ok(geometry) => self.install_geometry(geometry),
                Err(message) => self.saved = Some(format!("scene: {message}")),
            }
        }
        let nets_key = self.frame.nets_worker.latest();
        if let Some(reply) = self.frame.nets_worker.poll() {
            match reply {
                Ok(nets) => self.install_nets(nets),
                Err(message) => {
                    // A board whose extraction failed says so and is not asked
                    // again: the previous answers described a board that is no
                    // longer in front.
                    if let Some(key) = nets_key {
                        self.net_cache.fail(key);
                        self.net_report.fail(key);
                    }
                    self.saved = Some(format!("nets: {message}"));
                }
            }
        }
        if self.frame.scene_worker.busy() || self.frame.nets_worker.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Takes a built scene, pass and index, and shows them from this frame.
    fn install_geometry(&mut self, geometry: Geometry) {
        if geometry.key.identity() != self.board.identity() {
            // A load or a document switch replaced the board while the worker
            // ran; the scene belongs to the one that left the screen and must
            // not be installed over its successor.
            return;
        }
        let Geometry {
            scene,
            index,
            objects,
            bounds,
            drawn_instances,
            colours,
            buffers,
            gpu,
            ..
        } = geometry;
        self.frame.bounds = bounds;
        self.frame.objects = objects;
        self.frame.drawn_instances = drawn_instances;
        self.scene = scene;
        self.index = index;
        if let Some(buffers) = buffers {
            self.buffers = Some(buffers);
        }
        if let Some(gpu) = gpu {
            self.queue_gpu(gpu);
        }
        // A colour picked while the build ran is not in the snapshot the worker
        // read, and a colour change does not move the revision, so the scene
        // that just arrived would repaint the old hue. The build reports the
        // colours it used; the layers that moved since are rewritten here.
        for (layer, built) in colours.iter().enumerate() {
            if self.board.layers.get(layer).map(|layer| layer.colors) != Some(*built) {
                self.recolour(layer);
            }
        }
        self.refresh_overlay();
    }

    /// Drops answers whose board has moved or left the screen.
    ///
    /// Nothing rebuilds them in the background; the filter then allows every
    /// net until the operator runs Extract nets again.
    pub(crate) fn forget_stale_nets(&mut self) {
        self.net_cache.forget(&self.board);
        self.net_report.forget(&self.board);
        if !self.net_cache.covers(&self.board) {
            self.nets = None;
        }
    }

    /// Keeps the connectivity, the pin report and the count of a finished pass.
    ///
    /// An answer built for a board that moved while the worker ran is dropped:
    /// the next Extract nets reads the new revision, and a net from the old one
    /// is never offered to the filter.
    fn install_nets(&mut self, nets: Nets) {
        if nets.key != self.board.key() {
            return;
        }
        let objects = nets.map.len();
        self.net_cache.install(nets.key, nets.map, nets.sizes);
        self.net_report.install(nets.key, (*nets.report).clone());
        self.nets = Some(nets.count);
        self.saved = Some(format!("{} nets · {objects} objects", nets.count));
    }

    /// What the status bar says while a build is in flight.
    ///
    /// The line is read every frame rather than written once, so the elapsed
    /// seconds are honest and the line disappears when the answer lands.
    pub(crate) fn refresh_status(&self) -> Option<String> {
        let started = self
            .frame
            .scene_worker
            .started()
            .or_else(|| self.frame.nets_worker.started())?;
        let what = if self.frame.scene_worker.busy() && self.frame.nets_worker.busy() {
            self.localizer.tr("status-rebuilding")
        } else if self.frame.scene_worker.busy() {
            self.localizer.tr("status-rebuilding-scene")
        } else {
            self.localizer.tr("status-rebuilding-nets")
        };
        Some(format!("{what} {:.1} s", started.elapsed().as_secs_f32()))
    }
}

/// Extracts connectivity and builds the pin report of a board snapshot.
pub(crate) fn build_nets(board: &Board, key: BoardKey, stop: &AtomicBool) -> Result<Nets, String> {
    let netlist = etcharion_netlist::extract(board);
    if stop.load(Ordering::Relaxed) {
        return Err("superseded".to_owned());
    }
    let mut sizes = vec![0; netlist.nets.len()];
    for net in &netlist.nets {
        let index = net.id as usize;
        if index >= sizes.len() {
            sizes.resize(index + 1, 0);
        }
        sizes[index] = net.objects.len();
    }
    Ok(Nets {
        key,
        map: netlist.net_map(),
        sizes,
        report: Arc::new(etcharion_ops::netlist_report(board)),
        count: netlist.nets.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::SharedBoard;
    use etcharion_model::{Layer, LayerKind, LayerSide};

    fn board_key(layers: usize) -> BoardKey {
        let mut board = Board::new();
        for index in 0..layers {
            board.push(Layer::new(
                format!("F{index}.Cu"),
                LayerKind::Copper,
                LayerSide::Top,
            ));
        }
        SharedBoard::new(board).key()
    }

    fn wait<T: Send + 'static>(worker: &mut Worker<T>) -> Option<Result<T, String>> {
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        let mut answer = None;
        while answer.is_none() && Instant::now() < deadline {
            answer = worker.poll();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        answer
    }

    /// An edit does not wait for the build it starts.
    ///
    /// The stub worker sleeps far past a frame; the call that starts it has to
    /// return inside the frame budget regardless, because that call is what the
    /// click handler runs.
    #[test]
    fn starting_a_build_returns_within_a_frame() {
        let mut worker: Worker<u32> = Worker::default();
        let started = Instant::now();
        worker
            .start("stub", board_key(1), |_| {
                std::thread::sleep(std::time::Duration::from_millis(120));
                Ok(7)
            })
            .expect("the stub thread starts");
        let call = started.elapsed().as_secs_f64() * 1e3;
        assert!(
            call < 16.7,
            "the request took {call:.3} ms, a frame is 16.7"
        );
        assert!(worker.busy(), "the answer is still expected");
        assert_eq!(wait(&mut worker), Some(Ok(7)));
        assert!(!worker.busy(), "one build reports once");
    }

    /// Two edits in a row install the last one only.
    #[test]
    fn a_newer_request_supersedes_an_older_answer() {
        let mut worker: Worker<u32> = Worker::default();
        let first = board_key(1);
        let second = board_key(2);
        worker
            .start("first", first, |_| {
                std::thread::sleep(std::time::Duration::from_millis(60));
                Ok(1)
            })
            .expect("the first thread starts");
        // Hold the flag the first build sees, the way a long nets pass reads it.
        let first_stop = worker.stop_flag().expect("a build is running");
        worker
            .start("second", second, |_| Ok(2))
            .expect("the second thread starts");
        assert_eq!(worker.latest(), Some(second));
        assert!(
            first_stop.load(Ordering::Relaxed),
            "the superseded worker is told to stop"
        );
        assert_eq!(wait(&mut worker), Some(Ok(2)), "only the newer board lands");
    }

    /// A newer call for one board is the one that answers.
    #[test]
    fn a_second_request_for_one_board_serves_the_newest_call() {
        let mut worker: Worker<u32> = Worker::default();
        let key = board_key(1);
        worker
            .start("once", key, |_| {
                std::thread::sleep(std::time::Duration::from_millis(40));
                Ok(9)
            })
            .expect("the thread starts");
        let again = worker.start("twice", key, |_| Ok(10));
        assert!(again.is_ok(), "a same-board request starts a new build");
        assert_eq!(
            wait(&mut worker),
            Some(Ok(10)),
            "the newest call is the one served"
        );
    }

    /// A build that fails reports the reason instead of leaving a busy slot.
    #[test]
    fn a_failed_build_is_reported_and_empties_the_slot() {
        let mut worker: Worker<u32> = Worker::default();
        worker
            .start("fails", board_key(1), |_| Err("no copper".to_owned()))
            .expect("the thread starts");
        assert_eq!(wait(&mut worker), Some(Err("no copper".to_owned())));
        assert!(!worker.busy());
    }

    /// A panicked build is a message, not a dead window.
    #[test]
    fn a_panicking_build_reports_the_panic() {
        let mut worker: Worker<u32> = Worker::default();
        worker
            .start("panics", board_key(1), |_| panic!("the rule walked off"))
            .expect("the thread starts");
        let answer = wait(&mut worker).expect("an answer arrives");
        let message = answer.expect_err("a panic is a failure");
        assert!(message.contains("the rule walked off"), "{message}");
    }

    /// A board shaped like the 0.0.772 fixture: 11 layers, 38 060 objects.
    fn synthetic_board() -> Board {
        let mut board = Board::new();
        let per_layer = 3_460;
        for layer_index in 0..11 {
            let mut layer =
                Layer::new(format!("L{layer_index}"), LayerKind::Copper, LayerSide::Top);
            layer.apertures.insert(
                10,
                etcharion_model::Aperture {
                    code: 10,
                    shape: etcharion_model::ApertureShape::Circle {
                        diameter: etcharion_model::Nm::new(200_000),
                    },
                },
            );
            for object in 0..per_layer {
                let x = etcharion_model::Nm::new(i64::from(object) * 10_000);
                let y = etcharion_model::Nm::new(i64::from(layer_index) * 100_000);
                layer.add_object(
                    etcharion_model::ObjectKind::Trace,
                    10,
                    etcharion_model::Nm::new(150_000),
                    &[
                        etcharion_model::Point::new(x, y),
                        etcharion_model::Point::new(etcharion_model::Nm::new(x.get() + 5_000), y),
                    ],
                    &[],
                );
            }
            board.push(layer);
        }
        board
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.832.
    ///
    /// The whole of the old edit path on this thread — connectivity, pin
    /// report, scene and pick index — against the same work sent to a worker.
    /// The pass upload needs a device and is not measured here; the number is a
    /// lower bound for the old path.
    #[test]
    #[ignore]
    fn an_edit_measures_the_synchronous_refresh_against_the_worker() {
        let board = synthetic_board();
        let shared = SharedBoard::new(board);
        let key = shared.key();
        let objects = shared.object_count();
        let mut before = Vec::new();
        for _ in 0..3 {
            let start = Instant::now();
            let netlist = etcharion_netlist::extract(&shared);
            let map = netlist.net_map();
            let report = etcharion_ops::netlist_report(&shared);
            let scene = Scene::build(&shared);
            let index = PickIndex::build(&shared);
            std::hint::black_box((&map, &report, &scene, &index));
            before.push(start.elapsed().as_secs_f64() * 1e3);
        }
        before.sort_by(f64::total_cmp);

        let mut after = Vec::new();
        for _ in 0..3 {
            let mut worker: Worker<u32> = Worker::default();
            let snapshot = shared.snapshot();
            let start = Instant::now();
            worker
                .start("measure", key, move |_| {
                    let netlist = etcharion_netlist::extract(&snapshot);
                    let map = netlist.net_map();
                    let report = etcharion_ops::netlist_report(&snapshot);
                    let scene = Scene::build(&snapshot);
                    let index = PickIndex::build(&snapshot);
                    std::hint::black_box((&map, &report, &scene, &index, objects));
                    Ok(1)
                })
                .expect("the worker starts");
            after.push(start.elapsed().as_secs_f64() * 1e3);
            assert_eq!(wait(&mut worker), Some(Ok(1)));
        }
        after.sort_by(f64::total_cmp);
        println!(
            "{objects} objects: edit path on the frame {:.3} ms -> worker request {:.3} ms",
            before[1], after[1]
        );
    }

    /// The nets pass abandons a superseded board instead of finishing it.
    #[test]
    fn a_superseded_nets_pass_stops_before_the_report() {
        let board = Board::new();
        let key = SharedBoard::new(Board::new()).key();
        let stop = AtomicBool::new(true);
        let answer = build_nets(&board, key, &stop);
        assert_eq!(answer.err().as_deref(), Some("superseded"));
    }
}
