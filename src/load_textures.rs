use image;
use std::sync::Arc;
use vulkano::buffer::{Buffer, BufferCreateInfo, BufferUsage};
use vulkano::command_buffer::allocator::StandardCommandBufferAllocator;
use vulkano::command_buffer::{
    AutoCommandBufferBuilder, CommandBufferUsage, CopyBufferToImageInfo,
    PrimaryCommandBufferAbstract,
};
use vulkano::device::{Device, Queue};
use vulkano::format::Format;
use vulkano::image::sampler::{Sampler, SamplerCreateInfo};
use vulkano::image::view::ImageView;
use vulkano::image::{Image, ImageCreateInfo, ImageType, ImageUsage};
use vulkano::memory::allocator::{
    AllocationCreateInfo, MemoryAllocator, MemoryTypeFilter, StandardMemoryAllocator,
};
use vulkano::sync::GpuFuture;
pub fn load_all(
    to_load: &[&str],
    memory_allocator: Arc<StandardMemoryAllocator>,
    command_buffer_allocator: &StandardCommandBufferAllocator,
    device: Arc<Device>,
    queue: Arc<Queue>,
) -> Vec<(Arc<ImageView>, Arc<Sampler>)> {
    let mut imgs_done = vec![];
    for path in to_load {
        let img = image::open(path).unwrap().to_rgba8();
        let (width, height) = img.dimensions();
        let raw = img.into_raw();
        imgs_done.push(create_texture(
            memory_allocator.clone(),
            command_buffer_allocator,
            device.clone(),
            queue.clone(),
            width,
            height,
            raw,
        ))
    }
    imgs_done
}

fn create_texture(
    memory_allocator: Arc<StandardMemoryAllocator>,
    command_buffer_allocator: &StandardCommandBufferAllocator,
    device: Arc<Device>,
    queue: Arc<Queue>,
    width: u32,
    height: u32,
    raw: Vec<u8>,
) -> (Arc<ImageView>, Arc<Sampler>) {
    let staging = Buffer::from_iter(
        memory_allocator.clone(),
        BufferCreateInfo {
            usage: BufferUsage::TRANSFER_SRC,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_HOST
                | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
            ..Default::default()
        },
        raw,
    )
    .unwrap();

    let image = Image::new(
        memory_allocator.clone(),
        ImageCreateInfo {
            image_type: ImageType::Dim2d,
            format: Format::R8G8B8A8_UNORM,
            extent: [width, height, 1],
            usage: ImageUsage::TRANSFER_DST | ImageUsage::SAMPLED,
            ..Default::default()
        },
        AllocationCreateInfo::default(),
    )
    .unwrap();

    let mut builder = AutoCommandBufferBuilder::primary(
        command_buffer_allocator,
        queue.queue_family_index(),
        CommandBufferUsage::OneTimeSubmit,
    )
    .unwrap();

    builder
        .copy_buffer_to_image(CopyBufferToImageInfo::buffer_image(staging, image.clone()))
        .unwrap();

    let command_buffer = builder.build().unwrap();

    command_buffer
        .execute(queue)
        .unwrap()
        .then_signal_fence_and_flush()
        .unwrap()
        .wait(None)
        .unwrap();

    let view = ImageView::new_default(image).unwrap();
    let sampler =
        Sampler::new(device, SamplerCreateInfo::simple_repeat_linear_no_mipmap()).unwrap();

    (view, sampler)
}
