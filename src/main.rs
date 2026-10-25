extern crate ash;
extern crate glfw;

use std::{
    borrow::Cow, cell::RefCell, default::Default, error::Error, ffi, ops::Drop, os::raw::c_char,
};
use std::{ffi::CString, ops::Deref};

use ash::{
    Device, Entry, Instance,
    ext::debug_utils,
    khr::{surface, swapchain},
    vk::{
        self, CommandBufferResetFlags, DeviceCreateInfo, Handle, ImageUsageFlags, Offset2D,
        PipelineCache, QueueFlags, ShaderStageFlags, SurfaceKHR, SwapchainCreateFlagsKHR,
    },
};
use glfw::{Action, Context, Key, Platform::Null};

mod config;
mod diagnostics;
mod loadshaders;

use loadshaders::load_shaders;
const MAX_FRAME_LATENCY: usize = 3;
static APP_NAME: &'static str = "Example Triangle";
static ENGINE_NAME: &'static str = "Example Engine";

unsafe extern "system" fn vulkan_debug_callback(
    message_severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    message_type: vk::DebugUtilsMessageTypeFlagsEXT,
    p_callback_data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _user_data: *mut std::os::raw::c_void,
) -> vk::Bool32 {
    let callback_data = *p_callback_data;
    let message_id_number = callback_data.message_id_number;

    let message_id_name = if callback_data.p_message_id_name.is_null() {
        Cow::from("")
    } else {
        ffi::CStr::from_ptr(callback_data.p_message_id_name).to_string_lossy()
    };

    let message = if callback_data.p_message.is_null() {
        Cow::from("")
    } else {
        ffi::CStr::from_ptr(callback_data.p_message).to_string_lossy()
    };

    println!(
        "{message_severity:?}:\n{message_type:?} [{message_id_name} ({message_id_number})] : {message}\n",
    );

    vk::FALSE
}

pub fn record_submit_commandbuffer<F: FnOnce(&Device, vk::CommandBuffer)>(
    device: &Device,
    command_buffer: vk::CommandBuffer,
    command_buffer_reuse_fence: vk::Fence,
    submit_queue: vk::Queue,
    wait_mask: &[vk::PipelineStageFlags],
    wait_semaphores: &[vk::Semaphore],
    signal_semaphores: &[vk::Semaphore],
    f: F,
) {
    unsafe {
        device
            .reset_command_buffer(
                command_buffer,
                vk::CommandBufferResetFlags::RELEASE_RESOURCES,
            )
            .expect("Reset command buffer failed.");

        let command_buffer_begin_info = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        device
            .begin_command_buffer(command_buffer, &command_buffer_begin_info)
            .expect("Begin commandbuffer");
        f(device, command_buffer);
        device
            .end_command_buffer(command_buffer)
            .expect("End commandbuffer");

        let command_buffers = vec![command_buffer];

        let submit_info = vk::SubmitInfo::default()
            .wait_semaphores(wait_semaphores)
            .wait_dst_stage_mask(wait_mask)
            .command_buffers(&command_buffers)
            .signal_semaphores(signal_semaphores);

        device
            .queue_submit(submit_queue, &[submit_info], command_buffer_reuse_fence)
            .expect("queue submit failed.");
    }
}
pub fn find_memorytype_index(
    memory_req: &vk::MemoryRequirements,
    memory_prop: &vk::PhysicalDeviceMemoryProperties,
    flags: vk::MemoryPropertyFlags,
) -> Option<u32> {
    memory_prop.memory_types[..memory_prop.memory_type_count as _]
        .iter()
        .enumerate()
        .find(|(index, memory_type)| {
            (1 << index) & memory_req.memory_type_bits != 0
                && memory_type.property_flags & flags == flags
        })
        .map(|(index, _memory_type)| index as _)
}
struct BaseVK {
    entry: Entry,
    instance: Instance,
    device: Device,
    surface_loader: surface::Instance,
    swapchain_loader: swapchain::Device,
    debug_utils_loader: debug_utils::Instance,
    debug_call_back: vk::DebugUtilsMessengerEXT,

    physdev: vk::PhysicalDevice,
    device_memory_properties: vk::PhysicalDeviceMemoryProperties,
    queue_family_index: u32,
    present_queue: vk::Queue,

