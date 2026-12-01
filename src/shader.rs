use std::sync::Arc;
use vulkano::{device::Device, shader::ShaderModule};

pub mod vert {
    use vulkano_shaders::shader;
    shader! {
        ty: "vertex",
        src: r"
                #version 460
                layout(location = 0) in vec3 position;
                layout(location = 1) in vec2 aTexCoord;
                layout(location = 0) out vec2 TexCoord;
                
                layout(set = 0, binding = 0) uniform UniformBufferObject {
                    mat4 model;
                    mat4 view;
                    mat4 projection;
                } ubo;

                void main() {
                    gl_Position = ubo.projection * ubo.view * ubo.model * vec4(position, 1.0);
                    TexCoord = aTexCoord;
                }
            "
    }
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
                layout(location=0) in vec2 aTexCoord;
                layout(location=0) out vec4 f_color;

                layout(set=0, binding=1) uniform sampler2D image;

                void main() {
                    f_color = texture(image, aTexCoord);
                }
            "
    }
}

pub fn get_fragment_shader_module(dev: &Arc<Device>) -> Arc<ShaderModule> {
    frag::load(dev.clone()).unwrap()
}
