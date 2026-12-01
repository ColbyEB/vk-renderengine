use glam::{Mat4, Vec4};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use vulkano::buffer::{Buffer, BufferCreateInfo, BufferUsage};
use vulkano::command_buffer::allocator::{
    StandardCommandBufferAllocator, StandardCommandBufferAllocatorCreateInfo,
};
use vulkano::descriptor_set::allocator::StandardDescriptorSetAllocator;
use vulkano::descriptor_set::{PersistentDescriptorSet, WriteDescriptorSet};
use vulkano::instance::{Instance, InstanceCreateFlags, InstanceCreateInfo};
use vulkano::memory::allocator::{AllocationCreateInfo, MemoryTypeFilter, StandardMemoryAllocator};
use vulkano::pipeline::graphics::viewport::Viewport;
use vulkano::swapchain::{Surface, SwapchainCreateInfo, SwapchainPresentInfo};
use vulkano::sync::future::FenceSignalFuture;
use vulkano::sync::{self, GpuFuture};
use vulkano::{Validated, VulkanError, VulkanLibrary, swapchain};

use winit::event::{Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::WindowBuilder;

use crate::init::{get_command_buffers, get_framebuffers, get_pipeline, get_render_pass};
use crate::shader::{get_fragment_shader_module, get_vertex_shader_module, vert};

mod bgshader;
mod computeshader;
mod fractal;
mod init;
mod load_textures;
mod mathutils;
mod object;
mod shader;

static TEXTURES: &[&str] = &["objects/texture.jpg"];

fn main() {
    let event_loop = EventLoop::new();
    let required_extensions = Surface::required_extensions(&event_loop);

    let library = VulkanLibrary::new().expect("no local Vulkan Library/DLL");
    let instance = Instance::new(
        library,
        InstanceCreateInfo {
            flags: InstanceCreateFlags::ENUMERATE_PORTABILITY,
            enabled_extensions: required_extensions,
            ..Default::default()
        },
    )
    .expect("failed to create instance");

    let window = Arc::new(WindowBuilder::new().build(&event_loop).unwrap());

    let surface = Surface::from_window(instance.clone(), window.clone()).unwrap();

    let (physical_device, queue_family_index) = init::select_physical_device(&instance, &surface);

    let (device, queue) = init::create_logical_device(&physical_device, queue_family_index);
    let memory_allocator = Arc::new(StandardMemoryAllocator::new_default(device.clone()));

    let caps = physical_device
        .surface_capabilities(&surface, Default::default())
        .expect("failed to get surface capabilities");

    let dimensions = window.inner_size();

    let (mut swapchain, images) =
        init::create_swapchain(&device, &physical_device, &surface, caps, dimensions);
    let command_buffer_allocator = StandardCommandBufferAllocator::new(
        device.clone(),
        StandardCommandBufferAllocatorCreateInfo::default(),
    );

    let render_pass = get_render_pass(&device, &swapchain);

    let framebuffers = get_framebuffers(&images, &render_pass);

    let gpu_images = load_textures::load_all(
        TEXTURES,
        memory_allocator.clone(),
        &command_buffer_allocator,
        device.clone(),
        queue.clone(),
    );

    let mut viewport = Viewport {
        offset: [0.0, 0.0],
        extent: window.inner_size().into(),
        depth_range: 0.0..=1.0,
    };
    let camera = glam::camera::rh::view::look_at_mat4(
        [0., 0., 0.].into(),
        [1., 0., 0.].into(),
        [0., 0., 1.].into(),
    );
    //let camera = camera::Camera::new([0., 0., 0.], [[0., -1., 0.], [0., 0., 1.], [1., 0., 0.]]);

    let geom = object::Object::new(
        [0., 0., 0.],
        vec![[
            ([4., -1.0, -1.0], [0., 0.]),
            ([4., 1.0, -1.0], [0.02, 0.]),
            ([10., 1.0, 1.0], [0.02, 0.02]),
        ]],
    );

    let (r, t, n, f) = (0.75_f32, 0.75, 0.75, 100.0);

    let projection = Mat4 {
        x_axis: Vec4::new(n / r, 0., 0., 0.),
        y_axis: Vec4::new(0., -n / t, 0., 0.), // negative: Vulkan Y points down
        z_axis: Vec4::new(0., 0., (f + n) / (n - f), -1.), // -1 here makes w_clip = -z
        w_axis: Vec4::new(0., 0., 2. * n * f / (n - f), 0.),
    }
    .to_cols_array_2d();

    let ubo = vert::UniformBufferObject {
        model: geom.model().to_cols_array_2d(),
        view: camera.to_cols_array_2d(),
        projection,
    };

    let ubo_buffer = Buffer::from_data(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::UNIFORM_BUFFER,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE
                | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
            ..Default::default()
        },
        ubo,
    )
    .unwrap();

    let vs = get_vertex_shader_module(&device);
    let fs = get_fragment_shader_module(&device);

    let (pipeline, layout) = get_pipeline(
        &device,
        vs.clone(),
        fs.clone(),
        render_pass.clone(),
        viewport.clone(),
    );

    let temp_image = gpu_images.get(0).unwrap();

    let set_layout = layout.set_layouts()[0].clone();
    let descriptor_set_allocator =
        StandardDescriptorSetAllocator::new(device.clone(), Default::default());
    let descriptor_set = PersistentDescriptorSet::new(
        &descriptor_set_allocator,
        set_layout.clone(),
        [
            WriteDescriptorSet::buffer(0, ubo_buffer.clone()),
            WriteDescriptorSet::image_view_sampler(1, temp_image.0.clone(), temp_image.1.clone()),
        ],
        [],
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
        geom.mesh(),
    )
    .unwrap();
    let mut command_buffers = get_command_buffers(
        &command_buffer_allocator,
        &queue,
        &pipeline,
        &framebuffers,
        &descriptor_set,
        &layout,
        &vertex_buffer,
    );

    let mut window_resized = false;
    let mut recreate_swapchain = false;

    let frames_in_flight = images.len();
    let mut fences: Vec<Option<Arc<FenceSignalFuture<_>>>> = vec![None; frames_in_flight];
    let mut previous_fence_i = 0;
    let mut time_prev = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();

    event_loop.run(move |event, _, control_flow| {
        let current_time = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let dt = current_time - time_prev;
        time_prev = current_time;

        //geom.orbit_x(dt as f32, (1 / 1000) as f32);

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                window_resized = true;
            }
            Event::MainEventsCleared => {
                if window_resized || recreate_swapchain {
                    recreate_swapchain = false;

                    let new_dimensions = window.inner_size();

                    let (new_swapchain, new_images) = swapchain
                        .recreate(SwapchainCreateInfo {
                            image_extent: new_dimensions.into(),
                            ..swapchain.create_info()
                        })
                        .expect("failed to recreate swapchain: {e}");
                    swapchain = new_swapchain;
                    let framebuffers = get_framebuffers(&new_images, &render_pass);
                    if window_resized {
                        window_resized = false;

                        viewport.extent = new_dimensions.into();
                        let (pipeline, layout) = get_pipeline(
                            &device,
                            vs.clone(),
                            fs.clone(),
                            render_pass.clone(),
                            viewport.clone(),
                        );
                        command_buffers = get_command_buffers(
                            &command_buffer_allocator,
                            &queue,
                            &pipeline,
                            &framebuffers,
                            &descriptor_set,
                            &layout,
                            &vertex_buffer,
                        );
                    }
                }
                let (image_i, suboptimal, acquire_future) =
                    match swapchain::acquire_next_image(swapchain.clone(), None)
                        .map_err(Validated::unwrap)
                    {
                        Ok(r) => r,
                        Err(VulkanError::OutOfDate) => {
                            recreate_swapchain = true;
                            return;
                        }
                        Err(e) => panic!("failed to acquire next image{e}"),
                    };
                if suboptimal {
                    recreate_swapchain = true;
                }

                if let Some(image_fence) = &fences[image_i as usize] {
                    image_fence.wait(None).unwrap();
                }
                let previous_future = match fences[previous_fence_i as usize].clone() {
                    None => {
                        let mut now = sync::now(device.clone());
                        now.cleanup_finished();

                        now.boxed()
                    }
                    Some(fence) => fence.boxed(),
                };
                let future = previous_future
                    .join(acquire_future)
                    .then_execute(queue.clone(), command_buffers[image_i as usize].clone())
                    .unwrap()
                    .then_swapchain_present(
                        queue.clone(),
                        SwapchainPresentInfo::swapchain_image_index(swapchain.clone(), image_i),
                    )
                    .then_signal_fence_and_flush();

                fences[image_i as usize] = match future.map_err(Validated::unwrap) {
                    Ok(value) => Some(Arc::new(value)),
                    Err(VulkanError::OutOfDate) => {
                        recreate_swapchain = true;
                        None
                    }
                    Err(e) => {
                        println!("failed to flush future: {e}");
                        None
                    }
                };
                previous_fence_i = image_i;
            }
            _ => (),
        };
    });
}
