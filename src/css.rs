// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 assembler-0

use crate::syscall;
use crate::{
    device::{
        CSS_CTC_MAX, CSS_CTC_READ, CSS_CTC_SET_EXTENDED, CSS_CTC_WRITE, CSS_ECKD_READ,
        CSS_ECKD_READ_KEY_DATA, CSS_ECKD_READ_RECORDS, CSS_SENSE_ID, CssDeviceInfo, CssScan,
        DEVICE_ATTENTION, DEVICE_COMPLETE, DMA_FROM_DEVICE, EckdExtent, EckdRead, EckdReadRecords,
    },
    object::{Handle, Rights},
    status::StatusCode,
    syscall::{
        DEVICE_BIND, DEVICE_CSS_ACQUIRE, DEVICE_CSS_SCAN, DEVICE_DERIVE_EXTENT, DEVICE_MAP_DMA,
        DEVICE_SUBMIT_TIMED, PORT_RECV, SIGNAL_LABEL, TRANSFER_QUERY,
    },
};

/// Read the next I/O subchannel. Empty scan batches advance the caller's
/// cursor without acquiring a Device.
pub fn next_device(
    inventory: Handle,
    cursor: &mut u32,
) -> Result<Option<CssDeviceInfo>, StatusCode> {
    loop {
        let words = syscall::call(DEVICE_CSS_SCAN, inventory, [u64::from(*cursor), 0, 0, 0])?;
        match CssScan::from_words(words).ok_or(StatusCode::INTERNAL_FAILURE)? {
            CssScan::Device(info) if info.id() >= *cursor => {
                *cursor = info.id() + 1;
                return Ok(Some(info));
            }
            CssScan::Continue(next) if next > *cursor => *cursor = next,
            CssScan::End => {
                *cursor = CssScan::END_CURSOR;
                return Ok(None);
            }
            _ => return Err(StatusCode::INTERNAL_FAILURE),
        }
    }
}

pub fn acquire(
    inventory: Handle,
    pool: Handle,
    slot: u64,
    device: CssDeviceInfo,
) -> Result<Handle, StatusCode> {
    let [handle, ..] = syscall::call(
        DEVICE_CSS_ACQUIRE,
        inventory,
        [
            pool.raw(),
            slot,
            u64::from(device.id()),
            u64::from(device.device_number),
        ],
    )?;
    Ok(Handle::from_raw(handle))
}

pub fn submit(
    device: Handle,
    command: u64,
    address: u64,
    length: u64,
    timeout_ns: u64,
) -> Result<u64, StatusCode> {
    syscall::call(
        DEVICE_SUBMIT_TIMED,
        device,
        [command, address, length, timeout_ns],
    )
    .map(|[ticket, ..]| ticket)
}

pub fn receive(
    port: Handle,
    device: Handle,
    ticket: u64,
    badge: u64,
    wait_until_ns: u64,
) -> Result<Result<[u64; 3], StatusCode>, StatusCode> {
    wait_completion(port, badge, wait_until_ns)?;
    Ok(syscall::call(TRANSFER_QUERY, device, [ticket, 0, 0, 0]))
}

pub fn wait_completion(port: Handle, badge: u64, wait_until_ns: u64) -> Result<(), StatusCode> {
    if wait_signal(port, badge, wait_until_ns)? != DEVICE_COMPLETE {
        return Err(StatusCode::INTERNAL_FAILURE);
    }
    Ok(())
}

/// Receive completion and attention bits from an exclusively bound CSS Port.
pub fn wait_signal(port: Handle, badge: u64, wait_until_ns: u64) -> Result<u64, StatusCode> {
    let signal = syscall::call_registers(PORT_RECV, port.raw(), [0, 0, 0, wait_until_ns])?;
    match signal {
        [SIGNAL_LABEL, actual_badge, bits, 0]
            if actual_badge == badge
                && bits != 0
                && bits & !(DEVICE_COMPLETE | DEVICE_ATTENTION) == 0 =>
        {
            Ok(bits)
        }
        _ => Err(StatusCode::INTERNAL_FAILURE),
    }
}

/// Submit a bounded CTC record read and return its ticket.
/// The peer's record can be truncated to the submitted channel count.
pub fn ctc_read(device: Handle, capacity: usize, timeout_ns: u64) -> Result<u64, StatusCode> {
    if !(1..=CSS_CTC_MAX).contains(&capacity) {
        return Err(StatusCode::INVALID_ARGUMENT);
    }
    submit(device, CSS_CTC_READ, 0, capacity as u64, timeout_ns)
}

