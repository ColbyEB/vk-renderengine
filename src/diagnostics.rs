extern crate ash;
use ash::Instance;
use ash::vk;
use std::ffi::CStr;
pub fn print_sys_info(
    instance: &Instance,
    surface: ash::khr::surface::Instance,
    surface_khr: vk::SurfaceKHR,
) {
    let physicaldevices_result = unsafe { instance.enumerate_physical_devices() };
    let physicaldevices = match physicaldevices_result {
        Ok(d) => d,
        Err(_) => panic!("no physical devices??"),
    };
    for device in physicaldevices.iter() {
        println!("{}", unsafe {
            instance
                .get_physical_device_properties(*device)
                .device_name_as_c_str()
                .expect("not a valid str")
                .to_str()
                .expect("not a valid str2")
                .to_string()
        });
        println!("{}", unsafe {
            instance
                .enumerate_device_extension_properties(*device)
                .expect("no physical devices??")
                .iter()
                .map(|p: &ash::vk::ExtensionProperties| {
                    format!(
                        "{}\n",
                        p.extension_name_as_c_str()
                            .expect("not a valid str")
                            .to_str()
                            .expect("not a valid str2")
                    )
                })
                .collect::<String>()
        });
    }
    for device in physicaldevices {
        let capabilities = unsafe {
            surface
                .get_physical_device_surface_capabilities(device, surface_khr)
                .expect("Failed to query physical device surface capabilities")
        };

        // 3. Print the capabilities out
        println!("=== Vulkan Surface Capabilities ===");
        println!(
            "Min Image Count:            {}",
            capabilities.min_image_count
        );
        println!(
            "Max Image Count:            {}",
            capabilities.max_image_count
        );
        println!(
            "Current Extent:             Width: {}, Height: {}",
            capabilities.current_extent.width, capabilities.current_extent.height
        );
        println!(
            "Min Image Extent:           Width: {}, Height: {}",
            capabilities.min_image_extent.width, capabilities.min_image_extent.height
        );
        println!(
            "Max Image Extent:           Width: {}, Height: {}",
            capabilities.max_image_extent.width, capabilities.max_image_extent.height
        );
        println!(
            "Max Image Array Layers:     {}",
            capabilities.max_image_array_layers
        );
        println!(
            "Supported Transforms:       {:?}",
            capabilities.supported_transforms
        );
        println!(
            "Current Transform:          {:?}",
            capabilities.current_transform
        );
        println!(
            "Supported Composite Alpha:  {:?}",
            capabilities.supported_composite_alpha
        );
        println!(
            "Supported Usage Flags:      {:?}",
            capabilities.supported_usage_flags
        );
    }
}
