pub mod bg_vert {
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

pub mod bg_frag {
    use vulkano_shaders::shader;

    shader! {
        ty: "vertex",
        src: r"
                #version 460
                layout(location=1) in vec2 pos;
                layout(location=0) out vec4 f_color;
                layout(set=0, binding=0) uniform UniformBufferObject {
                    mat4 view;
                } ubo;

                void main() {
                    f_color = vec4(1.0, 0.0, 1.0, 1.0);
                }
            "
    }
}
