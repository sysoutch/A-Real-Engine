//! What Windows knows and Rust's own library does not ask: checksums, room on
//! a disk, and where the installer put the engine.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the installer calls the engine, as in `installer/real-engine.iss`.
const APP: &str = "{994E010A-CE74-4763-9A1A-8320861F4D9A}";

/// Who the installer installed the engine for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum For {
    Me,
    Everyone,
}

/// A program that opens no console window.
pub fn quietly(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// `curl`, which Windows, macOS and most Linux systems bring along, so the
/// editor needs no network library of its own.
pub fn curl() -> Command {
    // The one of Windows, and not whatever is called the same nearby.
    let own = std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("System32").join("curl.exe"))
        .filter(|path| cfg!(windows) && path.exists());
    let mut command = quietly(own.unwrap_or_else(|| "curl".into()));
    // No settings of the user's own: they could allow other servers.
    command.arg("--disable");
    command
}

/// The folder of this program.
pub fn own_folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

/// Whom the installer put this very program there for. `None` if it did not:
/// it was built from source, or its folder was copied.
pub fn installed() -> Option<For> {
    let own = own_folder()?;
    let app = APP.to_string();
    #[cfg(debug_assertions)]
    let app = std::env::var("REAL_TEST_APP").unwrap_or(app);
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{app}_is1");
    [For::Me, For::Everyone].into_iter().find(|whom| {
        registry(*whom, &key, "InstallLocation")
            .is_some_and(|place| real_mcp::same_folder(Path::new(&place), &own))
    })
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use super::For;

    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptHash(
            algorithm: *mut c_void,
            secret: *const u8,
            secret_size: u32,
            input: *const u8,
            input_size: u32,
            output: *mut u8,
            output_size: u32,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
        fn GetDiskFreeSpaceExW(
            folder: *const u16,
            free_for_user: *mut u64,
            size: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hive: *mut c_void,
            key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain([0]).collect()
    }

    pub fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
        /// `BCRYPT_SHA256_ALG_HANDLE`, known since Windows 10.
        const SHA256: usize = 0x41;
        let mut hash = [0; 32];
        let size = u32::try_from(bytes.len()).ok()?;
        // SAFETY: both pointers come with the sizes of what they point to,
        // and a hash without a key takes no secret.
        let result = unsafe {
            BCryptHash(
                SHA256 as *mut c_void,
                std::ptr::null(),
                0,
                bytes.as_ptr(),
                size,
                hash.as_mut_ptr(),
                hash.len() as u32,
            )
        };
        (result == 0).then_some(hash)
    }

    pub fn free_space(folder: &Path) -> Option<u64> {
        let folder = wide(folder.as_os_str());
        let mut free = 0;
        // SAFETY: the text ends with a zero, and the numbers that are not
        // wanted may be left out.
        let result = unsafe {
            GetDiskFreeSpaceExW(
                folder.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        (result != 0).then_some(free)
    }

    pub fn clock() -> (u16, u16) {
        // Year, month, day of the week, day, hour, minute, second, thousandths.
        let mut time = [0; 8];
        // SAFETY: a SYSTEMTIME is eight numbers of 16 bits.
        unsafe { GetLocalTime(&mut time) };
        (time[4], time[5])
    }

    pub fn registry(whom: For, key: &str, value: &str) -> Option<String> {
        const ONLY_TEXT: u32 = 2;
        let hive: i32 = match whom {
            For::Me => 0x8000_0001_u32 as i32,
            For::Everyone => 0x8000_0002_u32 as i32,
        };
        let (key, value) = (wide(key.as_ref()), wide(value.as_ref()));
        let mut text = [0u16; 1024];
        let mut size = std::mem::size_of_val(&text) as u32;
        // SAFETY: both names end with a zero, and `size` is that of `text`.
        let result = unsafe {
            RegGetValueW(
                hive as isize as *mut c_void,
                key.as_ptr(),
                value.as_ptr(),
                ONLY_TEXT,
                std::ptr::null_mut(),
                text.as_mut_ptr().cast(),
                &mut size,
            )
        };
        let end = text.iter().position(|letter| *letter == 0)?;
        (result == 0).then(|| String::from_utf16_lossy(&text[..end]))
    }
}

#[cfg(windows)]
use windows::{registry, sha256};

#[cfg(not(windows))]
fn registry(_: For, _: &str, _: &str) -> Option<String> {
    None
}

/// Only what the Windows installer installed can update itself, so nothing is
/// ever checked elsewhere.
#[cfg(not(windows))]
fn sha256(_: &[u8]) -> Option<[u8; 32]> {
    None
}

/// The time of the day here, such as 15:42.
pub fn clock() -> String {
    #[cfg(windows)]
    {
        let (hour, minute) = windows::clock();
        format!("{hour:02}:{minute:02}")
    }
    #[cfg(not(windows))]
    {
        let mut date = quietly("date");
        let output = date.arg("+%H:%M").stdout(Stdio::piped()).output();
        let text = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
        text.unwrap_or_default().trim().to_string()
    }
}

/// Bytes that are free on the disk of a folder. `None` if nobody knows.
pub fn free_space(folder: &Path) -> Option<u64> {
    #[cfg(debug_assertions)]
    if let Some(free) = std::env::var("REAL_TEST_FREE")
        .ok()
        .and_then(|t| t.parse().ok())
    {
        return Some(free);
    }
    #[cfg(windows)]
    return windows::free_space(folder);
    #[cfg(not(windows))]
    {
        let _ = folder;
        None
    }
}

/// The SHA-256 of something, as `latest.json` writes it.
pub fn hash_of(bytes: &[u8]) -> Option<String> {
    let hash = sha256(bytes)?;
    Some(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Opens a page in the browser.
pub fn open_page(address: &str) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(error) = Command::new(program).arg(address).spawn() {
        log::error!("could not open {address}: {error}");
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn windows_answers() {
        // The two examples of the standard.
        assert_eq!(
            hash_of(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hash_of(b"").unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert!(free_space(&std::env::temp_dir()).unwrap() > 0);
        let windows = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let root = registry(For::Everyone, windows, "SystemRoot").unwrap();
        assert!(Path::new(&root).exists(), "{root}");
        assert_eq!(registry(For::Me, windows, "not there"), None);
        // Tests run from a folder that no installer made.
        assert_eq!(installed(), None);
    }
}
