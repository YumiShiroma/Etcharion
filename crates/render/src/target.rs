//! The offscreen canvas: a multisampled target, its resolve and the blit.
//!
//! The board is drawn by a wgpu pass inside an egui paint callback. A
//! multisampled attachment cannot be sampled, so the pass renders into a
//! multisampled texture with a single-sample resolve target, and the callback
//! paints the resolved texture over its rectangle with a full-screen triangle.
//!
//! The same target carries the render scale: its size is the canvas in physical
//! pixels multiplied by the preference, and the camera handed to the board pass
//! is scaled by the factor the size actually reached. A texture that the
//! adapter cannot create falls back to the highest sample count it offers, and
//! then to a single sample; the picture is blurrier, never missing.

const BLIT_SHADER: &str = include_str!("../shaders/blit.wgsl");

/// Highest sample count the preferences offer.
pub const MAX_SAMPLES: u32 = 4;
/// Candidate sample counts, best first.
const SAMPLE_LADDER: [u32; 3] = [MAX_SAMPLES, 2, 1];
/// Smallest render scale; below native is a blur, not a quality choice.
pub const MIN_RENDER_SCALE: f32 = 1.0;
/// Largest render scale the preferences offer.
pub const MAX_RENDER_SCALE: f32 = 2.0;

/// The sample counts a format offers on the chosen adapter.
///
/// A format may support four samples but not two, so the exact set matters:
/// the highest count alone cannot say whether the one below it exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SampleSupport {
    /// Bit 0 is one sample, bit 1 two and bit 2 four.
    mask: u8,
}

impl SampleSupport {
    /// A single sample only: the safe value before an adapter is queried.
    #[must_use]
    pub const fn single() -> Self {
        Self { mask: 1 }
    }

    /// Reads the counts an adapter reports, ignoring anything above four.
    #[must_use]
    pub fn from_counts(counts: &[u32]) -> Self {
        let mut mask = 0;
        for count in counts {
            mask |= match count {
                1 => 0b001,
                2 => 0b010,
                4 => 0b100,
                _ => 0,
            };
        }
        Self {
            mask: if mask == 0 { 1 } else { mask },
        }
    }

    /// Whether a count is offered.
    #[must_use]
    pub fn supports(self, count: u32) -> bool {
        let bit = match count {
            1 => 0b001,
            2 => 0b010,
            4 => 0b100,
            _ => 0,
        };
        bit != 0 && self.mask & bit != 0
    }
}

/// The highest sample count at or below `wanted` that `supported` allows.
///
/// Zero is "off" and asks for a single sample. An unsupported request falls
/// back down the ladder instead of failing texture creation.
#[must_use]
pub fn choose_samples(wanted: u32, supported: SampleSupport) -> u32 {
    let wanted = wanted.clamp(1, MAX_SAMPLES);
    SAMPLE_LADDER
        .into_iter()
        .find(|count| *count <= wanted && supported.supports(*count))
        .unwrap_or(1)
}

/// The offscreen size for a screen rectangle and a scale, within `max_dim`.
///
/// Both axes keep the same factor so the picture is never stretched; a factor
/// that would exceed the adapter's texture limit is reduced for both.
#[must_use]
pub fn target_size(screen: [f32; 2], scale: f32, max_dim: u32) -> [u32; 2] {
    let screen = [screen[0].max(1.0), screen[1].max(1.0)];
    let limit = max_dim.max(1) as f32;
    let max_factor = (limit / screen[0]).min(limit / screen[1]);
    let factor = scale
        .clamp(MIN_RENDER_SCALE, MAX_RENDER_SCALE)
        .min(max_factor);
    [
        (screen[0] * factor).round().clamp(1.0, limit) as u32,
        (screen[1] * factor).round().clamp(1.0, limit) as u32,
    ]
}

/// The factor a target of `size` reached relative to `screen`.
#[must_use]
pub fn achieved_scale(size: [u32; 2], screen: [f32; 2]) -> f32 {
    (size[0] as f32 / screen[0].max(1.0))
        .min(size[1] as f32 / screen[1].max(1.0))
        .max(0.001)
}

/// The sample count and resolved colour of the offscreen canvas.
pub struct CanvasTarget {
    format: wgpu::TextureFormat,
    size: [u32; 2],
    samples: u32,
    /// The canvas in screen pixels, kept so [`Self::scale`] can report the
    /// factor the target actually reached after clamping.
    screen: [f32; 2],
    resolved: Option<wgpu::Texture>,
    resolved_view: Option<wgpu::TextureView>,
    multisampled: Option<Multisampled>,
    bind_group: Option<wgpu::BindGroup>,
    blitter: Blitter,
}

