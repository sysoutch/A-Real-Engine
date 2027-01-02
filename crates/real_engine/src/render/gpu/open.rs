//! Opens a graphics card and makes a renderer.

use super::*;

pub(super) const SAMPLES: u32 = 4;
/// So many cameras in one picture can show the lights of a flat game.
pub(super) const LIT_VIEWS: usize = 4;

pub(super) async fn open_instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut options = wgpu::InstanceDescriptor::new_without_display_handle().with_env();
    options.backends &= backends;
    wgpu::util::new_instance_with_webgpu_detection(options).await
}

pub(super) async fn find_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|error| error.to_string())
}

/// Looks for a graphics card without OpenGL first, and with it only if there is
/// no other way to a real one. Every instance with OpenGL has a thread and a
/// context of its own, used or not. When one renderer is closed while another
/// opens, NVIDIA's OpenGL driver on Windows can lock up: the ending thread
/// waits for the driver, and the driver for the ending thread.
/// Vulkan goes first and alone: asking for Direct3D too starts its driver as well,
/// even if nothing uses it, and the one of NVIDIA was seen to crash when many
/// renderers open and close at once.
pub(super) async fn find_adapter_without_window() -> Result<wgpu::Adapter, String> {
    for backends in [wgpu::Backends::VULKAN, wgpu::Backends::PRIMARY] {
        let adapter = find_adapter(&open_instance(backends).await, None).await;
        if let Ok(adapter) = adapter {
            if adapter.get_info().device_type != wgpu::DeviceType::Cpu {
                return Ok(adapter);
            }
        }
    }
    find_adapter(&open_instance(wgpu::Backends::all()).await, None).await
}

/// A card that is open, and whether it is gone.
pub(super) struct Opened {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) lost: Arc<AtomicBool>,
}

pub(super) async fn open_device(
    adapter: &wgpu::Adapter,
    for_window: bool,
) -> Result<Opened, String> {
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("engine"),
            // Asking only for WebGL2 limits means that anything working on
            // desktop also works on the web and on phones.
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            // Every card reads other compressed images, and some none.
            required_features: adapter.features() & Family::features(),
            ..Default::default()
        })
        .await
        .map_err(|error| error.to_string())?;
    log::info!("graphics: {:?}", adapter.get_info());
    let lost = Arc::new(AtomicBool::new(false));
    let gone = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        gone.store(true, Ordering::Relaxed);
        // Closing the program ends it too.
        if reason != wgpu::DeviceLostReason::Destroyed {
            log::error!("the graphics card is gone: {message}");
            #[cfg(not(target_arch = "wasm32"))]
            if for_window {
                crate::starting::lost(&message);
            }
        }
    });
    #[cfg(target_arch = "wasm32")]
    let _ = for_window;
    // With WebGPU, the browser writes mistakes into its console.
    if adapter.get_info().backend != wgpu::Backend::BrowserWebGpu {
        let gone = lost.clone();
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            // Nothing can be made on a card that is gone, and what is drawn with
            // it does not matter any more.
            if gone.load(Ordering::Relaxed) {
                return;
            }
            // WebGL goes away without a word, so this may only be the first sign.
            match cfg!(target_arch = "wasm32") {
                true => log::error!("wgpu error: {error}"),
                false => panic!("wgpu error: {error}\n"),
            }
        }));
    }
    Ok(Opened {
        device,
        queue,
        lost,
    })
}

/// Tries out what happens without a graphics card: with a number in
/// `REAL_GRAPHICS_LOSE`, it goes away each time after so many pictures.
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
pub(super) fn lose_on_wish(renderer: &Renderer) {
    use std::sync::atomic::AtomicU32;
    static EVERY: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    static DRAWN: AtomicU32 = AtomicU32::new(1);
    let every = EVERY.get_or_init(|| std::env::var("REAL_GRAPHICS_LOSE").ok()?.parse().ok());
    let drawn = DRAWN.fetch_add(1, Ordering::Relaxed);
    if every.is_some_and(|every| every > 0 && drawn.is_multiple_of(every)) {
        log::error!("the graphics card is gone, as wished");
        renderer.lose();
    }
}

/// How many images WebGL2 can read in one program, corners and pixels together.
const WEBGL_IMAGES: usize = 16;

/// What the shaders read, group by group.
pub(super) struct Layouts {
    pub(super) globals: wgpu::BindGroupLayout,
    pub(super) shadow: wgpu::BindGroupLayout,
    pub(super) still: wgpu::BindGroupLayout,
    /// For passes that only read the scene depth.
    pub(super) scene_depth: wgpu::BindGroupLayout,
    pub(super) screen: wgpu::BindGroupLayout,
    pub(super) material: wgpu::BindGroupLayout,
    /// A material with its own shader file.
    pub(super) own: wgpu::BindGroupLayout,
}