    window: glfw::PWindow,
    surface: vk::SurfaceKHR,
    surface_format: vk::SurfaceFormatKHR,
    surface_resolution: vk::Extent2D,

    swapchain: vk::SwapchainKHR,
    present_images: Vec<vk::Image>,
    present_image_views: Vec<vk::ImageView>,

    pool: vk::CommandPool,
    draw_command_buffers: [vk::CommandBuffer; MAX_FRAME_LATENCY],
    setup_command_buffer: vk::CommandBuffer,
    app_setup_command_buffer: vk::CommandBuffer,

    depth_image: vk::Image,
    depth_image_view: vk::ImageView,
    depth_image_memory: vk::DeviceMemory,

    present_complete_semaphores: [vk::Semaphore; MAX_FRAME_LATENCY],
    rendering_complete_semaphores: Vec<vk::Semaphore>,
    draw_commands_reuse_fences: [vk::Fence; MAX_FRAME_LATENCY],
}

impl BaseVK {
    pub fn new(window_width: u32, window_height: u32) -> Result<Self, Box<dyn Error>> {
        let mut glfw = glfw::init(glfw::fail_on_errors).unwrap();
        let (window, _) = glfw
            .create_window(
                window_width,
                window_height,
                "Example Window",
                glfw::WindowMode::Windowed,
            )
            .expect("Failed to create GLFW window");
        let entry = Entry::linked();

        let app_name = c"VulkanTriangle";

        let app_info = vk::ApplicationInfo::default()
            .application_name(app_name)
            .application_version(0)
            .engine_name(app_name)
            .engine_version(0)
            .api_version(vk::make_api_version(0, 1, 0, 0));
        let extension_cstrings: Vec<CString> = glfw
            .get_required_instance_extensions()
            .unwrap()
            .into_iter()
            .map(|s| CString::new(s).unwrap())
            .collect();
        let extension_names: Vec<*const i8> =
            extension_cstrings.iter().map(|s| s.as_ptr()).collect();
        let create_flags = vk::InstanceCreateFlags::default();

        let layer_names = [c"VK_LAYER_KHRONOS_validation"];
        let layers_names_raw: Vec<*const c_char> = layer_names
            .iter()
            .map(|raw_name| raw_name.as_ptr())
            .collect();

        let create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_layer_names(&layers_names_raw)
            .enabled_extension_names(&extension_names)
            .flags(create_flags);

        let instance: Instance = unsafe {
            entry
                .create_instance(&create_info, None)
                .expect("Instance creation error")
        };
        let debug_info = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                    | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                    | vk::DebugUtilsMessageSeverityFlagsEXT::INFO,
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                    | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                    | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            )
            .pfn_user_callback(Some(vulkan_debug_callback));
        let debug_utils_loader = debug_utils::Instance::new(&entry, &instance);
        let debug_call_back = unsafe {
            debug_utils_loader
                .create_debug_utils_messenger(&debug_info, None)
                .unwrap()
        };

        let mut raw_surface = std::ptr::null_mut();
        unsafe {
            window.create_window_surface(
                instance.handle().as_raw() as usize as _,
                std::ptr::null(),
                &mut raw_surface,
            );
        };
        let surface = vk::SurfaceKHR::from_raw(raw_surface as usize as u64);
        let surface_loader = surface::Instance::new(&entry, &instance);
        let physical_devices = unsafe {
            instance
                .enumerate_physical_devices()
                .expect("Physical device error")
        };
        let (physdev, queue_family_index) = physical_devices
            .iter()
            .find_map(|physdev| unsafe {
                instance
                    .get_physical_device_queue_family_properties(*physdev)
                    .iter()
                    .enumerate()
                    .find_map(|(index, info)| {
                        let supports_graphic_and_surface =
                            info.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                                && surface_loader
                                    .get_physical_device_surface_support(
                                        *physdev,
                                        index as u32,
                                        surface,
                                    )
                                    .unwrap();
                        if supports_graphic_and_surface {
                            Some((*physdev, index as u32))
                        } else {
                            None
                        }
                    })
            })
            .expect("No suitable device");
        let device_extension_names_raw = [swapchain::NAME.as_ptr()];
        let features = vk::PhysicalDeviceFeatures {
            shader_clip_distance: 1,
            ..Default::default()
        };
        let priorities = [1.0];