/// The multisampled attachment and the view the board pass draws into.
struct Multisampled {
    /// Kept so the view's texture outlives every frame that samples it.
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// The pipeline that paints the resolved texture over the callback rectangle.
struct Blitter {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl CanvasTarget {
    /// Builds an empty target for `format`; [`Self::fit`] creates the textures.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            size: [1, 1],
            samples: 1,
            screen: [1.0, 1.0],
            resolved: None,
            resolved_view: None,
            multisampled: None,
            bind_group: None,
            blitter: Blitter::new(device, format),
        }
    }

    /// Resizes, resamples or keeps the target for this canvas.
    ///
    /// `screen` is the callback rectangle in physical pixels, `render_scale`
    /// the preference, `wanted` the chosen sample count and `supported` the
    /// counts the adapter reports for the format.
    pub fn fit(
        &mut self,
        device: &wgpu::Device,
        screen: [f32; 2],
        render_scale: f32,
        wanted: u32,
        supported: SampleSupport,
    ) {
        self.screen = [screen[0].max(1.0), screen[1].max(1.0)];
        let size = target_size(
            self.screen,
            render_scale,
            device.limits().max_texture_dimension_2d,
        );
        let samples = choose_samples(wanted, supported);
        if self.resolved.is_some() && size == self.size && samples == self.samples {
            return;
        }
        self.size = size;
        self.samples = samples;
        self.build(device);
    }

    /// The target's size in physical pixels.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The factor the target reached relative to the screen rectangle.
    ///
    /// Clamping to the adapter limit and rounding can make it differ from the
    /// preference; the board camera uses this number, so the picture keeps the
    /// same view whatever the target became.
    #[must_use]
    pub fn scale(&self) -> f32 {
        achieved_scale(self.size, self.screen)
    }

    /// The sample count in force.
    #[must_use]
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// The attachment for the board pass and its resolve target.
    ///
    /// A single-sample target stores straight into the texture that is sampled
    /// later; a multisampled one draws into its own texture and resolves into
    /// that same texture.
    #[must_use]
    pub fn attachment(&self) -> Option<(&wgpu::TextureView, Option<&wgpu::TextureView>)> {
        let resolved = self.resolved_view.as_ref()?;
        match self.multisampled.as_ref() {
            Some(multisampled) => Some((&multisampled.view, Some(resolved))),
            None => Some((resolved, None)),
        }
    }

    /// Paints the resolved texture over the current viewport.
    pub fn blit(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(bind_group) = self.bind_group.as_ref() else {
            return;
        };
        pass.set_pipeline(&self.blitter.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn build(&mut self, device: &wgpu::Device) {
        let resolved = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("canvas-resolve"),
            size: extent(self.size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let resolved_view = resolved.create_view(&wgpu::TextureViewDescriptor::default());
        self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("canvas-blit"),
            layout: &self.blitter.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&resolved_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.blitter.sampler),
                },
            ],
        }));
        self.multisampled = (self.samples > 1).then(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("canvas-msaa"),
                size: extent(self.size),
                mip_level_count: 1,
                sample_count: self.samples,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            Multisampled {
                _texture: texture,
                view,
            }
        });
        self.resolved = Some(resolved);
        self.resolved_view = Some(resolved_view);
    }
}

impl Blitter {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("canvas-blit"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("canvas-blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("canvas-blit"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("canvas-blit"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("canvas-blit"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
        }
    }
}

fn extent(size: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_supported_request_keeps_its_sample_count() {
        let all = SampleSupport::from_counts(&[1, 2, 4]);
        assert_eq!(choose_samples(4, all), 4);
        assert_eq!(choose_samples(2, all), 2);
        assert_eq!(choose_samples(0, all), 1);
    }

    #[test]
    fn an_unsupported_request_falls_back_down_the_ladder() {
        // Four is offered but two is not: the exact set, not the highest count.
        let four = SampleSupport::from_counts(&[1, 4]);
        assert_eq!(choose_samples(4, four), 4);
        assert_eq!(choose_samples(2, four), 1);
        assert_eq!(choose_samples(4, SampleSupport::from_counts(&[1, 2])), 2);
        assert_eq!(choose_samples(4, SampleSupport::single()), 1);
    }

    #[test]
    fn the_target_size_is_the_screen_times_the_scale() {
        assert_eq!(target_size([800.0, 600.0], 1.0, 8192), [800, 600]);
        assert_eq!(target_size([800.0, 600.0], 2.0, 8192), [1600, 1200]);
        assert_eq!(target_size([800.0, 600.0], 1.5, 8192), [1200, 900]);
    }

    #[test]
    fn a_target_above_the_adapter_limit_keeps_its_aspect() {
        let size = target_size([800.0, 600.0], 2.0, 1000);
        assert_eq!(size, [1000, 750]);
    }

    #[test]
    fn the_effective_scale_follows_the_size_not_the_request() {
        let size = target_size([800.0, 600.0], 2.0, 1000);
        // The requested factor was 2.0; the adapter stopped it at 1.25.
        assert!((achieved_scale(size, [800.0, 600.0]) - 1.25).abs() < 1e-3);
    }
}
