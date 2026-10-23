use ash::prelude::VkResult;
use ash::vk::{DeviceQueueCreateInfo, PhysicalDevice, QueueFlags};
use ash::{prelude, vk, Device, Instance};
pub fn pickdevice(instance: &Instance) -> (vk::PhysicalDevice, Vec<*const i8>) {
    let devices = unsafe {
        instance
            .enumerate_physical_devices()
            .expect("failed to enumerate physical devices")
    };

    for (i, &device) in devices.iter().enumerate() {
        let properties: Vec<vk::QueueFamilyProperties> =
            unsafe { instance.get_physical_device_queue_family_properties(device) };
    }
    let extensions: Vec<*const i8> = unsafe {
        instance
            .enumerate_device_extension_properties(devices[0])
            .expect("failed to enumerate device extension properties")
            .iter()
            .map(|e| {
                e.extension_name_as_c_str()
                    .expect("failed to create cstr")
                    .as_ptr()
            })
            .collect()
    };
    (devices[0], extensions)
}