        let queue_info = vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family_index)
            .queue_priorities(&priorities);
        let device_create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(std::slice::from_ref(&queue_info))
            .enabled_extension_names(&device_extension_names_raw)
            .enabled_features(&features);

        let device: Device = unsafe {
            instance
                .create_device(physdev, &device_create_info, None)
                .unwrap()
        };

        let present_queue = unsafe { device.get_device_queue(queue_family_index, 0) };
        let surface_format = unsafe {
            surface_loader
                .get_physical_device_surface_formats(physdev, surface)
                .unwrap()[0]
        };

        let surface_capabilities = unsafe {
            surface_loader
                .get_physical_device_surface_capabilities(physdev, surface)
                .unwrap()
        };
        let mut desired_image_count = surface_capabilities.min_image_count + 1;
        if surface_capabilities.max_image_count > 0
            && desired_image_count > surface_capabilities.max_image_count
        {
            desired_image_count = surface_capabilities.max_image_count;
        }
        let surface_resolution = match surface_capabilities.current_extent.width {
            u32::MAX => vk::Extent2D {
                width: window_width,
                height: window_height,
            },
            _ => surface_capabilities.current_extent,
        };
        let pre_transform = if surface_capabilities
            .supported_transforms
            .contains(vk::SurfaceTransformFlagsKHR::IDENTITY)
        {
            vk::SurfaceTransformFlagsKHR::IDENTITY
        } else {
            surface_capabilities.current_transform
        };
        let present_modes = unsafe {
            surface_loader
                .get_physical_device_surface_present_modes(physdev, surface)
                .unwrap()
        };
        let present_mode = present_modes
            .iter()
            .cloned()
            .find(|&mode| mode == vk::PresentModeKHR::MAILBOX)
            .unwrap_or(vk::PresentModeKHR::FIFO);
        let swapchain_loader = swapchain::Device::new(&instance, &device);
        let swapchain_create_info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(desired_image_count)
            .image_color_space(surface_format.color_space)
            .image_format(surface_format.format)
            .image_extent(surface_resolution)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(pre_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(present_mode)
            .clipped(true)
            .image_array_layers(1);

        let swapchain = unsafe {
            swapchain_loader
                .create_swapchain(&swapchain_create_info, None)
                .unwrap()
        };

        let pool_create_info = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(queue_family_index);
        let pool = unsafe { device.create_command_pool(&pool_create_info, None).unwrap() };

        let command_buffer_allocate_info = vk::CommandBufferAllocateInfo::default()
            .command_buffer_count(2 + MAX_FRAME_LATENCY as u32)
            .command_pool(pool)
            .level(vk::CommandBufferLevel::PRIMARY);

        let command_buffers = unsafe {
            device
                .allocate_command_buffers(&command_buffer_allocate_info)
                .unwrap()
        };
        let setup_command_buffer = command_buffers[0];
        let app_setup_command_buffer = command_buffers[1];

        let draw_command_buffers: [vk::CommandBuffer; MAX_FRAME_LATENCY] = command_buffers[2..]
            [..MAX_FRAME_LATENCY]
            .try_into()
            .unwrap();

        let present_images = unsafe { swapchain_loader.get_swapchain_images(swapchain).unwrap() };
        let present_image_views: Vec<vk::ImageView> = present_images
            .iter()
            .map(|&image| {
                let create_view_info = vk::ImageViewCreateInfo::default()
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(surface_format.format)
                    .components(vk::ComponentMapping {
                        r: vk::ComponentSwizzle::R,
                        g: vk::ComponentSwizzle::G,
                        b: vk::ComponentSwizzle::G,
                        a: vk::ComponentSwizzle::A,
                    })
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image(image);
                unsafe { device.create_image_view(&create_view_info, None).unwrap() }
            })
            .collect();
        let device_memory_properties =
            unsafe { instance.get_physical_device_memory_properties(physdev) };
        let depth_image_create_info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::D16_UNORM)
            .extent(surface_resolution.into())
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let depth_image = unsafe { device.create_image(&depth_image_create_info, None).unwrap() };
        let depth_image_memory_req = unsafe { device.get_image_memory_requirements(depth_image) };
        let depth_image_memory_index = find_memorytype_index(
            &depth_image_memory_req,
            &device_memory_properties,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )
        .expect("Unable to find suitable memory index for depth image.");

        let depth_image_allocate_info = vk::MemoryAllocateInfo::default()
            .allocation_size(depth_image_memory_req.size)
            .memory_type_index(depth_image_memory_index);

        let depth_image_memory = unsafe {
            device
                .allocate_memory(&depth_image_allocate_info, None)
                .unwrap()
        };

        unsafe {
            device
                .bind_image_memory(depth_image, depth_image_memory, 0)
                .expect("Unable to bind depth image memory")
        };
        record_submit_commandbuffer(
            &device,
            setup_command_buffer,
            vk::Fence::null(),
            present_queue,
            &[],
            &[],
            &[],
            |device, setup_command_buffer| {
                let layout_transition_barriers = vk::ImageMemoryBarrier::default()
                    .image(depth_image)
                    .dst_access_mask(
                        vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                            | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
                    )
                    .new_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::DEPTH)
                            .layer_count(1)
                            .level_count(1),
                    );

                unsafe {
                    device.cmd_pipeline_barrier(
                        setup_command_buffer,
                        vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                        vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
                        vk::DependencyFlags::empty(),
                        &[],
                        &[],
                        &[layout_transition_barriers],
                    )
                };
            },
        );
        let depth_image_view_info = vk::ImageViewCreateInfo::default()
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::DEPTH)
                    .level_count(1)
                    .layer_count(1),
            )
            .image(depth_image)
            .format(depth_image_create_info.format)
            .view_type(vk::ImageViewType::TYPE_2D);

        let depth_image_view = unsafe {
            device
                .create_image_view(&depth_image_view_info, None)
                .unwrap()
        };

        let semaphore_create_info = vk::SemaphoreCreateInfo::default();

        let present_complete_semaphores = unsafe {
            std::array::from_fn(|_| {
                device
                    .create_semaphore(&semaphore_create_info, None)
                    .unwrap()
            })
        };
        let rendering_complete_semaphores = unsafe {
            (0..present_images.len())
                .map(|_| {
                    device
                        .create_semaphore(&semaphore_create_info, None)
                        .unwrap()
                })
                .collect()
        };

        let fence_create_info =
            vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);

        let draw_commands_reuse_fences = unsafe {
            std::array::from_fn(|_| {
                device
                    .create_fence(&fence_create_info, None)
                    .expect("Create fence failed.")
            })
        };

        Ok(Self {
            entry,
            instance,
            device,
            queue_family_index,
            physdev,
            device_memory_properties,
            window,
            surface_loader,
            surface_format,
            present_queue,
            surface_resolution,
            swapchain_loader,
            swapchain,
            present_images,
            present_image_views,
            pool,
            draw_command_buffers,
            setup_command_buffer,
            app_setup_command_buffer,
            depth_image,
            depth_image_view,
            present_complete_semaphores,
            rendering_complete_semaphores,
            draw_commands_reuse_fences,
            surface,
            debug_call_back,
            debug_utils_loader,
            depth_image_memory,
        })
    }
}

