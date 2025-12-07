// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BSP asynchronous exception handling for Raspberry Pi 5.

use crate::bsp;

//--------------------------------------------------------------------------------------------------
// Public Definitions
//--------------------------------------------------------------------------------------------------

/// Export the IRQNumber type.
pub use bsp::device_driver::IRQNumber;

/// Define the IRQ constants for the Pi 5.
pub(in crate::bsp) mod irq_map {
    use super::bsp::device_driver::IRQNumber;

    // UART0 on RP1 is vector 25.
    // This maps to GIC SPI 153 on the BCM2712.
    #[allow(dead_code)]
    pub const PL011_UART: IRQNumber = IRQNumber::new(153);
}
