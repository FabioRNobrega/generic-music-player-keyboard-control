//! Hand-written bindings to the few macOS C / Objective-C APIs the agent uses.
//! All `unsafe` code of the macOS backend lives in this file.
//! Signatures follow the macOS SDK headers (HIToolbox, CoreGraphics,
//! CoreFoundation, objc runtime); see AGENTS.md.
#![allow(non_upper_case_globals, non_snake_case)]

use std::ffi::{c_char, c_void};
use std::ptr::null_mut;

pub type OSStatus = i32;
type Ptr = *mut c_void;

// ---------------------------------------------------------------- Carbon
pub type EventRef = Ptr;
pub type EventHandlerCallRef = Ptr;
pub type EventHandler = extern "C" fn(EventHandlerCallRef, EventRef, Ptr) -> OSStatus;

#[repr(C)]
struct EventTypeSpec {
    event_class: u32,
    event_kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct EventHotKeyID {
    pub signature: u32,
    pub id: u32,
}

const kEventClassKeyboard: u32 = u32::from_be_bytes(*b"keyb");
pub const kEventHotKeyPressed: u32 = 5;
pub const kEventHotKeyReleased: u32 = 6;
const kEventParamDirectObject: u32 = u32::from_be_bytes(*b"----");
const typeEventHotKeyID: u32 = u32::from_be_bytes(*b"hkid");
const kEventHotKeyNoOptions: u32 = 0;
const kEventHotKeyExclusive: u32 = 1;
pub const noErr: OSStatus = 0;
pub const eventNotHandledErr: OSStatus = -9874;
pub const eventHotKeyExistsErr: OSStatus = -9878;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> Ptr;
    fn InstallEventHandler(target: Ptr, handler: EventHandler, n: usize, list: *const EventTypeSpec, user: Ptr, out: *mut Ptr) -> OSStatus;
    fn RegisterEventHotKey(code: u32, mods: u32, id: EventHotKeyID, target: Ptr, options: u32, out: *mut Ptr) -> OSStatus;
    fn GetEventParameter(ev: EventRef, name: u32, ty: u32, out_ty: *mut u32, size: usize, out_size: *mut usize, data: Ptr) -> OSStatus;
    fn GetEventKind(ev: EventRef) -> u32;
    fn RunApplicationEventLoop();
}

/// Route hot-key pressed/released events of this process to `handler`.
pub fn install_hotkey_handler(handler: EventHandler) -> OSStatus {
    let specs = [
        EventTypeSpec { event_class: kEventClassKeyboard, event_kind: kEventHotKeyPressed },
        EventTypeSpec { event_class: kEventClassKeyboard, event_kind: kEventHotKeyReleased },
    ];
    unsafe { InstallEventHandler(GetApplicationEventTarget(), handler, specs.len(), specs.as_ptr(), null_mut(), null_mut()) }
}

/// Register one hot key; exclusive when `exclusive`. Returns the OSStatus.
pub fn register_hotkey(vk: u32, mods: u32, id: EventHotKeyID, exclusive: bool) -> OSStatus {
    let opts = if exclusive { kEventHotKeyExclusive } else { kEventHotKeyNoOptions };
    let mut out: Ptr = null_mut();
    unsafe { RegisterEventHotKey(vk, mods, id, GetApplicationEventTarget(), opts, &mut out) }
}

/// The hot-key id and event kind of a hot-key event.
pub fn hotkey_event(ev: EventRef) -> Option<(EventHotKeyID, u32)> {
    let mut id = EventHotKeyID::default();
    let size = std::mem::size_of::<EventHotKeyID>();
    let st = unsafe {
        GetEventParameter(ev, kEventParamDirectObject, typeEventHotKeyID, null_mut(), size, null_mut(), &mut id as *mut _ as Ptr)
    };
    (st == noErr).then(|| (id, unsafe { GetEventKind(ev) }))
}

/// Run the Carbon/CF event loop; does not return.
pub fn run_event_loop() {
    unsafe { RunApplicationEventLoop() }
}

// ---------------------------------------------------------- CoreGraphics
const kCGHIDEventTap: u32 = 0;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventPost(tap: u32, event: Ptr);
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
}

/// Whether this process may post events (Accessibility granted).
/// Note: the answer is cached for the life of the process, so a grant made
/// while the agent runs is not seen here; see `accessibility_trusted`.
pub fn post_access() -> bool {
    unsafe { CGPreflightPostEventAccess() }
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8; // Boolean
}

