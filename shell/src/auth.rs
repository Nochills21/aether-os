//! Account authentication for the Aether lock screen.
//!
//! The lock screen is not a privacy curtain: it must prove that the person at
//! the keyboard is the account owner. Windows uses `LogonUserW` with the
//! interactive logon type. Linux uses the system PAM stack through the
//! `aether-shell` service, so the distribution's account policy applies and no
//! password is ever stored by Aether.
//!
//! Aether does not implement its own hash or password comparison. An empty
//! password is refused before the platform is called, and every platform error
//! is reported without saying whether the account exists.

use std::time::{Duration, Instant};

pub const MAX_FAILURES: u32 = 5;
pub const COOLDOWN: Duration = Duration::from_secs(30);

/// Failed-attempt throttle. Kept separate from the platform call so it can be
/// tested without touching a real account.
#[derive(Clone, Debug, Default)]
pub struct Attempts {
    failures: u32,
    blocked_until: Option<Instant>,
}

impl Attempts {
    pub fn remaining(&self, now: Instant) -> Option<u64> {
        self.blocked_until
            .filter(|until| *until > now)
            .map(|until| (until - now).as_secs() + 1)
    }

    pub fn record_failure(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        if self.failures % MAX_FAILURES == 0 {
            self.blocked_until = Some(now + COOLDOWN);
        }
    }

    pub fn reset(&mut self) {
        self.failures = 0;
        self.blocked_until = None;
    }

    pub fn failures(&self) -> u32 {
        self.failures
    }
}

/// Ask the operating system to verify the account password.
pub fn verify_account_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Enter your account password.".into());
    }
    platform::verify(password).map_err(|detail| {
        eprintln!("auth: {detail}");
        "The password did not match this account.".to_string()
    })
}

/// Whether the signed-in account has a usable password. `Some(false)` when
/// it is locked or empty (a fresh live session before setup sets one), so the
/// lock screen does not ask for a password that cannot exist. `None` when it
/// cannot be told.
pub fn account_has_password() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("passwd").arg("-S").output().ok()?;
        if !output.status.success() {
            return None;
        }
        return parse_passwd_status(&String::from_utf8_lossy(&output.stdout));
    }
    #[allow(unreachable_code)]
    None
}

