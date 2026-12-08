//! The text the user selected on screen, for "ye message ticket bana ke Anubhav ko assign kar do".
//! Read on this laptop and kept in memory only for the handoff it belongs to.

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CStr, CString, c_void};
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    type CFTypeRef = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(element: CFTypeRef, attribute: CFTypeRef, value: *mut CFTypeRef) -> i32;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateKeyboardEvent(source: CFTypeRef, key: u16, down: bool) -> CFTypeRef;
    fn CGEventSetFlags(event: CFTypeRef, flags: u64);
    fn CGEventPost(tap: u32, event: CFTypeRef);
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: CFTypeRef, s: *const i8, encoding: u32) -> CFTypeRef;
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFStringGetLength(s: CFTypeRef) -> isize;
    fn CFStringGetMaximumSizeForEncoding(len: isize, encoding: u32) -> isize;
    fn CFStringGetCString(s: CFTypeRef, buf: *mut i8, size: isize, encoding: u32) -> bool;
    fn CFRelease(cf: CFTypeRef);
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const i8) -> *mut c_void;
    fn sel_registerName(name: *const i8) -> *mut c_void;
    fn objc_msgSend();
}

const UTF8: u32 = 0x0800_0100;

/// Accessibility permission (System Settings › Privacy & Security › Accessibility). Needed both to
/// read another app's selection and to send it ⌘C.
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub fn open_settings() {
    let _ = Command::new("open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility").spawn();
}

unsafe fn attr(element: CFTypeRef, name: &str) -> Option<CFTypeRef> {
    let name = CString::new(name).ok()?;
    unsafe {
        let key = CFStringCreateWithCString(std::ptr::null(), name.as_ptr(), UTF8);
        let mut value: CFTypeRef = std::ptr::null();
        let err = AXUIElementCopyAttributeValue(element, key, &mut value);
        CFRelease(key);
        (err == 0 && !value.is_null()).then_some(value)
    }
}

