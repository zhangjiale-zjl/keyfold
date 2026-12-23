//! Authenticated encryption with fixed, versioned KDF costs.
//! None of the sizes used for key derivation come from untrusted files.
use super::{Error, Result};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::{AeadInOut, KeyInit, XChaCha20Poly1305};
use std::{
    ops::{Deref, DerefMut},
    ptr::{NonNull, null},
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualLock,
    VirtualUnlock,
};
use zeroize::{Zeroize, Zeroizing};

pub(super) const SALT_SIZE: usize = 16;
pub(super) const NONCE_SIZE: usize = 24;
pub(super) const TAG_SIZE: usize = 16;
pub(super) const KEY_SIZE: usize = 32;
const MEMORY_KIB: u32 = 32 * 1024;
const PASSES: u32 = 3;
const LANES: u32 = 1;

pub(super) type Salt = [u8; SALT_SIZE];
pub(super) type Nonce = [u8; NONCE_SIZE];
/// Session keys live in individually allocated, non-pageable memory. Moving
/// the owner never moves or copies the key. The OS rounds the allocation up to
/// a page, so locking or unlocking one key cannot affect another allocation.
pub(super) struct Key(NonNull<[u8; KEY_SIZE]>);

impl Key {
    pub fn allocate() -> Result<Self> {
        // SAFETY: VirtualAlloc commits zeroed read/write memory. On failure
        // to pin the page we release it before writing any key material.
        unsafe {
            let page = VirtualAlloc(null(), KEY_SIZE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            let pointer = NonNull::new(page.cast::<[u8; KEY_SIZE]>()).ok_or(Error::Memory)?;
            if VirtualLock(page, KEY_SIZE) == 0 {
                VirtualFree(page, 0, MEM_RELEASE);
                return Err(Error::Memory);
            }
            Ok(Self(pointer))
        }
    }
}

impl Deref for Key {
    type Target = [u8; KEY_SIZE];

    fn deref(&self) -> &Self::Target {
        // SAFETY: only this type owns the page, released exclusively on drop.
        unsafe { self.0.as_ref() }
    }
}

impl DerefMut for Key {
    fn deref_mut(&mut self) -> &mut Self::Target {
        // SAFETY: exclusive access follows from the unique mutable borrow.
        unsafe { self.0.as_mut() }
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        self.deref_mut().zeroize();
        let page = self.0.as_ptr().cast();
        // SAFETY: the page is still pinned, has no outstanding borrows and
        // was allocated with VirtualAlloc. MEM_RELEASE takes a zero size.
        unsafe {
            VirtualUnlock(page, KEY_SIZE);
            VirtualFree(page, 0, MEM_RELEASE);
        }
    }
}

pub(super) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
    Ok(bytes)
}

pub(super) fn new_key() -> Result<Key> {
    let mut key = Key::allocate()?;
    getrandom::fill(key.as_mut()).map_err(|_| Error::Random)?;
    Ok(key)
}

pub(super) fn derive(password: &str, salt: &Salt) -> Result<Key> {
    let params = Params::new(MEMORY_KIB, PASSES, LANES, Some(KEY_SIZE)).map_err(|_| Error::Crypto)?;
    // The library's allocator does not erase the full scratch area on release.
    let mut memory = Zeroizing::new(Vec::new());
    let count = params.block_count();
    memory.try_reserve_exact(count).map_err(|_| Error::Memory)?;
    memory.resize(count, Block::new());
    let mut key = Key::allocate()?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(password.as_bytes(), salt, key.as_mut(), memory.as_mut_slice())
        .map_err(|_| Error::Crypto)?;
    Ok(key)
}

pub(super) fn seal(key: &Key, nonce: &Nonce, aad: &[u8], buf: &mut Vec<u8>) -> Result<()> {
    XChaCha20Poly1305::new((&**key).into())
        .encrypt_in_place(nonce.into(), aad, buf)
        .map_err(|_| Error::Crypto)
}

pub(super) fn open(key: &Key, nonce: &Nonce, aad: &[u8], ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let mut buf = Zeroizing::new(ciphertext.to_vec());
    XChaCha20Poly1305::new((&**key).into())
        .decrypt_in_place(nonce.into(), aad, &mut *buf)
        .map_err(|_| Error::Authentication)?;
    Ok(buf)
}