struct PipelineBuilder<'a> {
    shader_stages: Vec<vk::PipelineShaderStageCreateInfo<'a>>,
    vertex_input_info: vk::PipelineVertexInputStateCreateInfo<'a>,
    input_assembly: vk::PipelineInputAssemblyStateCreateInfo<'a>,
    viewport: vk::Viewport,
    scissor: vk::Rect2D,
    rasterizer: vk::PipelineRasterizationStateCreateInfo<'a>,
    color_blend_attachment: vk::PipelineColorBlendAttachmentState,
    multisampling: vk::PipelineMultisampleStateCreateInfo<'a>,
    pipeline_layout: vk::PipelineLayout,
}

impl<'a> PipelineBuilder<'a> {
    fn build_pipeline(
        self,
        device: &ash::Device,
        cache: vk::PipelineCache,
        pass: &vk::RenderPass,
    ) -> vk::Pipeline {
        let viewport_state = vk::PipelineViewportStateCreateInfo {
            viewport_count: 1,
            p_viewports: &self.viewport,
            scissor_count: 1,
            p_scissors: &self.scissor,
            ..Default::default()
        };

        let color_blending = vk::PipelineColorBlendStateCreateInfo {
            logic_op_enable: vk::FALSE,
            logic_op: vk::LogicOp::COPY,
            attachment_count: 1,
            p_attachments: &self.color_blend_attachment,

            ..Default::default()
        };
        let pipeline_info = vk::GraphicsPipelineCreateInfo {
            stage_count: self.shader_stages.len() as u32,
            p_stages: self.shader_stages.as_ptr(),
            p_vertex_input_state: &self.vertex_input_info,
            p_input_assembly_state: &self.input_assembly,
            p_viewport_state: &viewport_state,
            p_rasterization_state: &self.rasterizer,
            p_multisample_state: &self.multisampling,
            p_color_blend_state: &color_blending,
            layout: self.pipeline_layout,
            render_pass: *pass,
            subpass: 0,
            ..Default::default()
        };
        println!("7");
        let pipeline = unsafe {
            *device
                .create_graphics_pipelines(cache, &[pipeline_info], None)
                .unwrap()
                .get(0)
                .unwrap()
        };
        println!("8");
        pipeline
    }
}
fn main_new() {
    let base = BaseVK::new(1920, 1080).unwrap();
}
fn main() {
    let mut glfw = glfw::init(glfw::fail_on_errors).unwrap();

    let (_entry, inst) = loadvk(&mut glfw);
    let mut surface_khr = vk::SurfaceKHR::null();
    let mut surface = ash::khr::surface::Instance::new(&_entry, &inst);

    glfw.window_hint(glfw::WindowHint::ClientApi(glfw::ClientApiHint::NoApi));
    let (mut window, events) = glfw
        .create_window(
            1920,
            1080,
            "Tutorial game window",
            glfw::WindowMode::Windowed,
        )
        .expect("Failed to create GLFW window.");
    let result = unsafe {
        window.create_window_surface(
            inst.handle().as_raw() as *mut _,
            std::ptr::null(),
            &mut surface_khr as *mut ash::vk::SurfaceKHR as *mut _,
        )
    };

    diagnostics::print_sys_info(&inst, surface, surface_khr);
    let (physdev, extensions) = config::pickdevice(&inst);
    let queue_family_properties =
        unsafe { inst.get_physical_device_queue_family_properties(physdev) };
    let mut graphics = 0;
    for (i, family) in queue_family_properties.iter().enumerate() {
        if family.queue_flags & QueueFlags::GRAPHICS != QueueFlags::default() {
            graphics = i;
        }
    }
    let command_pool_info = vk::CommandPoolCreateInfo {
        queue_family_index: graphics as u32,
        flags: vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
        ..Default::default()
    };

    let queue_create_infos = vec![vk::DeviceQueueCreateInfo {
        queue_family_index: graphics as u32,
        queue_count: 1,
        p_queue_priorities: &1.0f32,
        ..Default::default()
    }];

    let create_info = DeviceCreateInfo {
        queue_create_info_count: 1,
        p_queue_create_infos: queue_create_infos.as_ptr(),
        pp_enabled_extension_names: extensions.as_ptr(),
        enabled_extension_count: extensions.len() as u32,
        ..Default::default()
    };
    let device: ash::Device = match unsafe { inst.create_device(physdev, &create_info, None) } {
        Ok(dev) => dev,
        Err(_) => panic!("unable to create logical device"),
    };
    let extent = vk::Extent2D {
        width: 1920u32,
        height: 1080u32,
    };
    let command_pool = unsafe {
        device
            .create_command_pool(&command_pool_info, None)
            .expect("unable to create command pool")
    };

    let pass = init_default_renderpass(&device);

    let command_buffer_allocate_info = vk::CommandBufferAllocateInfo {
        command_pool,
        command_buffer_count: 1,
        ..Default::default()
    };
    let main_command_buffer_vec: Vec<vk::CommandBuffer> = unsafe {
        device
            .allocate_command_buffers(&command_buffer_allocate_info)
            .expect("unable to allocate command buffers")
    };
    println!("147");
    let main_command_buffer = unsafe { main_command_buffer_vec.get_unchecked(0) };
    println!("1515");
    let pipeline = unsafe { initialize_simple_pipeline(&device, &extent, &pass) };
    println!("114124");
    let (fence, presentsem, rendersem) = init_sync_structures(&device);

    /*let (swapchain_device, swapchain, format) =
        init_swapchain(&device, &inst, physdev, &surface, surface_khr, &extent);
    window.set_key_polling(true);
    window.make_current();

    while !window.should_close() {
        unsafe {
            device
                .wait_for_fences(&[fence], true, 10000000)
                .expect("waiting for fences failed");
            device
                .reset_fences(&[fence])
                .expect("resetting fences failed");
            swapchain_device
                .acquire_next_image(swapchain, 1000000000, presentsem, fence)
                .expect("image aquisition failure");
            device
                .reset_command_buffer(
                    *main_command_buffer,
                    CommandBufferResetFlags::RELEASE_RESOURCES,
                )
                .expect("failed to reset command buffer");
        }
        glfw.poll_events();
        for (_, event) in glfw::flush_messages(&events) {
            handle_window_event(&mut window, event);
        }
    }
    */
}