unsafe fn string(value: CFTypeRef) -> Option<String> {
    unsafe {
        if CFGetTypeID(value) != CFStringGetTypeID() {
            return None;
        }
        let size = CFStringGetMaximumSizeForEncoding(CFStringGetLength(value), UTF8) + 1;
        let mut buf = vec![0i8; size as usize];
        CFStringGetCString(value, buf.as_mut_ptr(), size, UTF8).then(|| CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
    }
}

fn clean(s: String) -> Option<String> {
    Some(s.trim().to_string()).filter(|s| !s.is_empty())
}

/// The focused app's selection through Accessibility. No side effects; works in native apps and
/// most browsers, not in many Electron apps.
pub fn selected() -> Option<String> {
    unsafe {
        let sys = AXUIElementCreateSystemWide();
        AXUIElementSetMessagingTimeout(sys, 0.3); // a hung app must not hang the hotkey
        let focused = attr(sys, "AXFocusedUIElement");
        CFRelease(sys);
        let focused = focused?;
        let text = attr(focused, "AXSelectedText");
        CFRelease(focused);
        let text = text?;
        let s = string(text);
        CFRelease(text);
        clean(s?)
    }
}

pub fn clipboard() -> Option<String> {
    let out = Command::new("pbpaste").output().ok()?;
    clean(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn set_clipboard(text: &str) {
    if let Ok(mut c) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
        if let Some(mut stdin) = c.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = c.wait();
    }
}

/// ⌘ + the key with this virtual key code, to the focused app.
fn command_key(code: u16) {
    unsafe {
        for down in [true, false] {
            let ev = CGEventCreateKeyboardEvent(std::ptr::null(), code, down);
            CGEventSetFlags(ev, 1 << 20); // command only, whatever the user still holds
            CGEventPost(0, ev); // HID tap
            CFRelease(ev);
        }
    }
}

/// Types `text` where the cursor is, by pasting it; the clipboard's earlier text is put back.
// ponytail: only text is restored, same as copy_selection.
pub fn paste(text: &str) {
    let before = clipboard();
    set_clipboard(text);
    command_key(9); // kVK_ANSI_V
    // the target app reads the clipboard when it handles ⌘V, so give it a moment first
    std::thread::sleep(Duration::from_millis(250));
    if let Some(b) = before {
        set_clipboard(&b);
    }
}

fn change_count() -> isize {
    unsafe {
        let send: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let count: unsafe extern "C" fn(*mut c_void, *mut c_void) -> isize = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let pb = send(objc_getClass(c"NSPasteboard".as_ptr()), sel_registerName(c"generalPasteboard".as_ptr()));
        count(pb, sel_registerName(c"changeCount".as_ptr()))
    }
}

/// ⌘C into the focused app, for apps whose selection Accessibility can't see. The clipboard's
/// earlier text is put back.
// ponytail: only text is restored; an image that was on the clipboard is replaced by the copy.
pub fn copy_selection() -> Option<String> {
    let before = clipboard();
    let n = change_count();
    command_key(8); // kVK_ANSI_C
    let t = Instant::now();
    while change_count() == n {
        if t.elapsed() > Duration::from_millis(400) {
            return None; // nothing was selected
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let copied = clipboard();
    if let Some(b) = before {
        set_clipboard(&b);
    }
    copied
}
}

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const VK_CONTROL: u16 = 0x11;
    const VK_C: u16 = 0x43;
    const VK_V: u16 = 0x56;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    union InputUnion {
        mi: MouseInput,
        ki: KeybdInput,
    }

    #[repr(C)]
    struct Input {
        r#type: u32,
        u: InputUnion,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
        fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
        fn GetClipboardSequenceNumber() -> u32;
        fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
        fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    fn clean(s: String) -> Option<String> {
        Some(s.trim().to_string()).filter(|s| !s.is_empty())
    }

    pub fn trusted() -> bool {
        true
    }

    pub fn open_settings() {}

    pub fn selected() -> Option<String> {
        None
    }

    pub fn clipboard() -> Option<String> {
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let h = GetClipboardData(CF_UNICODETEXT);
            let text = if !h.is_null() {
                let ptr = GlobalLock(h) as *const u16;
                let s = if !ptr.is_null() {
                    let mut len = 0;
                    while *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    let res = String::from_utf16_lossy(slice);
                    GlobalUnlock(h);
                    Some(res)
                } else {
                    None
                };
                s
            } else {
                None
            };
            CloseClipboard();
            text.and_then(clean)
        }
    }

    pub fn set_clipboard(text: &str) {
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        let bytes = wide.len() * std::mem::size_of::<u16>();
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return;
            }
            EmptyClipboard();
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if !h.is_null() {
                let ptr = GlobalLock(h) as *mut u16;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                    GlobalUnlock(h);
                    if SetClipboardData(CF_UNICODETEXT, h).is_null() {
                        GlobalFree(h);
                    }
                } else {
                    GlobalFree(h);
                }
            }
            CloseClipboard();
        }
    }

    fn ctrl_key(vk: u16) {
        let key = |w_vk: u16, dw_flags: u32| Input {
            r#type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput { w_vk, w_scan: 0, dw_flags, time: 0, dw_extra_info: 0 },
            },
        };
        let inputs = [
            key(VK_CONTROL, 0),
            key(vk, 0),
            key(vk, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        unsafe {
            SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<Input>() as i32);
        }
    }

    pub fn paste(text: &str) {
        let before = clipboard();
        set_clipboard(text);
        ctrl_key(VK_V);
        std::thread::sleep(Duration::from_millis(250));
        if let Some(b) = before {
            set_clipboard(&b);
        }
    }

    pub fn copy_selection() -> Option<String> {
        let before = clipboard();
        let n = unsafe { GetClipboardSequenceNumber() };
        ctrl_key(VK_C);
        let t = Instant::now();
        while unsafe { GetClipboardSequenceNumber() } == n {
            if t.elapsed() > Duration::from_millis(400) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let copied = clipboard();
        if let Some(b) = before {
            set_clipboard(&b);
        }
        copied
    }
}

pub use platform::{clipboard, copy_selection, open_settings, paste, selected, set_clipboard, trusted};

#[cfg(test)]
mod tests {
    #[test]
    fn clean_trims_and_drops_empty() {
        assert_eq!(super::platform::clean("  hello  ".into()), Some("hello".into()));
        assert_eq!(super::platform::clean("   \n\t ".into()), None);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_screen_defaults() {
        assert!(super::trusted());
        assert_eq!(super::selected(), None);
    }
}
