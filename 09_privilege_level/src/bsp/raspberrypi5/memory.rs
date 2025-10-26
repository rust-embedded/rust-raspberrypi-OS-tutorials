// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BSP Memory Management.

//--------------------------------------------------------------------------------------------------
// Public Definitions
//--------------------------------------------------------------------------------------------------

/// The board's physical memory map.
#[rustfmt::skip]
pub(super) mod map {
    pub const RP1_PCI_ECAM_BASE: usize = 0x1f00000000;

    /// Physical devices.
    pub mod mmio {
        use super::*;

        // See `RP1 Peripherals` datasheet, table 5 and 22.
        pub const GPIO_START:       usize = RP1_PCI_ECAM_BASE + 0xd0000;
        pub const PADS_BANK0_START: usize = RP1_PCI_ECAM_BASE + 0xf0000;
        pub const PL011_UART_START: usize = RP1_PCI_ECAM_BASE + 0x30000;
    }
}