fn handle_window_event(window: &mut glfw::Window, event: glfw::WindowEvent) {
    match event {
        glfw::WindowEvent::Key(Key::Escape, _, Action::Press, _) => window.set_should_close(true),
        _ => {}
    }
}

pub fn loadvk(glfw: &mut glfw::Glfw) -> (Entry, ash::Instance) {
    let glfw_extensions = glfw
        .get_required_instance_extensions()
        .expect("failed to get glfw instance extensions");

    for extension in glfw_extensions.iter() {
        println!("extensions: {}", extension);
    }

    let glfw_extensions_cstr_vec: Vec<CString> = glfw_extensions
        .iter()
        .map(|s| CString::new(s.as_str()).expect("cstring failed"))
        .collect();

    let glfw_extensions_cstr_ptr: Vec<*const i8> = glfw_extensions_cstr_vec
        .iter()
        .map(|s| s.as_ptr())
        .collect();

    let glfw_extensions_cstr = &glfw_extensions_cstr_ptr;

    let entry = unsafe { Entry::load() }.expect("failed to enter");

    let app_info = vk::ApplicationInfo {
        api_version: vk::make_api_version(0, 1, 0, 0),
        ..Default::default()
    };
    let create_info = vk::InstanceCreateInfo::default()
        .application_info(&app_info)
        .enabled_extension_names(glfw_extensions_cstr);
    let instance =
        unsafe { entry.create_instance(&create_info, None) }.expect("unable to create instance");
    (entry, instance)
}

