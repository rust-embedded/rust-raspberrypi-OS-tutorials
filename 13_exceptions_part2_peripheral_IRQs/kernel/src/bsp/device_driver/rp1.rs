// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! RP1 Driver support (PCIe Config and MSI-X).

use crate::{
    bsp::{device_driver::common::MMIODerefWrapper, memory::map::mmio},
    synchronization::IRQSafeNullLock,
};
use tock_registers::{
    interfaces::{Readable, Writeable},
    register_structs,
    registers::ReadWrite,
};
use core::ptr::{read_volatile, write_volatile};

//--------------------------------------------------------------------------------------------------
// PCIe Configuration Space (ECAM)
//--------------------------------------------------------------------------------------------------

// Offsets in PCIe Config Space
const PCI_COMMAND: usize = 0x04;
const PCI_COMMAND_MASTER: u16 = 0x4; // Bus Master Enable

pub struct RP1;

impl RP1 {
    pub const fn new() -> Self {
        Self {}
    }

    /// Enable PCIe Bus Mastering for the RP1 Endpoint.
    ///
    /// # Safety
    ///
    /// Writes to raw physical addresses in the PCIe ECAM.
    pub unsafe fn enable_bus_master(&self) {
        // RP1 is usually Device 0 on Bus 1.
        // ECAM mapping: Bus << 20.
        // Bus 1 Offset = 0x100000.
        let bus1_base = mmio::RP1_PCI_ECAM_BASE + 0x100000;
        let cmd_reg_addr = (bus1_base + PCI_COMMAND) as *mut u16;
        
        let current = read_volatile(cmd_reg_addr);

        if (current & PCI_COMMAND_MASTER) == 0 {
            crate::info!("RP1 Endpoint Bus Master disabled (0x{:x}). Enabling...", current);
            write_volatile(cmd_reg_addr, current | PCI_COMMAND_MASTER);
            
            let new_val = read_volatile(cmd_reg_addr);
            crate::info!("RP1 Endpoint Command Register now: 0x{:x}", new_val);
        } else {
            crate::info!("RP1 Endpoint Bus Master already enabled.");
        }
    }
}

//--------------------------------------------------------------------------------------------------
// MSI-X Configuration (PCIE_APBS)
//--------------------------------------------------------------------------------------------------

register_structs! {
    #[allow(non_snake_case)]
    pub MsixRegisterBlock {
        (0x00 => _reserved1),
        (0x08 => MSIX_CFG: [ReadWrite<u32>; 64]),
        (0x108 => @END),
    }
}

type MsixRegisters = MMIODerefWrapper<MsixRegisterBlock>;

pub struct RP1Msix {
    registers: IRQSafeNullLock<MsixRegisters>,
}

impl RP1Msix {
    pub const unsafe fn new(mmio_start_addr: usize) -> Self {
        Self {
            registers: IRQSafeNullLock::new(MsixRegisters::new(mmio_start_addr)),
        }
    }

    /// Enable a specific MSI-X vector.
    pub fn enable(&self, vector: usize) {
        use crate::synchronization::interface::Mutex;
        if vector >= 64 {
            return;
        }
        self.registers.lock(|regs| {
            // Set Bit 0 (Enable) AND Bit 3 (IACK Enable)
            let val = regs.MSIX_CFG[vector].get();
            regs.MSIX_CFG[vector].set(val | (1 << 3) | 1);
        });
    }
}
