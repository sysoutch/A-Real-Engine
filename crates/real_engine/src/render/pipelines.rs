//! The graphics card's programs. Each one is built when it is first needed.

use std::collections::HashMap;

use super::gpu::{Instance, LineVertex, DEPTH, SAMPLES};
use super::{Material, Surface, Transparency, Vertex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Blend {
    None,
    Cutout,
    Alpha,
}

/// The parts of a material and its object that need a program of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Look {
    pub surface: Surface,
    pub blend: Blend,
    pub double_sided: bool,
    /// A negative scale turns triangles around.
    pub mirrored: bool,
}

impl Look {
    pub fn new(material: &Material, mirrored: bool) -> Self {
        let blend = match (material.surface, material.transparency) {
            (Surface::Water, _) | (Surface::Lit, Transparency::Blend) => Blend::Alpha,
            (Surface::Lit, Transparency::Cutout(_)) => Blend::Cutout,
            _ => Blend::None,
        };
        let double_sided = match material.surface {
            Surface::Water | Surface::Grass => true,
            Surface::Lit | Surface::SnowIce => material.double_sided,
        };
        Self {
            surface: material.surface,
            blend,
            double_sided,
            mirrored,
        }
    }

    pub fn casts_shadow(&self) -> bool {
        matches!(self.surface, Surface::Lit | Surface::SnowIce) && self.blend != Blend::Alpha
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Pipeline {
    Mesh(Look),
    Sprite { additive: bool },
    Sky,
    Lines,
    Shadow { cutout: bool },
}

pub(super) struct Pipelines {
    shader: wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    main: wgpu::PipelineLayout,
    plain: wgpu::PipelineLayout,
    shadow: wgpu::PipelineLayout,
    shadow_cutout: wgpu::PipelineLayout,
    made: HashMap<Pipeline, wgpu::RenderPipeline>,
}

impl Pipelines {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals: &wgpu::BindGroupLayout,
        shadow: &wgpu::BindGroupLayout,
        material: &wgpu::BindGroupLayout,
    ) -> Self {
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let mut pipelines = Self {
            shader: device.create_shader_module(wgpu::include_wgsl!("shader.wgsl")),
            format,
            main: layout(&[Some(globals), Some(material)]),
            plain: layout(&[Some(globals)]),
            shadow: layout(&[Some(shadow)]),
            shadow_cutout: layout(&[Some(shadow), Some(material)]),
            made: HashMap::new(),
        };
        // Nearly every game needs these, so they are not left for later.
        for pipeline in [
            Pipeline::Sky,
            Pipeline::Lines,
            Pipeline::Shadow { cutout: false },
            Pipeline::Sprite { additive: false },
            Pipeline::Mesh(Look::new(&Material::lit(glam::Vec4::ONE), false)),
        ] {
            pipelines.prepare(device, pipeline);
        }
        pipelines
    }

    /// Only works after [`Self::prepare`].
    pub fn get(&self, pipeline: Pipeline) -> &wgpu::RenderPipeline {
        &self.made[&pipeline]
    }

    pub fn prepare(&mut self, device: &wgpu::Device, pipeline: Pipeline) {
        if !self.made.contains_key(&pipeline) {
            let made = self.build(device, pipeline);
            self.made.insert(pipeline, made);
        }
    }

    fn build(&self, device: &wgpu::Device, pipeline: Pipeline) -> wgpu::RenderPipeline {
        let vertex_attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 9 => Unorm8x4
        ];
        let instance_attributes = wgpu::vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4
        ];
        let line_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        let vertices = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &vertex_attributes,
        });
        let instances = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance_attributes,
        });
        let lines = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<LineVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &line_attributes,
        });
        let mesh_buffers = [vertices, instances.clone()];
        let sprite_buffers = [instances];
        let line_buffers = [lines];

        let alpha = wgpu::BlendState::ALPHA_BLENDING;
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let shadow = matches!(pipeline, Pipeline::Shadow { .. });
        let cutout = matches!(pipeline, Pipeline::Mesh(look) if look.blend == Blend::Cutout);
        let (layout, buffers, vertex, fragment) = match pipeline {
            Pipeline::Mesh(look) => {
                let (vertex, fragment) = match look.surface {
                    Surface::Lit => ("vs_mesh", "fs_lit"),
                    Surface::Water => ("vs_water", "fs_water"),
                    Surface::SnowIce => ("vs_mesh", "fs_snow_ice"),
                    Surface::Grass => ("vs_grass", "fs_grass"),
                };
                (&self.main, &mesh_buffers[..], vertex, Some(fragment))
            }
            Pipeline::Sprite { .. } => (
                &self.main,
                &sprite_buffers[..],
                "vs_sprite",
                Some("fs_sprite"),
            ),
            Pipeline::Sky => (&self.plain, &[][..], "vs_sky", Some("fs_sky")),
            Pipeline::Lines => (&self.plain, &line_buffers[..], "vs_line", Some("fs_line")),
            Pipeline::Shadow { cutout: false } => {
                (&self.shadow, &mesh_buffers[..], "vs_shadow", None)
            }
            Pipeline::Shadow { cutout: true } => (
                &self.shadow_cutout,
                &mesh_buffers[..],
                "vs_shadow_cutout",
                Some("fs_shadow_cutout"),
            ),
        };
        let blend = match pipeline {
            Pipeline::Mesh(look) if look.blend == Blend::Alpha => Some(alpha),
            Pipeline::Sprite { additive: true } => Some(additive),
            Pipeline::Sprite { .. } | Pipeline::Lines => Some(alpha),
            _ => None,
        };
        let (cull, mirrored) = match pipeline {
            Pipeline::Mesh(look) => (!look.double_sided, look.mirrored),
            _ => (false, false),
        };
        let targets = [Some(wgpu::ColorTargetState {
            format: self.format,
            blend,
            // A cutout's alpha only decides how much of a pixel it covers.
            write_mask: if cutout {
                wgpu::ColorWrites::COLOR
            } else {
                wgpu::ColorWrites::ALL
            },
        })];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(&format!("{pipeline:?}")),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: match pipeline {
                    Pipeline::Lines => wgpu::PrimitiveTopology::LineList,
                    _ => wgpu::PrimitiveTopology::TriangleList,
                },
                front_face: if mirrored {
                    wgpu::FrontFace::Cw
                } else {
                    wgpu::FrontFace::Ccw
                },
                cull_mode: cull.then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(blend.is_none() && pipeline != Pipeline::Sky),
                depth_compare: Some(match pipeline {
                    Pipeline::Mesh(_) | Pipeline::Shadow { .. } => wgpu::CompareFunction::Less,
                    Pipeline::Sprite { .. } | Pipeline::Lines => wgpu::CompareFunction::LessEqual,
                    Pipeline::Sky => wgpu::CompareFunction::Always,
                }),
                stencil: Default::default(),
                bias: if shadow {
                    wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    }
                } else {
                    Default::default()
                },
            }),
            multisample: wgpu::MultisampleState {
                count: if shadow { 1 } else { SAMPLES },
                // Gives cutouts smooth edges.
                alpha_to_coverage_enabled: cutout,
                ..Default::default()
            },
            fragment: fragment.map(|entry| wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: if shadow { &[] } else { &targets },
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}