unsafe fn initialize_simple_pipeline(
    dev: &ash::Device,
    extent: &vk::Extent2D,
    pass: &vk::RenderPass,
) -> vk::Pipeline {
    let triangle_pipeline_layout_info = vk::PipelineLayoutCreateInfo {
        ..Default::default()
    };

    let triangle_pipeline_layout = unsafe {
        dev.create_pipeline_layout(&triangle_pipeline_layout_info, None)
            .expect("failed to create triangle pipeline layout")
    };
    println!("1");
    let pipeline_cache =
        unsafe { dev.create_pipeline_cache(&vk::PipelineCacheCreateInfo::default(), None) }
            .expect("failed to create pipeline cache");

    println!("2");
    let triangle_vertex_shader = load_shaders(loadshaders::ShaderType::Vert);
    let triangle_vertex_shader_module_info = vk::ShaderModuleCreateInfo {
        code_size: triangle_vertex_shader.len() * size_of::<u32>(),
        p_code: triangle_vertex_shader.as_ptr(),
        ..Default::default()
    };

    println!("3");
    let triangle_vertex_shader_module =
        unsafe { dev.create_shader_module(&triangle_vertex_shader_module_info, None) }
            .expect("failed to create vertex shader module");

    let triangle_fragment_shader = load_shaders(loadshaders::ShaderType::Frag);
    let triangle_fragment_shader_module_info = vk::ShaderModuleCreateInfo {
        code_size: triangle_fragment_shader.len() * size_of::<u32>(),
        p_code: triangle_fragment_shader.as_ptr(),
        ..Default::default()
    };

    println!("4");
    let triangle_fragment_shader_module =
        unsafe { dev.create_shader_module(&triangle_fragment_shader_module_info, None) }
            .expect("failed to create fragment shader module");

    println!("5");
    let pipeline_builder = PipelineBuilder {
        shader_stages: vec![
            vk::PipelineShaderStageCreateInfo {
                stage: ShaderStageFlags::VERTEX,
                module: triangle_vertex_shader_module,
                p_name: c"main".as_ptr(),
                ..Default::default()
            },
            vk::PipelineShaderStageCreateInfo {
                stage: ShaderStageFlags::FRAGMENT,
                module: triangle_fragment_shader_module,
                p_name: c"main2".as_ptr(),
                ..Default::default()
            },
        ],
        vertex_input_info: vk::PipelineVertexInputStateCreateInfo::default(),
        input_assembly: vk::PipelineInputAssemblyStateCreateInfo {
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            primitive_restart_enable: false as u32,
            ..Default::default()
        },
        viewport: vk::Viewport {
            x: 0.0f32,
            y: 0.0f32,
            width: extent.width as f32,
            height: extent.height as f32,
            min_depth: 0.0f32,
            max_depth: 1.0f32,
        },
        scissor: vk::Rect2D {
            offset: Offset2D { x: 0, y: 0 },
            extent: *extent,
        },
        rasterizer: vk::PipelineRasterizationStateCreateInfo {
            polygon_mode: vk::PolygonMode::FILL,
            line_width: 1.0f32,
            ..Default::default()
        },
        multisampling: vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1),
        color_blend_attachment: vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA),
        pipeline_layout: triangle_pipeline_layout,
    };
    pipeline_builder.build_pipeline(dev, pipeline_cache, pass)
}

