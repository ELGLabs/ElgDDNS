//! DPAPI with current-user scope and no interactive prompts.
use super::{Result, STORE, Secret};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use zeroize::{Zeroize, Zeroizing};

pub(super) fn protect(secret: &Secret) -> Result<Vec<u8>> {
    Ok(transform(secret.as_ref(), true)?.to_vec())
}

pub(super) fn recover(blob: &[u8]) -> Result<Secret> {
    let clear = transform(blob, false)?;
    Ok(Zeroizing::new(
        clear.as_slice().try_into().map_err(|_| STORE)?,
    ))
}

fn transform(input: &[u8], seal: bool) -> Result<Zeroizing<Vec<u8>>> {
    let data = CRYPT_INTEGER_BLOB {
        pbData: input.as_ptr().cast_mut(),
        cbData: input.len().try_into().map_err(|_| STORE)?,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: DPAPI only reads data during this call. On success it
    // allocates cbData bytes, to be released once with LocalFree.
    unsafe {
        let ok = if seal {
            CryptProtectData(&data, null(), null(), null(), null(), flags, &mut out)
        } else {
            CryptUnprotectData(&data, null_mut(), null(), null(), null(), flags, &mut out)
        };
        if ok == 0 || out.pbData.is_null() {
            return Err(STORE);
        }
        let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let result = Zeroizing::new(bytes.to_vec());
        bytes.zeroize();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}