impl Layouts {
    fn new(device: &wgpu::Device) -> Self {
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layers = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            ..texture(binding, sample_type)
        };
        let sampler = |binding, kind| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(kind),
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let bones = wgpu::BindGroupLayoutEntry {
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ..texture(3, wgpu::TextureSampleType::Float { filterable: false })
        };
        let of_frame = [
            uniform(0),
            layers(1, wgpu::TextureSampleType::Depth),
            sampler(2, wgpu::SamplerBindingType::Comparison),
            bones,
            texture(4, wgpu::TextureSampleType::Float { filterable: false }),
            texture(5, wgpu::TextureSampleType::Float { filterable: true }),
            sampler(6, wgpu::SamplerBindingType::Filtering),
            sampler(7, wgpu::SamplerBindingType::NonFiltering),
            texture(8, wgpu::TextureSampleType::Float { filterable: true }),
            texture(9, wgpu::TextureSampleType::Float { filterable: true }),
            texture(10, wgpu::TextureSampleType::Float { filterable: false }),
            texture(12, wgpu::TextureSampleType::Float { filterable: true }),
            sampler(13, wgpu::SamplerBindingType::Filtering),
            texture(14, wgpu::TextureSampleType::Float { filterable: false }),
            uniform(16),
            wgpu::BindGroupLayoutEntry {
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                ..texture(17, wgpu::TextureSampleType::Float { filterable: true })
            },
        ];
        let globals = layout("globals", &of_frame);
        // For passes that only read the scene depth.
        let scene_depth = layout(
            "scene depth",
            &[
                uniform(0),
                bones,
                texture(4, wgpu::TextureSampleType::Float { filterable: false }),
                sampler(7, wgpu::SamplerBindingType::NonFiltering),
            ],
        );
        let shadow = layout("shadow globals", &[uniform(0), bones]);
        let still = layout(
            "still shadows",
            &[
                uniform(0),
                sampler(7, wgpu::SamplerBindingType::NonFiltering),
                layers(15, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        );
        let screen = layout("screen", &[uniform(0)]);
        let picture =
            |binding| texture(binding, wgpu::TextureSampleType::Float { filterable: true });
        let of_material = [
            uniform(0),
            picture(1),
            sampler(2, wgpu::SamplerBindingType::Filtering),
            picture(3),
            picture(4),
            picture(5),
            picture(6),
        ];
        let material = layout("material", &of_material);
        // With a shader file there is one more image and the values.
        let mut of_own = of_material.to_vec();
        of_own.extend([picture(7), uniform(9)]);
        let own = layout("material with its own shader", &of_own);
        // Browsers with WebGL stop the game at one more.
        let is_image = |entry: &&wgpu::BindGroupLayoutEntry| {
            matches!(entry.ty, wgpu::BindingType::Texture { .. })
        };
        let images = of_frame.iter().chain(&of_own).filter(is_image).count();
        assert!(images <= WEBGL_IMAGES, "{images} images in one program");
        Self {
            globals,
            shadow,
            still,
            scene_depth,
            screen,
            material,
            own,
        }
    }
}

/// The ways to read images.
pub(super) struct Samplers {
    pub(super) trail: wgpu::Sampler,
    /// Reads single pixels of the scene depth.
    pub(super) depth: wgpu::Sampler,
    /// A picture of the sky goes on where it ends at the sides.
    pub(super) sky: wgpu::Sampler,
    pub(super) shadow: wgpu::Sampler,
    pub(super) smooth: wgpu::Sampler,
    pub(super) nearest: wgpu::Sampler,
}

impl Samplers {
    fn new(device: &wgpu::Device) -> Self {
        let trail = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let depth = device.create_sampler(&Default::default());
        let sky = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let make_sampler = |filter, compare| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: if compare {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                address_mode_v: if compare {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: match filter {
                    wgpu::FilterMode::Linear => wgpu::MipmapFilterMode::Linear,
                    wgpu::FilterMode::Nearest => wgpu::MipmapFilterMode::Nearest,
                },
                // Keeps floors sharp that are seen from the side.
                anisotropy_clamp: match filter {
                    wgpu::FilterMode::Linear if !compare => 8,
                    _ => 1,
                },
                compare: compare.then_some(wgpu::CompareFunction::LessEqual),
                ..Default::default()
            })
        };
        let shadow = make_sampler(wgpu::FilterMode::Linear, true);
        let smooth = make_sampler(wgpu::FilterMode::Linear, false);
        let nearest = make_sampler(wgpu::FilterMode::Nearest, false);
        Self {
            trail,
            depth,
            sky,
            shadow,
            smooth,
            nearest,
        }
    }
}

