use std::path::Path;

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use windows::core::{PCWSTR, PWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, HLOCAL, LocalFree, HANDLE, LUID, WIN32_ERROR};
#[cfg(windows)]
use windows::Win32::Security::Authorization::{
    SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W, GRANT_ACCESS,
    NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_USER, TRUSTEE_W,
};
#[cfg(windows)]
use windows::Win32::Security::{
    AdjustTokenPrivileges, CreateWellKnownSid, GetTokenInformation, LookupPrivilegeValueW,
    TokenElevation, TokenUser, WinBuiltinAdministratorsSid, ACL, DACL_SECURITY_INFORMATION,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSID, SE_PRIVILEGE_ENABLED,
    SUB_CONTAINERS_AND_OBJECTS_INHERIT, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES,
    TOKEN_QUERY, TOKEN_USER,
};
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    FILE_ALL_ACCESS, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::paths::{to_extended_path, to_wide_null};

#[cfg(windows)]
const GENERIC_ALL_MASK: u32 =
    0x1000_0000 | FILE_ALL_ACCESS.0 | FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0 | FILE_GENERIC_EXECUTE.0;

#[cfg(windows)]
pub fn is_process_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        let _ = CloseHandle(token);
        ok.is_ok() && elevation.TokenIsElevated != 0
    }
}

#[cfg(windows)]
pub fn enable_privileges() {
    let priv_names = [
        "SeTakeOwnershipPrivilege",
        "SeRestorePrivilege",
        "SeBackupPrivilege",
        "SeSecurityPrivilege",
        "SeDebugPrivilege",
    ];
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .is_err()
        {
            return;
        }
        for name in priv_names {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let mut luid = LUID::default();
            if LookupPrivilegeValueW(PCWSTR::null(), PCWSTR(wide.as_ptr()), &mut luid).is_ok() {
                let mut tp = TOKEN_PRIVILEGES {
                    PrivilegeCount: 1,
                    ..Default::default()
                };
                tp.Privileges[0].Luid = luid;
                tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
                let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
            }
        }
        let _ = CloseHandle(token);
    }
}

#[cfg(windows)]
fn get_current_user_sid_buffer() -> Result<Vec<u8>, String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
            .map_err(|e| format!("打开进程令牌失败: {e}"))?;
        let mut len: u32 = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        if len == 0 {
            let _ = CloseHandle(token);
            return Err("无法读取 TokenUser 缓冲区长度".to_string());
        }
        let mut buf = vec![0u8; len as usize];
        let res = GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut c_void),
            len,
            &mut len,
        );
        let _ = CloseHandle(token);
        res.map_err(|e| format!("获取当前用户 SID 失败: {e}"))?;
        Ok(buf)
    }
}

#[cfg(windows)]
fn get_admins_sid_buffer() -> Result<Vec<u8>, String> {
    unsafe {
        let mut len: u32 = 128;
        let mut buf = vec![0u8; len as usize];
        CreateWellKnownSid(
            WinBuiltinAdministratorsSid,
            PSID::default(),
            PSID(buf.as_mut_ptr() as *mut c_void),
            &mut len,
        )
        .map_err(|e| format!("创建 Administrators SID 失败: {e}"))?;
        Ok(buf)
    }
}

#[cfg(windows)]
pub fn repair_item_permissions(path: &Path) -> Result<(), String> {
    enable_privileges();

    let ext = to_extended_path(path);
    let mut wide_path = to_wide_null(ext.as_os_str());
    let path_pwstr = PWSTR(wide_path.as_mut_ptr());

    let user_buf = get_current_user_sid_buffer()?;
    let user_sid = unsafe { (*(user_buf.as_ptr() as *const TOKEN_USER)).User.Sid };
    let admins_buf = get_admins_sid_buffer()?;
    let admins_sid = PSID(admins_buf.as_ptr() as *mut c_void);

    // 1. Best-effort take ownership (administrators if elevated, otherwise current user)
    let target_owner = if is_process_elevated() {
        admins_sid
    } else {
        user_sid
    };
    let _owner_err: WIN32_ERROR = unsafe {
        SetNamedSecurityInfoW(
            path_pwstr,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            target_owner,
            PSID::default(),
            None,
            None,
        )
    };

    // 2. Build clean protected DACL granting Full Control to both current user and Administrators
    let ea = [
        EXPLICIT_ACCESS_W {
            grfAccessPermissions: GENERIC_ALL_MASK,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: std::ptr::null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_USER,
                ptstrName: PWSTR(user_sid.0 as *mut u16),
            },
        },
        EXPLICIT_ACCESS_W {
            grfAccessPermissions: GENERIC_ALL_MASK,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: std::ptr::null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_USER,
                ptstrName: PWSTR(admins_sid.0 as *mut u16),
            },
        },
    ];

    let mut new_dacl: *mut ACL = std::ptr::null_mut();
    let acl_err = unsafe { SetEntriesInAclW(Some(&ea), None, &mut new_dacl) };
    if acl_err.0 != 0 {
        return Err(format!("构造 ACL 失败 (Win32={})", acl_err.0));
    }

    let set_err = unsafe {
        SetNamedSecurityInfoW(
            path_pwstr,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            PSID::default(),
            PSID::default(),
            Some(new_dacl as *const ACL),
            None,
        )
    };

    if !new_dacl.is_null() {
        unsafe {
            let _ = LocalFree(HLOCAL(new_dacl as *mut c_void));
        }
    }

    if set_err.0 != 0 {
        return Err(format!("写入 NTFS 权限失败 (Win32={})", set_err.0));
    }
    Ok(())
}

#[cfg(all(test, windows))]
pub(crate) fn apply_deny_all_for_test(path: &Path) -> Result<(), String> {
    use windows::Win32::Security::Authorization::DENY_ACCESS;

    let ext = to_extended_path(path);
    let mut wide_path = to_wide_null(ext.as_os_str());
    let user_buf = get_current_user_sid_buffer()?;
    let user_sid = unsafe { (*(user_buf.as_ptr() as *const TOKEN_USER)).User.Sid };

    let ea = [EXPLICIT_ACCESS_W {
        grfAccessPermissions: GENERIC_ALL_MASK,
        grfAccessMode: DENY_ACCESS,
        grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_USER,
            ptstrName: PWSTR(user_sid.0 as *mut u16),
        },
    }];

    let mut deny_dacl: *mut ACL = std::ptr::null_mut();
    let acl_err = unsafe { SetEntriesInAclW(Some(&ea), None, &mut deny_dacl) };
    if acl_err.0 != 0 {
        return Err(format!("构造测试拒绝 ACL 失败: {}", acl_err.0));
    }
    let set_err = unsafe {
        SetNamedSecurityInfoW(
            PWSTR(wide_path.as_mut_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            PSID::default(),
            PSID::default(),
            Some(deny_dacl as *const ACL),
            None,
        )
    };
    if !deny_dacl.is_null() {
        unsafe {
            let _ = LocalFree(HLOCAL(deny_dacl as *mut c_void));
        }
    }
    if set_err.0 != 0 {
        return Err(format!("应用测试拒绝 ACL 失败: {}", set_err.0));
    }
    Ok(())
}
