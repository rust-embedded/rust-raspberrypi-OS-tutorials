// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BSP Memory Management for the Raspberry Pi 5.

pub mod mmu;

use core::cell::UnsafeCell;

// Symbols from the linker script.
extern "Rust" {
    static __code_start: UnsafeCell<()>;
    static __code_end_exclusive: UnsafeCell<()>;
}

/// The board's physical memory map.
#[rustfmt::skip]
pub mod map {
    /// Total address space limit.
    ///
    /// The Pi 5 has a fragmented physical address space.
    /// We set the limit high enough to cover the PCIe aperture.
    pub const END_INCLUSIVE: usize = (128 * 1024 * 1024 * 1024) - 1;
    
    /// Base address of the RP1 PCIe ECAM (Enhanced Configuration Access Mechanism).
    pub const RP1_PCI_ECAM_BASE: usize = 0x1f_0000_0000;

    /// Physical devices.
    pub mod mmio {
        // Re-export for drivers that expect it here.
        pub use super::RP1_PCI_ECAM_BASE;

        /// START must be the lowest address of the MMIO regions we want to map.
        /// BCM2712 Peripherals start at 0x10_0000_0000.
        pub const START:            usize = 0x10_0000_0000;

        // --- BCM2712 Peripherals (CPU Side) ---
        
        /// MIP (MSI Inbox Programming) - The "Doorbell" for MSI-X.
        pub const MIP0_START:       usize = 0x10_0013_0000;

        /// GICv2 Distributor.
        pub const GICD_START:       usize = 0x10_7FFF_9000;
        
        /// GICv2 CPU Interface.
        pub const GICC_START:       usize = 0x10_7FFF_A000;

        // --- RP1 Peripherals (Accessed via PCIe BAR0 at 0x1f_0000_0000) ---
        
        /// Base address for RP1 Peripherals via PCIe BAR0.
        pub const RP1_BAR_START:    usize = RP1_PCI_ECAM_BASE;
        
        /// RP1 UART.
        pub const PL011_UART_START: usize = RP1_BAR_START + 0x30000;

        /// RP1 GPIO.
        pub const GPIO_START:       usize = RP1_BAR_START + 0xd0000;
        
        /// RP1 Pads Bank 0.
        pub const PADS_BANK0_START: usize = RP1_BAR_START + 0xf0000;
        
        /// RP1 PCIe MSI-X Configuration Registers (APB).
        /// Used to enable the MSI-X vector generation inside RP1.
        pub const RP1_PCIE_APBS_START: usize = RP1_BAR_START + 0x108000;

        // --- RP1 BAR1 (MSI-X Table) ---
        
        /// RP1 BAR1 Start.
        /// This is where the address/data pairs for MSIs are stored.
        /// Linux pci_resource_start(pdev, 1) usually maps this window.
        /// On the Pi 5 memory map, this window starts at 0x1f_0040_0000.
        pub const RP1_BAR1_START:   usize = 0x1f_0040_0000;

        /// Inclusive end address of the MMIO region.
        pub const END_INCLUSIVE:    usize = 0x1f_0fff_ffff;
    }
}

//--------------------------------------------------------------------------------------------------
// Private Code
//--------------------------------------------------------------------------------------------------

/// Start page address of the code segment.
#[inline(always)]
fn code_start() -> usize {
    unsafe { __code_start.get() as usize }
}

/// Exclusive end page address of the code segment.
#[inline(always)]
fn code_end_exclusive() -> usize {
    unsafe { __code_end_exclusive.get() as usize }
}
