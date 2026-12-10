// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 assembler-0

use crate::{
    device::CssDeviceInfo,
    object::{Handle, ObjectType},
};

pub const MANIFEST_BYTES: usize = 4096;
pub const HEADER_BYTES: usize = 32;
pub const GRANT_BYTES: usize = 16;
pub const MAX_GRANTS: usize = (MANIFEST_BYTES - HEADER_BYTES) / GRANT_BYTES;
const VERSION: u64 = 1;
const IPL_CSS_MAGIC: &[u8; 8] = b"AFNIPLC1";
pub const IPL_DEVICE_BYTES: usize = 24;
pub const MAX_GRANTS_WITH_IPL_DEVICE: usize =
    (MANIFEST_BYTES - HEADER_BYTES - IPL_DEVICE_BYTES) / GRANT_BYTES;

/// IPL endpoint identity. Acquiring it still requires DeviceInventory authority.
///
/// A v1 manifest can append a 24-byte record after its counted grants.
/// The record contains the eight-byte ASCII tag AFNIPLC1, then big-endian
/// device type (u16), device number (u16), CSS inventory ID (u32), path
/// masks as in CssDeviceInfo::words (u32), and four reserved zero bytes.
/// Earlier consumers can still read the v1 header and grants.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IplDevice {
    /// Legacy manifest, non-CSS IPL, or no usable CSS identity in the handoff.
    Unavailable,
    Css {
        /// Loader-reported device type, such as 0x3390.
        device_type: u16,
        device: CssDeviceInfo,
    },
}

impl IplDevice {
    /// Encode the optional record immediately after the counted grants.
    pub fn encode(self) -> Option<[u8; IPL_DEVICE_BYTES]> {
        let Self::Css {
            device_type,
            device,
        } = self
        else {
            return None;
        };
        let [id, number, paths] = device.words();
        let mut bytes = [0; IPL_DEVICE_BYTES];
        bytes[..8].copy_from_slice(IPL_CSS_MAGIC);
        bytes[8..10].copy_from_slice(&device_type.to_be_bytes());
        bytes[10..12].copy_from_slice(&(number as u16).to_be_bytes());
        bytes[12..16].copy_from_slice(&(id as u32).to_be_bytes());
        bytes[16..20].copy_from_slice(&(paths as u32).to_be_bytes());
        Some(bytes)
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let bytes = bytes.first_chunk::<IPL_DEVICE_BYTES>()?;
        if &bytes[..8] != IPL_CSS_MAGIC || bytes[20..] != [0; 4] {
            return None;
        }
        let device_type = u16::from_be_bytes(bytes[8..10].try_into().ok()?);
        let number = u16::from_be_bytes(bytes[10..12].try_into().ok()?);
        let id = u32::from_be_bytes(bytes[12..16].try_into().ok()?);
        let paths = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        Some(Self::Css {
            device_type,
            device: CssDeviceInfo::from_words([id.into(), number.into(), paths.into()])?,
        })
    }
}

/// Root image envelope followed by one detached Ed25519 signature and the
/// exact ELF bytes the signature covers.
pub const SIGNED_ROOT_MAGIC: &[u8; 8] = b"AFNROOT1";
pub const ROOT_SIGNATURE_BYTES: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Header {
    pub cpu: u16,
    pub grant_count: u16,
    pub first_vacant: u32,
    pub vacant_count: u32,
}

