//! A windowed probe that presents a solid colour and measures the frame time.
//!
//! This is the 0.0.1 acceptance spike, not a viewer. It answers three questions
//! that the Qt implementation could not:
//!
//! 1. Can the application enumerate the physical devices?
//! 2. Can it request the discrete one explicitly?
//! 3. Can that device present on this compositor?
//!
//! If the answer to any of them is no, the probe reports the failure instead of
//! showing a black window.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::adapter::{self, GpuPreference};
use crate::error::RenderError;

/// Options for the GPU probe.
#[derive(Clone, Debug)]
pub struct ProbeOptions {
    /// Which adapter to ask for.
    pub preference: GpuPreference,
    /// Frames to render before reporting and exiting.
    pub frames: u32,
    /// Window width in logical pixels.
    pub width: u32,
    /// Window height in logical pixels.
    pub height: u32,
}

impl Default for ProbeOptions {
    fn default() -> Self {
        Self {
            preference: GpuPreference::default(),
            frames: 120,
            width: 1280,
            height: 720,
        }
    }
}

/// What the probe measured.
#[derive(Clone, Debug)]
pub struct ProbeReport {
    /// Every enumerated adapter, in enumeration order.
    pub adapters: Vec<String>,
    /// The adapter that was requested and used.
    pub chosen: String,
    /// Surface format.
    pub format: String,
    /// Present mode.
    pub present_mode: String,
    /// Measured frame intervals, in order.
    pub frame_times: Vec<Duration>,
}

impl ProbeReport {
    /// Median frame interval.
    #[must_use]
    pub fn median_frame(&self) -> Duration {
        if self.frame_times.is_empty() {
            return Duration::ZERO;
        }
        let mut sorted = self.frame_times.clone();
        sorted.sort_unstable();
        sorted[sorted.len() / 2]
    }

    /// Frames per second implied by the median interval.
    #[must_use]
    pub fn fps(&self) -> f64 {
        let median = self.median_frame();
        if median.is_zero() {
            return 0.0;
        }
        1.0 / median.as_secs_f64()
    }

    /// Multi-line summary for stdout and the benchmark log.
    #[must_use]
    pub fn summary(&self) -> String {
        let median = self.median_frame();
        format!(
            "adapters: {}\nchosen: {}\nformat: {}\npresent: {}\nframes: {}\nmedian frame: {:.3} ms ({:.1} fps)",
            self.adapters.len(),
            self.chosen,
            self.format,
            self.present_mode,
            self.frame_times.len(),
            median.as_secs_f64() * 1_000.0,
            self.fps(),
        )
    }
}

/// Runs the probe and blocks until the window closes or the frame budget is
/// spent.
///
/// # Errors
///
/// Returns [`RenderError`] when no adapter matches, the window cannot be
/// created, the surface cannot be configured, or the device is refused.
pub fn run_probe(options: ProbeOptions) -> Result<ProbeReport, RenderError> {
    let event_loop = EventLoop::new().map_err(|error| RenderError::EventLoop(error.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = ProbeApp {
        options,
        state: None,
        report: None,
        failure: None,
    };

    event_loop
        .run_app(&mut app)
        .map_err(|error| RenderError::EventLoop(error.to_string()))?;

    if let Some(failure) = app.failure {
        return Err(failure);
    }

    app.report.ok_or_else(|| {
        RenderError::EventLoop("the probe exited before presenting a frame".to_owned())
    })
}

struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    chosen: String,
    adapters: Vec<String>,
    frame_times: Vec<Duration>,
    last_frame: Option<Instant>,
}

struct ProbeApp {
    options: ProbeOptions,
    state: Option<State>,
    report: Option<ProbeReport>,
    failure: Option<RenderError>,
}

impl ProbeApp {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: RenderError) {
        self.failure = Some(error);
        event_loop.exit();
    }

    fn render(&mut self, event_loop: &ActiveEventLoop) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        let now = Instant::now();
        if let Some(previous) = state.last_frame {
            // The first interval includes surface setup, so it is dropped by the
            // one-frame warmup below rather than being recorded.
            if state.frame_times.len() + 1 < self.options.frames as usize {
                state.frame_times.push(now - previous);
            }
        }
        state.last_frame = Some(now);

        let frame = match state.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                state.surface.configure(&state.device, &state.config);
                state.window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                state.window.request_redraw();
                return;
            }
            other => {
                self.fail(
                    event_loop,
                    RenderError::Surface(format!("cannot acquire a frame: {other:?}")),
                );
                return;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let pulse = (state.frame_times.len() % 120) as f32 / 120.0;
        let mut encoder = state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("etcharion-probe"),
            });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.04 + f64::from(pulse) * 0.10,
                            g: 0.05,
                            b: 0.10,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        state.queue.submit(Some(encoder.finish()));
        state.queue.present(frame);

        if state.frame_times.len() + 1 >= self.options.frames as usize {
            let report = ProbeReport {
                adapters: state.adapters.clone(),
                chosen: state.chosen.clone(),
                format: format!("{:?}", state.config.format),
                present_mode: format!("{:?}", state.config.present_mode),
                frame_times: state.frame_times.clone(),
            };
            self.report = Some(report);
            event_loop.exit();
            return;
        }

        state.window.request_redraw();
    }
}

impl ApplicationHandler for ProbeApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title("Etcharion GPU probe")
            .with_inner_size(LogicalSize::new(self.options.width, self.options.height));

        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.fail(event_loop, RenderError::Window(error.to_string()));
                return;
            }
        };

        let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(
            event_loop.owned_display_handle(),
        ));
        descriptor.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(descriptor);

        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                self.fail(event_loop, RenderError::Surface(error.to_string()));
                return;
            }
        };

        let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
        let descriptions = adapters
            .iter()
            .enumerate()
            .map(|(index, adapter)| adapter::describe(index, &adapter.get_info()))
            .collect::<Vec<_>>();

        let index = match adapter::select_index(&adapters, self.options.preference) {
            Ok(index) => index,
            Err(error) => {
                self.fail(event_loop, error);
                return;
            }
        };

        let adapter = &adapters[index];
        let chosen = adapter::describe(index, &adapter.get_info());

        let (device, queue) =
            match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("etcharion-probe"),
                ..Default::default()
            })) {
                Ok(pair) => pair,
                Err(error) => {
                    self.fail(event_loop, RenderError::Device(error.to_string()));
                    return;
                }
            };

        let Some(mut config) =
            surface.get_default_config(adapter, self.options.width, self.options.height)
        else {
            self.fail(
                event_loop,
                RenderError::SurfaceConfig {
                    width: self.options.width,
                    height: self.options.height,
                },
            );
            return;
        };
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        surface.configure(&device, &config);

        self.state = Some(State {
            window,
            surface,
            device,
            queue,
            config,
            chosen,
            adapters: descriptions,
            frame_times: Vec::new(),
            last_frame: None,
        });

        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed
                    && matches!(event.logical_key, Key::Named(NamedKey::Escape))
                {
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(state) = self.state.as_mut()
                    && size.width > 0
                    && size.height > 0
                {
                    state.config.width = size.width;
                    state.config.height = size.height;
                    state.surface.configure(&state.device, &state.config);
                }
            }
            WindowEvent::RedrawRequested => self.render(event_loop),
            _ => {}
        }
    }
}