fn init_swapchain(
    dev: &ash::Device,
    instance: &ash::Instance,
    physdev: vk::PhysicalDevice,
    surface_loader: &ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    window_extent: &vk::Extent2D,
) -> (ash::khr::swapchain::Device, vk::SwapchainKHR, vk::Format) {
    println!("boom");
    let swapchain_device = ash::khr::swapchain::Device::new(instance, dev);

    let caps = unsafe { surface_loader.get_physical_device_surface_capabilities(physdev, surface) }
        .expect("surface caps");
    let formats = unsafe { surface_loader.get_physical_device_surface_formats(physdev, surface) }
        .expect("surface formats");

    let chosen = formats
        .iter()
        .find(|f| {
            f.format == vk::Format::B8G8R8A8_SRGB
                && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
        })
        .unwrap_or(&formats[0]);

    let mut image_count = caps.min_image_count + 1;
    if caps.max_image_count > 0 {
        image_count = image_count.min(caps.max_image_count);
    }

    let info = vk::SwapchainCreateInfoKHR::default()
        .surface(surface)
        .min_image_count(image_count)
        .image_format(chosen.format)
        .image_color_space(chosen.color_space)
        .image_extent(*window_extent)
        .image_array_layers(1)
        .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
        .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
        .pre_transform(caps.current_transform)
        .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
        .present_mode(vk::PresentModeKHR::FIFO)
        .clipped(true);
    println!("hehe");
    let swapchain = unsafe { swapchain_device.create_swapchain(&info, None) }
        .expect("unable to create swapchain");
    println!("haha");
    (swapchain_device, swapchain, chosen.format)
}

fn init_default_renderpass(dev: &ash::Device) -> vk::RenderPass {
    let color_attachment = vk::AttachmentDescription {
        ..Default::default()
    };
    let color_attachment_ref = vk::AttachmentReference {
        attachment: 0,
        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    };
    let subpass = vk::SubpassDescription {
        pipeline_bind_point: vk::PipelineBindPoint::GRAPHICS,
        color_attachment_count: 1,
        p_color_attachments: &color_attachment_ref,
        ..Default::default()
    };
    let render_pass_create_info = vk::RenderPassCreateInfo {
        attachment_count: 1,
        p_attachments: &color_attachment,
        subpass_count: 1,
        p_subpasses: &subpass,
        ..Default::default()
    };
    unsafe {
        dev.create_render_pass(&render_pass_create_info, None)
            .expect("unable to initialize render pass")
    }
}

fn init_sync_structures(dev: &ash::Device) -> (vk::Fence, vk::Semaphore, vk::Semaphore) {
    let fence_info = vk::FenceCreateInfo {
        flags: vk::FenceCreateFlags::SIGNALED,
        ..Default::default()
    };

    let fence = unsafe {
        dev.create_fence(&fence_info, None)
            .expect("failed to init fence")
    };
    let present_semaphore = unsafe {
        dev.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
            .expect("failed to init semaphore")
    };
    let render_semaphore = unsafe {
        dev.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
            .expect("failed to init semaphore")
    };
    (fence, present_semaphore, render_semaphore)
}
