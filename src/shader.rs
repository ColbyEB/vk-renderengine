use std::sync::Arc;
use vulkano::{
    buffer::{Buffer, BufferContents, BufferCreateInfo, BufferUsage, Subbuffer},
    device::Device,
    format::Format,
    image::{Image, view::ImageView},
    memory::allocator::{AllocationCreateInfo, MemoryTypeFilter, StandardMemoryAllocator},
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

pub mod vert {
    use vulkano_shaders::shader;
    shader! {
        ty: "vertex",
        src: r"
                #version 460
                layout(location = 0) in vec3 position;
                
                layout(set = 0, binding = 0) uniform UniformBufferObject {
                    mat4 model;
                    mat4 view;
                    mat4 projection;
                } ubo;

                void main() {
                    gl_Position = ubo.projection * ubo.view * ubo.model * vec4(position, 1.0);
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
pub mod frag {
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

fn get_fragment_shader(dev: &Arc<Device>) -> PipelineShaderStageCreateInfo {
    let shader = frag::load(dev.clone()).unwrap();
    let fs = shader.entry_point("main").unwrap();
    PipelineShaderStageCreateInfo::new(fs)
}

pub fn get_fragment_shader_module(dev: &Arc<Device>) -> Arc<ShaderModule> {
    frag::load(dev.clone()).unwrap()
}
