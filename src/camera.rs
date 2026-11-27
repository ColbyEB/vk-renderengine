use crate::mathutils::dot;
use glam::{Mat4, Vec4};

pub struct Camera {
    view: Mat4,
}

impl Camera {
    pub fn new(coords: [f32; 3], direction: [[f32; 3]; 3]) -> Self {
        let x = direction[0]; // right
        let y = direction[1]; // up
        let z = direction[2]; // back-forward

        Camera {
            view: Mat4 {
                // columns of the view matrix; the camera axes become rows
                x_axis: Vec4::new(x[0], x[1], x[2], 0.),
                y_axis: Vec4::new(y[0], y[1], y[2], 0.),
                z_axis: Vec4::new(z[0], z[1], z[2], 0.),
                w_axis: Vec4::new(coords[0], coords[1], coords[2], 1.0), //w_axis: Vec4::new(-dot(x, coords), -dot(y, coords), -dot(z, coords), 1.),
            },
        }
    }
    pub fn view(&self) -> Mat4 {
        self.view
    }
}
