//! How much of the stack is left for JavaScript on computers.

/// How deep functions may call each other, in bytes. Browsers allow about as
/// much as the higher one. The lower one also fits where little is left: the
/// first thread of a program on Windows only has 1 MB.
pub(super) const MIN_STACK: usize = 256 << 10;
const MAX_STACK: usize = 2 << 20;

/// How much of the stack a script may use from here on. The engine needs the
/// rest for what scripts ask of it.
pub(super) fn room_to_call() -> usize {
    (stack_left() / 2).clamp(MIN_STACK, MAX_STACK)
}

#[cfg(windows)]
fn stack_left() -> usize {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
    }
    let (mut low, mut high) = (0, 0);
    // Safety: it only writes two numbers.
    unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
    (&raw const low as usize).saturating_sub(low)
}

#[cfg(target_os = "linux")]
fn stack_left() -> usize {
    let here = 0_u8;
    let (mut low, mut size) = (std::ptr::null_mut(), 0);
    // Safety: the attributes are made, read and given back here.
    unsafe {
        let mut about = std::mem::zeroed::<libc::pthread_attr_t>();
        if libc::pthread_getattr_np(libc::pthread_self(), &mut about) != 0 {
            return 0;
        }
        libc::pthread_attr_getstack(&about, &mut low, &mut size);
        libc::pthread_attr_destroy(&mut about);
    }
    (&raw const here as usize).saturating_sub(low as usize)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn stack_left() -> usize {
    0
}
