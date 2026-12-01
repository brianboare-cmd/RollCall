//! DPAPI Helper Module for RollCall.
//!
//! Provides Windows Data Protection API (DPAPI) bindings for protecting
//! private key material at rest. Uses direct FFI calls to crypt32.dll
//! to avoid heavy dependency on the full `windows` crate.
//!
//! On non-Windows platforms, these are no-ops (plaintext base64).
//! Production deployments on non-Windows should use OS keychain or equivalent.

/// Encrypt data using Windows DPAPI (CryptProtectData).
/// On non-Windows platforms, returns an error — plaintext storage is not
/// acceptable for production key material.
pub fn dpapi_encrypt(data: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "windows")]
    {
        dpapi_encrypt_windows(data)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("DPAPI is Windows-only; plaintext key storage is not permitted".to_string())
    }
}

/// Decrypt data using Windows DPAPI (CryptUnprotectData).
/// On non-Windows platforms, returns an error.
pub fn dpapi_decrypt(data: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "windows")]
    {
        dpapi_decrypt_windows(data)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("DPAPI is Windows-only; plaintext key storage is not permitted".to_string())
    }
}

#[cfg(target_os = "windows")]
use std::ptr;

#[cfg(target_os = "windows")]
#[link(name = "crypt32")]
unsafe extern "system" {
    fn CryptProtectData(
        pDataIn: *mut DATA_BLOB,
        pszDataDescr: *const u16,
        pOptionalEntropy: *mut DATA_BLOB,
        pvReserved: *mut c_void,
        dwFlags: u32,
        pDataOut: *mut DATA_BLOB,
    ) -> i32;

    fn CryptUnprotectData(
        pDataIn: *mut DATA_BLOB,
        ppszDataDescr: *mut *mut u16,
        pOptionalEntropy: *mut DATA_BLOB,
        pvReserved: *mut c_void,
        dwFlags: u32,
        pDataOut: *mut DATA_BLOB,
    ) -> i32;

    fn LocalFree(hMem: *mut c_void) -> i32;
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct DATA_BLOB {
    cbData: u32,
    pbData: *mut u8,
}

#[cfg(target_os = "windows")]
type c_void = std::ffi::c_void;

#[cfg(target_os = "windows")]
fn dpapi_encrypt_windows(data: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut data_in = DATA_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut data_out = DATA_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        let result = CryptProtectData(
            &mut data_in,
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            0,
            &mut data_out,
        );

        if result == 0 {
            return Err("CryptProtectData failed".to_string());
        }

        let decrypted = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize)
            .to_vec();

        // Zeroize the plaintext buffer before freeing it
        zeroize::Zeroize::zeroize(std::slice::from_raw_parts_mut(
            data_out.pbData,
            data_out.cbData as usize,
        ));

        LocalFree(data_out.pbData as *mut c_void);

        Ok(decrypted)
    }
}

#[cfg(target_os = "windows")]
fn dpapi_decrypt_windows(data: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut data_in = DATA_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut data_out = DATA_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        let result = CryptUnprotectData(
            &mut data_in,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            0,
            &mut data_out,
        );

        if result == 0 {
            return Err("CryptUnprotectData failed".to_string());
        }

        let decrypted = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize)
            .to_vec();

        // Zeroize the plaintext buffer before freeing it
        zeroize::Zeroize::zeroize(std::slice::from_raw_parts_mut(
            data_out.pbData,
            data_out.cbData as usize,
        ));

        LocalFree(data_out.pbData as *mut c_void);

        Ok(decrypted)
    }
}

#[cfg(not(target_os = "windows"))]
fn dpapi_encrypt_windows(_data: &[u8]) -> Result<Vec<u8>, String> {
    unreachable!()
}

#[cfg(not(target_os = "windows"))]
fn dpapi_decrypt_windows(_data: &[u8]) -> Result<Vec<u8>, String> {
    unreachable!()
}
