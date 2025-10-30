// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BSP Memory Management for the Raspberry Pi 5.
//!
//! The physical memory layout.
//!
//! The Raspberry's firmware copies the kernel binary to 0x8_0000. The preceding region will be used
//! as the boot core's stack.

pub mod mmu;

use core::cell::UnsafeCell;

//--------------------------------------------------------------------------------------------------
// Private Definitions
//--------------------------------------------------------------------------------------------------

// Symbols from the linker script.
extern "Rust" {
    static __code_start: UnsafeCell<()>;
    static __code_end_exclusive: UnsafeCell<()>;
}

//--------------------------------------------------------------------------------------------------
// Public Definitions
//--------------------------------------------------------------------------------------------------

/// The board's physical memory map.
#[rustfmt::skip]
pub(super) mod map {
    /// The inclusive end address of the memory map.
    ///
    /// End address + 1 must be a power of two.
    ///
    /// We define the address space to be 128 GiB. This is the smallest power of two that
    /// encapsulates the RP1's MMIO addresses.
    pub const END_INCLUSIVE: usize = (128 * 1024 * 1024 * 1024) - 1;
    pub const RP1_PCI_ECAM_BASE: usize = 0x1f00000000;

    /// Physical devices.
    pub mod mmio {
        use super::*;

        // See `RP1 Peripherals` datasheet, table 5 and 22.
        pub const START:            usize = RP1_PCI_ECAM_BASE;
        pub const GPIO_START:       usize = START + 0xd0000;
        pub const PADS_BANK0_START: usize = START + 0xf0000;
        pub const PL011_UART_START: usize = START + 0x30000;

        // Define an end for the MMIO region. The highest peripheral address in the datasheet
        // is around 0x1f00400000, so we'll use a slightly larger, rounded value.
        pub const END_INCLUSIVE:    usize = 0x1f0fffffff;
    }
}

//--------------------------------------------------------------------------------------------------
// Private Code
//--------------------------------------------------------------------------------------------------

/// Start page address of the code segment.
///
/// # Safety
///
/// - Value is provided by the linker script and must be trusted as-is.
#[inline(always)]
fn code_start() -> usize {
    unsafe { __code_start.get() as usize }
}

/// Exclusive end page address of the code segment.
/// # Safety
///
/// - Value is provided by the linker script and must be trusted as-is.
#[inline(always)]
fn code_end_exclusive() -> usize {
    unsafe { __code_end_exclusive.get() as usize }
}
