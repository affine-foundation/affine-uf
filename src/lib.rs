//! Affine kernel interface types and native userspace operations.
//!
//! Shared wire formats and selectors are available on every target. Enable
//! the `userspace` feature for native s390x applications and services.

#![no_std]

#[cfg(all(feature = "userspace", not(target_arch = "s390x")))]
compile_error!("the Affine userspace feature requires an s390x target");

pub mod address;
pub mod bootstrap;
pub mod crash;
pub mod device;
pub mod fault;
pub mod ipc;
pub mod machine;
pub mod object;
pub mod protocol;
pub mod status;
pub mod syscall;
pub mod task;
pub mod thread;

#[cfg(feature = "userspace")]
pub mod css;
#[cfg(feature = "userspace")]
pub mod dasd;
#[cfg(feature = "userspace")]
pub mod window;
