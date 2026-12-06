//! Windows Data Protection API for workstation and QR secret keys.

pub fn dpapi_encrypt(data: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "windows")]
    {
        protect_windows(data, false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("DPAPI is Windows-only; plaintext key storage is not permitted".into())
    }
}

pub fn dpapi_decrypt(data: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "windows")]
    {
        protect_windows(data, true)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("DPAPI is Windows-only; plaintext key storage is not permitted".into())
    }
}

#[cfg(target_os = "windows")]
fn protect_windows(data: &[u8], decrypt: bool) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::PCWSTR;
    use zeroize::Zeroize;

    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).map_err(|_| "DPAPI input is too large.")?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();

    // DPAPI reads the input and allocates an output buffer owned by LocalFree.
    unsafe {
        if decrypt {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    }
    .map_err(|err| {
        format!(
            "Windows could not {} local key material: {err}",
            if decrypt { "decrypt" } else { "encrypt" }
        )
    })?;

    if output.pbData.is_null() {
        return Err("Windows returned no DPAPI output buffer.".into());
    }

    // Windows guarantees that the buffer spans cbData bytes after success.
    unsafe {
        let buffer = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let bytes = buffer.to_vec();
        buffer.zeroize();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(bytes)
    }
}

#[cfg(all(test, target_os = "windows"))]
#[test]
fn windows_dpapi_protects_and_restores_key_material() {
    let original = [42; 32];
    let encrypted = dpapi_encrypt(&original).expect("protect key");
    assert_ne!(encrypted, original);
    assert_eq!(dpapi_decrypt(&encrypted).expect("restore key"), original);
    assert!(dpapi_decrypt(&[0; 16]).is_err());
}
