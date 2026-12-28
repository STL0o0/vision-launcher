//! The controllers Windows lists, read without opening any (raw input's device list).
//!
//! Tens of microseconds for all of them, so the game can ask on the thread that draws before it
//! starts a library whose own search takes far longer.

use std::ffi::c_void;

const RIM_TYPEHID: u32 = 2;
const RIDI_DEVICEINFO: u32 = 0x2000_000b;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawInputDevice {
    handle: *mut c_void,
    kind: u32,
}

/// `RID_DEVICE_INFO` with its union as `RID_DEVICE_INFO_HID`, padded to the union's 24 bytes.
#[repr(C)]
#[derive(Default)]
struct DeviceInfo {
    size: u32,
    kind: u32,
    vendor: u32,
    product: u32,
    rest: [u32; 4],
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetRawInputDeviceList(list: *mut RawInputDevice, count: *mut u32, size: u32) -> u32;
    fn GetRawInputDeviceInfoW(
        device: *mut c_void,
        command: u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> u32;
}

/// The vendor and product of every HID device that is no mouse or keyboard. `None` when Windows
/// doesn't say.
pub fn models() -> Option<Vec<(u16, u16)>> {
    let entry = size_of::<RawInputDevice>() as u32;
    let mut count = 0;
    // SAFETY: a null list asks only for the count.
    if unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &raw mut count, entry) } == u32::MAX {
        return None;
    }
    // Room for some plugged in between the two calls.
    count += 16;
    let empty = RawInputDevice {
        handle: std::ptr::null_mut(),
        kind: 0,
    };
    let mut list = vec![empty; count as usize];
    // SAFETY: `list` holds `count` entries of `entry` bytes.
    let found = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &raw mut count, entry) };
    if found == u32::MAX {
        return None;
    }
    list.truncate(found as usize);
    list.retain(|device| device.kind == RIM_TYPEHID);
    let models = list.iter().filter_map(|device| {
        let mut size = size_of::<DeviceInfo>() as u32;
        let mut info = DeviceInfo {
            size,
            ..Default::default()
        };
        // SAFETY: `info` is `size` bytes, and says so. A device unplugged since fails the call.
        let read = unsafe {
            GetRawInputDeviceInfoW(
                device.handle,
                RIDI_DEVICEINFO,
                (&raw mut info).cast(),
                &raw mut size,
            )
        };
        (read != u32::MAX && read != 0).then_some((info.vendor as u16, info.product as u16))
    });
    Some(models.collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_lists_its_devices() {
        assert_eq!(size_of::<super::DeviceInfo>(), 32);
        let models = super::models().expect("GetRawInputDeviceList failed");
        assert!(
            models.iter().all(|&(vendor, _)| vendor != 0),
            "{models:04x?}"
        );
    }
}
