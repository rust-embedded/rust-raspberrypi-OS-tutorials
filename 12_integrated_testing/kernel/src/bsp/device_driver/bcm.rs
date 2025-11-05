// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BCM driver top level.

// The bcm2xxx_gpio driver is only for RPi3 and RPi4.
#[cfg(any(feature = "bsp_rpi3", feature = "bsp_rpi4"))]
mod bcm2xxx_gpio;

// The PL011 UART is used by all supported RPi versions.
mod bcm2xxx_pl011_uart;

// Re-export the GPIO driver only for RPi3 and RPi4.
#[cfg(any(feature = "bsp_rpi3", feature = "bsp_rpi4"))]
pub use bcm2xxx_gpio::*;

// Re-export the UART driver for all.
pub use bcm2xxx_pl011_uart::*;