impl Header {
    pub fn encode(self) -> [u8; HEADER_BYTES] {
        let mut bytes = [0; HEADER_BYTES];
        bytes[0..8].copy_from_slice(&VERSION.to_be_bytes());
        bytes[8..16].copy_from_slice(&u64::from(self.cpu).to_be_bytes());
        bytes[16..24].copy_from_slice(&u64::from(self.grant_count).to_be_bytes());
        bytes[24..28].copy_from_slice(&self.first_vacant.to_be_bytes());
        bytes[28..32].copy_from_slice(&self.vacant_count.to_be_bytes());
        bytes
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Grant {
    kind: u64,
    pub handle: Handle,
}

impl Grant {
    pub const fn new(kind: ObjectType, handle: Handle) -> Self {
        Self {
            kind: kind as u64,
            handle,
        }
    }

    pub const fn kind(self) -> Option<ObjectType> {
        ObjectType::from_raw(self.kind)
    }

    pub fn encode(self) -> [u8; GRANT_BYTES] {
        let mut bytes = [0; GRANT_BYTES];
        bytes[..8].copy_from_slice(&self.kind.to_be_bytes());
        bytes[8..].copy_from_slice(&self.handle.raw().to_be_bytes());
        bytes
    }
}

pub struct Manifest<'a> {
    pub header: Header,
    entries: &'a [[u8; GRANT_BYTES]],
    ipl_device: IplDevice,
}

impl<'a> Manifest<'a> {
    pub fn parse(bytes: &'a [u8; MANIFEST_BYTES]) -> Option<Self> {
        let (header, entries) = bytes.split_first_chunk::<HEADER_BYTES>()?;
        if read_u64(header, 0) != VERSION {
            return None;
        }
        let header = Header {
            cpu: u16::try_from(read_u64(header, 8)).ok()?,
            grant_count: u16::try_from(read_u64(header, 16)).ok()?,
            first_vacant: u32::from_be_bytes(header[24..28].try_into().ok()?),
            vacant_count: u32::from_be_bytes(header[28..32].try_into().ok()?),
        };
        header.first_vacant.checked_add(header.vacant_count)?;
        let (entries, trailer) =
            entries.split_at_checked(usize::from(header.grant_count) * GRANT_BYTES)?;
        let (entries, _) = entries.as_chunks::<GRANT_BYTES>();
        let ipl_device = IplDevice::decode(trailer).unwrap_or(IplDevice::Unavailable);
        Some(Self {
            header,
            entries,
            ipl_device,
        })
    }

    pub const fn ipl_device(&self) -> IplDevice {
        self.ipl_device
    }

    pub fn grants(&self) -> impl ExactSizeIterator<Item = Grant> + '_ {
        self.entries.iter().map(|entry| Grant {
            kind: read_u64(entry, 0),
            handle: Handle::from_raw(read_u64(entry, 8)),
        })
    }
}

fn read_u64(bytes: &[u8], start: usize) -> u64 {
    u64::from_be_bytes(core::array::from_fn(|index| bytes[start + index]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_manifest_with_all_grants_has_no_ipl_device() {
        let mut bytes = [0; MANIFEST_BYTES];
        bytes[..HEADER_BYTES].copy_from_slice(
            &Header {
                cpu: 0,
                grant_count: MAX_GRANTS as u16,
                first_vacant: 255,
                vacant_count: 1,
            }
            .encode(),
        );
        let manifest = Manifest::parse(&bytes).unwrap();
        assert_eq!(manifest.grants().len(), MAX_GRANTS);
        assert_eq!(manifest.ipl_device(), IplDevice::Unavailable);
    }

    #[test]
    fn ipl_extension_follows_counted_grants_and_is_optional() {
        let mut bytes = [0; MANIFEST_BYTES];
        let count = MAX_GRANTS_WITH_IPL_DEVICE;
        bytes[..HEADER_BYTES].copy_from_slice(
            &Header {
                cpu: 0,
                grant_count: count as u16,
                first_vacant: 255,
                vacant_count: 1,
            }
            .encode(),
        );
        let end = HEADER_BYTES + count * GRANT_BYTES;
        let handle = Handle::from_raw(12);
        bytes[end - GRANT_BYTES..end]
            .copy_from_slice(&Grant::new(ObjectType::Region, handle).encode());
        assert_eq!(
            Manifest::parse(&bytes).unwrap().ipl_device(),
            IplDevice::Unavailable
        );

        let ipl = IplDevice::Css {
            device_type: 0x3390,
            device: CssDeviceInfo {
                set: 2,
                subchannel: 0,
                device_number: 0x0100,
                installed_paths: 0x80,
                available_paths: 0x10,
                operational_paths: 0x08,
            },
        };
        bytes[end..end + IPL_DEVICE_BYTES].copy_from_slice(&ipl.encode().unwrap());
        let manifest = Manifest::parse(&bytes).unwrap();
        assert_eq!(manifest.ipl_device(), ipl);
        assert_eq!(manifest.grants().len(), count);
        assert_eq!(manifest.grants().last().unwrap().handle, handle);
        bytes[end + 12] = 0xff;
        assert_eq!(
            Manifest::parse(&bytes).unwrap().ipl_device(),
            IplDevice::Unavailable
        );
    }
}
