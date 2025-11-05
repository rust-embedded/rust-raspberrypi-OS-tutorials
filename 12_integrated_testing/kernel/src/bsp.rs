// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2023 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! Conditional reexporting of Board Support Packages.

mod device_driver;

#[cfg(any(feature = "bsp_rpi3", feature = "bsp_rpi4"))]
mod raspberrypi;

#[cfg(any(feature = "bsp_rpi3", feature = "bsp_rpi4"))]
pub use raspberrypi::*;

#[cfg(feature = "bsp_rpi5")]
mod raspberrypi5;

#[cfg(feature = "bsp_rpi5")]
pub use raspberrypi5::*;