pub fn ctc_set_extended(device: Handle, timeout_ns: u64) -> Result<u64, StatusCode> {
    submit(device, CSS_CTC_SET_EXTENDED, 0, 0, timeout_ns)
}

/// Submit a CTC record. The kernel snapshots the bytes during this call.
pub fn ctc_write(device: Handle, bytes: &[u8], timeout_ns: u64) -> Result<u64, StatusCode> {
    if !(1..=CSS_CTC_MAX).contains(&bytes.len()) {
        return Err(StatusCode::INVALID_ARGUMENT);
    }
    submit(
        device,
        CSS_CTC_WRITE,
        bytes.as_ptr().addr() as u64,
        bytes.len() as u64,
        timeout_ns,
    )
}

/// Collect a completed CTC read. A short output buffer preserves the result.
pub fn ctc_collect(device: Handle, ticket: u64, bytes: &mut [u8]) -> Result<usize, StatusCode> {
    let [length, _, _] = syscall::call(
        TRANSFER_QUERY,
        device,
        [
            ticket,
            bytes.as_mut_ptr().addr() as u64,
            bytes.len() as u64,
            0,
        ],
    )?;
    Ok(length as usize)
}

pub fn bind_3390(
    device: Handle,
    completion: Handle,
    badge: u64,
    timeout_ns: u64,
    wait_until_ns: u64,
) -> Result<(), StatusCode> {
    syscall::call(DEVICE_BIND, device, [completion.raw(), badge, 0, 0])?;
    let ticket = submit(device, CSS_SENSE_ID, 0, 0, timeout_ns)?;
    let [length, first, _] = receive(completion, device, ticket, badge, wait_until_ns)??;
    if length < 7 || first.to_be_bytes()[4..6] != [0x33, 0x90] {
        return Err(StatusCode::UNSUPPORTED);
    }
    Ok(())
}

pub fn map_from_device(
    device: Handle,
    region: Handle,
    offset: u64,
    length: u64,
) -> Result<u64, StatusCode> {
    syscall::call(
        DEVICE_MAP_DMA,
        device,
        [region.raw(), offset, length, DMA_FROM_DEVICE],
    )
    .map(|[token, ..]| token)
}

/// Submit a 3390 data read using `read.count` as the DMA capacity.
/// Completion reports the number of bytes transferred, or zero at CKD EOF.
/// A longer record is truncated to the supplied capacity.
pub fn read_3390(device: Handle, read: EckdRead, timeout_ns: u64) -> Result<u64, StatusCode> {
    let bytes = read.encode();
    submit(
        device,
        CSS_ECKD_READ,
        bytes.as_ptr().addr() as u64,
        bytes.len() as u64,
        timeout_ns,
    )
}

/// Submit a 3390 read of the key followed by the data.
/// `read.count` is the combined DMA capacity. Completion reports the combined
/// byte count. The caller must know the key length to split the result.
/// A longer record is truncated to the supplied capacity.
pub fn read_3390_key_data(
    device: Handle,
    read: EckdRead,
    timeout_ns: u64,
) -> Result<u64, StatusCode> {
    let bytes = read.encode();
    submit(
        device,
        CSS_ECKD_READ_KEY_DATA,
        bytes.as_ptr().addr() as u64,
        bytes.len() as u64,
        timeout_ns,
    )
}

pub fn read_3390_records(
    device: Handle,
    read: EckdReadRecords,
    timeout_ns: u64,
) -> Result<u64, StatusCode> {
    let bytes = read.encode();
    submit(
        device,
        CSS_ECKD_READ_RECORDS,
        bytes.as_ptr().addr() as u64,
        bytes.len() as u64,
        timeout_ns,
    )
}

pub fn derive_extent(
    device: Handle,
    slot: u32,
    rights: Rights,
    extent: EckdExtent,
) -> Result<Handle, StatusCode> {
    syscall::call(
        DEVICE_DERIVE_EXTENT,
        device,
        [
            u64::from(slot),
            u64::from(rights.bits()),
            u64::from(extent.first()),
            u64::from(extent.tracks()),
        ],
    )
    .map(|[handle, ..]| Handle::from_raw(handle))
}