impl Renderer {
    /// A renderer without a window, for tools and tests. See
    /// [`WindowSurface::open`] for `srgb`.
    pub async fn headless(srgb: bool) -> Result<Self, String> {
        let adapter = find_adapter_without_window().await?;
        let opened = open_device(&adapter, false).await?;
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        Ok(Self::new(&adapter, opened, format))
    }

    pub(super) fn new(
        adapter: &wgpu::Adapter,
        opened: Opened,
        format: wgpu::TextureFormat,
    ) -> Self {
        let Opened {
            device,
            queue,
            lost,
        } = opened;
        let layouts = Layouts::new(&device);
        let pipelines = Pipelines::new(
            &device,
            format,
            &layouts.globals,
            [&layouts.shadow, &layouts.still],
            &layouts.scene_depth,
            [&layouts.material, &layouts.own],
            SAMPLES,
        );

        let features = adapter.get_texture_format_features(LIGHT);
        let needed = wgpu::TextureFormatFeatureFlags::FILTERABLE
            | wgpu::TextureFormatFeatureFlags::BLENDABLE
            | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4
            | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE;
        let can_light = features.flags.contains(needed)
            && features
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT);

        let shadow_size = Environment::default().shadow_resolution;
        let shadow_maps = ShadowMaps::new(&device, "shadow maps", shadow_size, MAX_CASCADES);
        let trail_size = SnowTrails::resolution();
        let trails = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snow trails"),
            size: extent((trail_size, trail_size)),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let can_relief = device.adapter_info().backend != wgpu::Backend::Gl;
        let samplers = Samplers::new(&device);
        let single = |rgba: [u8; 4], purpose| {
            let image = Image {
                width: 1,
                height: 1,
                rgba: rgba.to_vec(),
                nearest: false,
            };
            upload(&device, &queue, Arc::new(image), purpose, 0, None).0
        };
        let white = single([255; 4], Purpose::Picture);
        let even = single([128, 128, 255, 255], Purpose::Data);
        let instances = make_vertex_buffer::<Instance>(&device, 1024);
        let bones = make_bone_texture(&device, &queue, 1);
        let rows = (MAX_LIGHTS * LIT_VIEWS) as u32;
        let flat_rays = make_number_texture(&device, "rays of 2D lights", (RAYS as u32, rows));
        let overlay = OverlayPass::new(&device, format, &layouts.screen, &layouts.material);
        let lines = make_vertex_buffer::<LineVertex>(&device, 256);

        let family = Family::of(device.features());
        let bounce = Bounce {
            source: None,
            view: LightGrid::default().send(&device, &queue),
            low: Vec4::ZERO,
            size: Vec4::ZERO,
        };
        Self {
            largest_image: device.limits().max_texture_dimension_2d,
            device,
            lost,
            queue,
            format,
            layouts,
            samplers,
            pipelines,
            hidden: Hidden::default(),
            simplifying: None,
            can_light,
            light: false,
            warmed: 0,
            samples: SAMPLES,
            ahead: None,
            noted: 0,
            to_warm: Vec::new(),
            unseen: HashSet::new(),
            unseen_to_warm: Vec::new(),
            only_shown: false,
            since_unseen: UNSEEN_EVERY,
            on_window: None,
            on_window_ready: false,
            since_grid: u32::MAX,
            waiting: false,
            overlay,
            shadow_maps,
            still_shadows: None,
            kept: Kept::default(),
            trails,
            has_trails: false,
            resized: 0,
            sky: SkyImage {
                source: None,
                is_mirror: false,
                view: white.clone(),
                bound: None,
                known: HashMap::new(),
                above: Vec3::ZERO,
                around: Vec3::ZERO,
            },
            bounce,
            airy: false,
            metered: None,
            flat_rays,
            shows_around: false,
            kept_rays: Default::default(),
            can_relief,
            targets_made: 0,
            white,
            terrain: None,
            melt: None,
            even,
            meshes: FxHashMap::default(),
            see_through: HashSet::new(),
            images: FxHashMap::default(),
            family,
            materials: FxHashMap::default(),
            sprites: FxHashMap::default(),
            tiles: FxHashMap::default(),
            arriving: None,
            views: Vec::new(),
            around: None,
            mirror: None,
            flats: HashMap::new(),
            read_models: None,
            size: (1, 1),
            mirrors_for: None,
            sun_maps: None,
            around_stats: FrameStats::default(),
            instances,
            bones,
            lines,
            targets: Vec::new(),
            pictures: FxHashMap::default(),
            pictures_made: 0,
            copier: None,
            is_picture: false,
            lacks: false,
            renewed: 0,
            rest_ms: 0.0,
        }
    }
}
