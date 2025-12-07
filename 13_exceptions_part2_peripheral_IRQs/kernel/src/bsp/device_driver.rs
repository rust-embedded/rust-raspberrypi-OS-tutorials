// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! Device driver.

// Update this line to include bsp_rpi5
#[cfg(any(feature = "bsp_rpi4", feature = "bsp_rpi5"))]
mod arm;

#[cfg(any(feature = "bsp_rpi3", feature = "bsp_rpi4", feature = "bsp_rpi5"))]
mod bcm;

#[cfg(any(feature = "bsp_rpi3", feature = "bsp_rpi4"))]
mod common;

#[cfg(feature = "bsp_rpi5")]
pub mod common;

#[cfg(feature = "bsp_rpi5")]
mod rp1_gpio;

#[cfg(feature = "bsp_rpi5")]
pub mod rp1;

// Update this line to include bsp_rpi5
#[cfg(any(feature = "bsp_rpi4", feature = "bsp_rpi5"))]
pub use arm::*;

#[cfg(any(feature = "bsp_rpi3", feature = "bsp_rpi4"))]
pub use bcm::*;

#[cfg(feature = "bsp_rpi5")]
pub use bcm::{PL011Uart, MIP}; // Added MIP here

#[cfg(feature = "bsp_rpi5")]
pub use rp1_gpio::GPIO;