/// Read the second field of `passwd -S`: P is a usable password, L locked,
/// NP none.
pub fn parse_passwd_status(text: &str) -> Option<bool> {
    match text.split_whitespace().nth(1)? {
        "P" | "PS" => Some(true),
        "L" | "LK" | "NP" => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
mod platform {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        LogonUserW, LOGON32_LOGON_INTERACTIVE, LOGON32_PROVIDER_DEFAULT,
    };

    fn wide(value: &str) -> Vec<u16> {
        Path::new(value).as_os_str().encode_wide().chain(Some(0)).collect()
    }

    pub fn verify(password: &str) -> Result<(), String> {
        let user = std::env::var("USERNAME").map_err(|_| "USERNAME is not set".to_string())?;
        let domain = std::env::var("USERDOMAIN").unwrap_or_else(|_| ".".to_string());
        if user.trim().is_empty() {
            return Err("USERNAME is empty".into());
        }
        let user = wide(&user);
        let domain = wide(&domain);
        let password = wide(password);
        let mut token: HANDLE = 0;
        let ok = unsafe {
            LogonUserW(
                user.as_ptr(),
                domain.as_ptr(),
                password.as_ptr(),
                LOGON32_LOGON_INTERACTIVE,
                LOGON32_PROVIDER_DEFAULT,
                &mut token,
            )
        };
        if ok == 0 {
            return Err(format!("LogonUserW failed: {}", std::io::Error::last_os_error()));
        }
        unsafe {
            CloseHandle(token);
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use libc::{c_char, c_int, c_void};
    use std::ffi::{CStr, CString};

    const PAM_SUCCESS: c_int = 0;
    const PAM_CONV_ERR: c_int = 19;
    const PAM_PROMPT_ECHO_OFF: c_int = 1;
    const PAM_PROMPT_ECHO_ON: c_int = 2;
    const PAM_ERROR_MSG: c_int = 3;
    const PAM_TEXT_INFO: c_int = 4;

    #[repr(C)]
    struct PamMessage {
        msg_style: c_int,
        msg: *const c_char,
    }

    #[repr(C)]
    struct PamResponse {
        resp: *mut c_char,
        resp_retcode: c_int,
    }

    #[repr(C)]
    struct PamConv {
        conv: Option<extern "C" fn(c_int, *mut *mut PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int>,
        appdata_ptr: *mut c_void,
    }

    #[repr(C)]
    struct PamHandle {
        _private: [u8; 0],
    }

    struct ConvData {
        user: CString,
        password: CString,
    }

    #[link(name = "pam")]
    extern "C" {
        fn pam_start(
            service_name: *const c_char,
            user: *const c_char,
            pam_conversation: *const PamConv,
            pamh: *mut *mut PamHandle,
        ) -> c_int;
        fn pam_authenticate(pamh: *mut PamHandle, flags: c_int) -> c_int;
        fn pam_end(pamh: *mut PamHandle, pam_status: c_int) -> c_int;
        fn pam_strerror(pamh: *mut PamHandle, errnum: c_int) -> *const c_char;
    }

    extern "C" fn conversation(
        num_msg: c_int,
        msg: *mut *mut PamMessage,
        resp: *mut *mut PamResponse,
        appdata: *mut c_void,
    ) -> c_int {
        if appdata.is_null() || msg.is_null() || resp.is_null() || num_msg <= 0 {
            return PAM_CONV_ERR;
        }
        let data = unsafe { &*(appdata as *const ConvData) };
        let messages = unsafe { std::slice::from_raw_parts(msg, num_msg as usize) };
        let responses = unsafe {
            libc::calloc(num_msg as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse
        };
        if responses.is_null() {
            return PAM_CONV_ERR;
        }
        unsafe {
            *resp = responses;
        }
        for (index, message) in messages.iter().enumerate() {
            let Some(message) = (unsafe { message.as_ref() }) else {
                return PAM_CONV_ERR;
            };
            let answer = match message.msg_style {
                PAM_PROMPT_ECHO_OFF => data.password.as_ptr(),
                PAM_PROMPT_ECHO_ON => data.user.as_ptr(),
                PAM_ERROR_MSG | PAM_TEXT_INFO => std::ptr::null(),
                _ => return PAM_CONV_ERR,
            };
            if !answer.is_null() {
                let copy = unsafe { libc::strdup(answer) };
                if copy.is_null() {
                    return PAM_CONV_ERR;
                }
                unsafe {
                    (*responses.add(index)).resp = copy;
                }
            }
        }
        PAM_SUCCESS
    }

    pub fn verify(password: &str) -> Result<(), String> {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .map_err(|_| "USER and LOGNAME are not set".to_string())?;
        let service = CString::new("aether-shell").expect("static service name");
        let user_c = CString::new(user).map_err(|_| "USER contains a NUL byte".to_string())?;
        let password_c =
            CString::new(password).map_err(|_| "Password contains a NUL byte".to_string())?;
        let mut data = ConvData { user: user_c, password: password_c };
        let conversation = PamConv {
            conv: Some(conversation),
            appdata_ptr: &mut data as *mut ConvData as *mut c_void,
        };
        let mut handle: *mut PamHandle = std::ptr::null_mut();
        let started = unsafe {
            pam_start(service.as_ptr(), data.user.as_ptr(), &conversation, &mut handle)
        };
        if started != PAM_SUCCESS || handle.is_null() {
            return Err(format!("pam_start failed: {started}"));
        }
        let status = unsafe { pam_authenticate(handle, 0) };
        let detail = unsafe {
            let raw = pam_strerror(handle, status);
            if raw.is_null() {
                format!("pam_authenticate failed: {status}")
            } else {
                format!(
                    "pam_authenticate failed: {status}: {}",
                    CStr::from_ptr(raw).to_string_lossy()
                )
            }
        };
        unsafe {
            pam_end(handle, status);
        }
        if status == PAM_SUCCESS {
            Ok(())
        } else {
            Err(detail)
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    pub fn verify(_password: &str) -> Result<(), String> {
        Err("account authentication is not available on this platform".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwd_status_is_read() {
        assert_eq!(parse_passwd_status("aether P 12/20/2026 0 99999 7 -1"), Some(true));
        assert_eq!(parse_passwd_status("aether L 12/20/2026 0 99999 7 -1"), Some(false));
        assert_eq!(parse_passwd_status("aether NP 12/20/2026 0 99999 7 -1"), Some(false));
        assert_eq!(parse_passwd_status(""), None);
    }

    #[test]
    fn an_empty_password_is_refused_before_any_platform_call() {
        assert!(verify_account_password("").is_err());
    }

    #[test]
    fn five_failures_create_a_cooldown_and_success_resets_it() {
        let now = Instant::now();
        let mut attempts = Attempts::default();
        for _ in 0..MAX_FAILURES - 1 {
            attempts.record_failure(now);
            assert!(attempts.remaining(now).is_none());
        }
        attempts.record_failure(now);
        assert!(attempts.remaining(now).is_some());
        assert!(attempts.remaining(now + COOLDOWN + Duration::from_secs(1)).is_none());
        attempts.reset();
        assert_eq!(attempts.failures(), 0);
        assert!(attempts.remaining(now).is_none());
    }

    #[test]
    fn attempts_do_not_block_before_the_threshold() {
        // Do not call the real account API in the test gate: repeated wrong
        // passwords can trigger the host account's lockout policy. The
        // platform path was checked once by hand with a wrong password.
        let now = Instant::now();
        let mut attempts = Attempts::default();
        attempts.record_failure(now);
        assert_eq!(attempts.failures(), 1);
        assert!(attempts.remaining(now).is_none());
    }
}
