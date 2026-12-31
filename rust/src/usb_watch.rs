//! A single process-lifetime IOKit notification port on the AppKit run loop.
//! The callback drains its iterator and wakes the existing device worker.
//! No HID device is opened or read on this thread.
use core_foundation_sys::runloop::{CFRunLoopAddSource,CFRunLoopGetMain,CFRunLoopSourceRef,kCFRunLoopCommonModes};
use std::ffi::{c_char,c_void};

type Port = *mut c_void;
#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IONotificationPortCreate(main: u32) -> Port;
    fn IONotificationPortGetRunLoopSource(port: Port) -> CFRunLoopSourceRef;
    fn IONotificationPortDestroy(port: Port);
    fn IOServiceMatching(name: *const c_char) -> Port;
    fn IOServiceAddMatchingNotification(port: Port, kind: *const c_char, matching: Port,
        callback: extern "C" fn(Port,u32), context: Port, iterator: *mut u32) -> i32;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
}

fn drain(iter: u32) {
    unsafe {
        loop {
            let item = IOIteratorNext(iter);
            if item == 0 { break; }
            IOObjectRelease(item);
        }
    }
}

extern "C" fn changed(_: Port, iter: u32) {
    drain(iter);
    crate::menubar::signal_poll();
}

pub fn install() {
    unsafe {
        let port = IONotificationPortCreate(0);
        if port.is_null() { return; }
        let source = IONotificationPortGetRunLoopSource(port);
        if source.is_null() { IONotificationPortDestroy(port); return; }
        CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
        for kind in [c"IOServiceFirstMatch", c"IOServiceTerminate"] {
            let matching = IOServiceMatching(c"IOUSBHostDevice".as_ptr());
            if matching.is_null() { continue; }
            let mut iterator = 0;
            if IOServiceAddMatchingNotification(port,kind.as_ptr(),matching,changed,
                std::ptr::null_mut(),&mut iterator) == 0 {
                drain(iterator);
            }
        }
    }
}
