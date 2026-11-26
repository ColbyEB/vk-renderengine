use glam::{Mat4, Vec4};
use vulkano::buffer::BufferContents;

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[repr(C)]
pub struct Camera {
    view: Mat4,
}

impl Camera {
    pub fn new(coords: [f32; 3], direction: [[f32; 3]; 3]) -> Self {
        let x = direction[0];
        let y = direction[1];
        let z = direction[2];
        Camera {
            view: Mat4 {
                x_axis: Vec4::new(x[0], x[1], x[2], -dot(x, coords)),
                y_axis: Vec4::new(y[0], y[1], y[2], -dot(y, coords)),
                z_axis: Vec4::new(z[0], z[1], z[2], -dot(z, coords)),
                w_axis: Vec4::new(0., 0., 0., 1.),
            },
        }
    }
    pub fn view(&self) -> Mat4 {
        self.view
    }
}