/// Live Accessibility check (not cached), used to notice a new grant.
pub fn accessibility_trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Ask for Accessibility; macOS shows its prompt the first time.
pub fn request_post_access() -> bool {
    unsafe { CGRequestPostEventAccess() }
}

// -------------------------------------------------------- CoreFoundation
pub type TimerRef = Ptr;
pub type TimerCallback = extern "C" fn(TimerRef, Ptr);

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopCommonModes: *const c_void;
    fn CFRunLoopGetCurrent() -> Ptr;
    fn CFAbsoluteTimeGetCurrent() -> f64;
    fn CFRunLoopTimerCreate(alloc: Ptr, fire: f64, interval: f64, flags: usize, order: isize, cb: TimerCallback, ctx: Ptr) -> TimerRef;
    fn CFRunLoopAddTimer(rl: Ptr, timer: TimerRef, mode: *const c_void);
    fn CFRunLoopTimerInvalidate(timer: TimerRef);
    fn CFRelease(cf: *const c_void);
}

/// Schedule `cb` after `delay` seconds, then every `interval` seconds.
pub fn add_timer(delay: f64, interval: f64, cb: TimerCallback) -> TimerRef {
    unsafe {
        let t = CFRunLoopTimerCreate(null_mut(), CFAbsoluteTimeGetCurrent() + delay, interval, 0, 0, cb, null_mut());
        CFRunLoopAddTimer(CFRunLoopGetCurrent(), t, kCFRunLoopCommonModes);
        t
    }
}

pub fn remove_timer(t: TimerRef) {
    if !t.is_null() {
        unsafe {
            CFRunLoopTimerInvalidate(t);
            CFRelease(t);
        }
    }
}

// ------------------------------------------------- Objective-C / AppKit
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Ptr;
    fn sel_registerName(name: *const c_char) -> Ptr;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> Ptr;
    fn objc_autoreleasePoolPop(pool: Ptr);
}

// Links AppKit so that the NSEvent class is available at runtime.
#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[repr(C)]
#[derive(Clone, Copy)]
struct NSPoint {
    x: f64,
    y: f64,
}

const NSEventTypeSystemDefined: u64 = 14;
const NX_SUBTYPE_AUX_CONTROL_BUTTONS: i16 = 8;

/// `[NSEvent keyRepeatDelay]` / `[NSEvent keyRepeatInterval]`, in seconds.
pub fn key_repeat() -> (f64, f64) {
    unsafe {
        let get: extern "C" fn(Ptr, Ptr) -> f64 = std::mem::transmute(objc_msgSend as *const ());
        let cls = objc_getClass(c"NSEvent".as_ptr());
        (get(cls, sel_registerName(c"keyRepeatDelay".as_ptr())), get(cls, sel_registerName(c"keyRepeatInterval".as_ptr())))
    }
}

/// Post one media key transition (`NX_KEYTYPE_*`), exactly like a hardware
/// media key: an NSSystemDefined event, subtype 8, posted at the HID tap.
/// The flags carry no modifier, so held ⌘/⌥ don't change its meaning.
pub fn post_media_key(nx: i32, down: bool) {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        type Make = extern "C" fn(Ptr, Ptr, u64, NSPoint, u64, f64, i64, Ptr, i16, i64, i64) -> Ptr;
        type GetCg = extern "C" fn(Ptr, Ptr) -> Ptr;
        let make: Make = std::mem::transmute(objc_msgSend as *const ());
        let get_cg: GetCg = std::mem::transmute(objc_msgSend as *const ());
        let state: i64 = if down { 0xA } else { 0xB };
        let event = make(
            objc_getClass(c"NSEvent".as_ptr()),
            sel_registerName(c"otherEventWithType:location:modifierFlags:timestamp:windowNumber:context:subtype:data1:data2:".as_ptr()),
            NSEventTypeSystemDefined,
            NSPoint { x: 0.0, y: 0.0 },
            (state as u64) << 8,
            0.0,
            0,
            null_mut(),
            NX_SUBTYPE_AUX_CONTROL_BUTTONS,
            (i64::from(nx) << 16) | (state << 8),
            -1,
        );
        if !event.is_null() {
            let cg = get_cg(event, sel_registerName(c"CGEvent".as_ptr()));
            if !cg.is_null() {
                CGEventPost(kCGHIDEventTap, cg);
            }
        }
        objc_autoreleasePoolPop(pool);
    }
}

// ------------------------------------------------------------- libSystem
extern "C" {
    fn getuid() -> u32;
}

pub fn uid() -> u32 {
    unsafe { getuid() }
}
