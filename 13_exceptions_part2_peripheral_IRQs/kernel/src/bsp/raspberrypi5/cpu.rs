// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>

//! BSP Processor code for the Raspberry Pi 5.

//--------------------------------------------------------------------------------------------------
// Public Definitions
//--------------------------------------------------------------------------------------------------

/// Used by `arch` code to find the early boot core.
#[no_mangle]
#[link_section = ".text._start_arguments"]
pub static BOOT_CORE_ID: u64 = 0;