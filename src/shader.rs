use std::{default, sync::Arc};
use vulkano::{
    buffer::{Buffer, BufferContents, BufferCreateInfo, BufferUsage, Subbuffer},
    device::Device,
    format::Format,
    image::{Image, view::ImageView},
    memory::{
        MemoryType,
        allocator::{
            AllocationCreateInfo, MemoryAllocator, MemoryTypeFilter, StandardMemoryAllocator,
        },
    },
    pipeline::{
        GraphicsPipeline, Pipeline, PipelineShaderStageCreateInfo,
        graphics::{
            GraphicsPipelineCreateInfo,
            color_blend::{ColorBlendAttachmentState, ColorBlendState},
            input_assembly::InputAssemblyState,
            multisample::MultisampleState,
            rasterization::RasterizationState,
            vertex_input::{Vertex, VertexDefinition},
            viewport::{Viewport, ViewportState},
        },
        layout::{PipelineDescriptorSetLayoutCreateInfo, PipelineLayout},
    },
    render_pass::{Framebuffer, FramebufferCreateInfo, Subpass},
    shader::ShaderModule,
};

mod vert {
    use vulkano_shaders::shader;
    shader! {
        ty: "vertex",
        src: r"
                #version 460
                layout(location = 0) in vec2 position;
                void main() {
                    gl_Position = vec4(position, 0.0, 1.0);
                }
            "
    }
}

fn get_vertex_shader(dev: &Arc<Device>) -> PipelineShaderStageCreateInfo {
    let shader = vert::load(dev.clone()).unwrap();
    let vs = shader.entry_point("main").unwrap();
    PipelineShaderStageCreateInfo::new(vs)
}
pub fn get_vertex_shader_module(dev: &Arc<Device>) -> Arc<ShaderModule> {
    vert::load(dev.clone()).unwrap()
}
mod frag {
    use vulkano_shaders::shader;
    shader! {
        ty: "fragment",
        src: r"
                #version 460
                layout(location=0) out vec4 f_color;

                void main() {
                    f_color = vec4(1.0, 1.0, 1.0, 1.0);
                }
            "
    }
}

#[derive(BufferContents, Vertex)]
#[repr(C)]
pub struct MyVertex {
    #[format(R32G32_SFLOAT)]
    position: [f32; 2],
}

impl MyVertex {
    pub fn new(position: [f32; 2]) -> Self {
        MyVertex { position }
    }
}

fn get_fragment_shader(dev: &Arc<Device>) -> PipelineShaderStageCreateInfo {
    let shader = frag::load(dev.clone()).unwrap();
    let fs = shader.entry_point("main").unwrap();
    PipelineShaderStageCreateInfo::new(fs)
}

pub fn get_fragment_shader_module(dev: &Arc<Device>) -> Arc<ShaderModule> {
    frag::load(dev.clone()).unwrap()
}

pub fn get_compute_pipeline(
    dev: &Arc<Device>,
    image: &Arc<Image>,
    memory_allocator: &Arc<StandardMemoryAllocator>,
) -> (
    Arc<Framebuffer>,
    Subbuffer<[MyVertex]>,
    Arc<GraphicsPipeline>,
) {
    let vertex1 = MyVertex {
        position: [-0.5, -0.5],
    };
    let vertex2 = MyVertex {
        position: [0.0, 0.5],
    };
    let vertex3 = MyVertex {
        position: [0.5, -0.25],
    };
    let vert = get_vertex_shader(&dev);
    let frag = get_fragment_shader(&dev);

    let vertex_input_state = MyVertex::per_vertex()
        .definition(
            &vert::load(dev.clone())
                .unwrap()
                .entry_point("main")
                .unwrap()
                .info()
                .input_interface,
        )
        .unwrap();

    let stages = [vert, frag];
    let render_pass = vulkano::single_pass_renderpass!(
        dev.clone(),
        attachments: {
            color: {
                format: Format::R8G8B8A8_UNORM,
                samples: 1,
                load_op: Clear,
                store_op: Store,
            },
        },
        pass: {
            color: [color],
            depth_stencil: {},
        },
    )
    .unwrap();
    let vertex_buffer = Buffer::from_iter(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::VERTEX_BUFFER,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE
                | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
            ..Default::default()
        },
        vec![vertex1, vertex2, vertex3],
    )
    .unwrap();
    let view = ImageView::new_default(image.clone()).unwrap();
    let framebuffer = Framebuffer::new(
        render_pass.clone(),
        FramebufferCreateInfo {
            attachments: vec![view],
            ..Default::default()
        },
    )
    .unwrap();
    let layout = PipelineLayout::new(
        dev.clone(),
        PipelineDescriptorSetLayoutCreateInfo::from_stages(&stages)
            .into_pipeline_layout_create_info(dev.clone())
            .unwrap(),
    )
    .unwrap();
    let viewport = Viewport {
        offset: [0.0, 0.0],
        extent: [1024.0, 1024.0],
        depth_range: 0.0..=1.0,
    };
    let subpass = Subpass::from(render_pass.clone(), 0).unwrap();

    let pipeline = GraphicsPipeline::new(
        dev.clone(),
        None,
        GraphicsPipelineCreateInfo {
            stages: stages.into_iter().collect(),
            vertex_input_state: Some(vertex_input_state),
            input_assembly_state: Some(InputAssemblyState::default()),
            viewport_state: Some(ViewportState {
                viewports: [viewport].into_iter().collect(),
                ..Default::default()
            }),

            rasterization_state: Some(RasterizationState::default()),
            multisample_state: Some(MultisampleState::default()),
            color_blend_state: Some(ColorBlendState::with_attachment_states(
                subpass.num_color_attachments(),
                ColorBlendAttachmentState::default(),
            )),
            subpass: Some(subpass.into()),
            ..GraphicsPipelineCreateInfo::layout(layout)
        },
    )
    .unwrap();
    (framebuffer, vertex_buffer, pipeline)
}
