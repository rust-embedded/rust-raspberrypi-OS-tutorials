// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BCM2712 MIP (MSI Inbox Programming) Driver.

use crate::{
    bsp::device_driver::common::MMIODerefWrapper,
    synchronization::IRQSafeNullLock,
};
use tock_registers::{
    interfaces::Writeable,
    register_bitfields, register_structs,
    registers::ReadWrite,
};

register_bitfields! {
    u32,
    ALL_BITS [
        BITS OFFSET(0) NUMBITS(32) []
    ]
}

register_structs! {
    #[allow(non_snake_case)]
    pub RegisterBlock {
        (0x00 => RAISE_LO: ReadWrite<u32, ALL_BITS::Register>),
        (0x04 => _reserved1),
        (0x10 => CLEAR_LO: ReadWrite<u32, ALL_BITS::Register>),
        (0x14 => _reserved2),
        (0x20 => CFG_LO: ReadWrite<u32, ALL_BITS::Register>),
        (0x24 => _reserved3),
        (0x30 => CFG_HI: ReadWrite<u32, ALL_BITS::Register>),
        (0x34 => _reserved4),
        (0x40 => MASK_LO: ReadWrite<u32, ALL_BITS::Register>),
        (0x44 => _reserved5),
        (0x50 => MASK_HI: ReadWrite<u32, ALL_BITS::Register>),
        (0x54 => _reserved6),
        (0x80 => STATUS_LO: ReadWrite<u32, ALL_BITS::Register>),
        (0x84 => _reserved7),
        (0x90 => STATUS_HI: ReadWrite<u32, ALL_BITS::Register>),
        (0x94 => @END),
    }
}

type Registers = MMIODerefWrapper<RegisterBlock>;

pub struct MIP {
    registers: IRQSafeNullLock<Registers>,
}

impl MIP {
    #[allow(dead_code)]
    pub const COMPATIBLE: &'static str = "BCM2712 MIP";

    pub const unsafe fn new(mmio_start_addr: usize) -> Self {
        Self {
            registers: IRQSafeNullLock::new(Registers::new(mmio_start_addr)),
        }
    }

    /// Initialize the MIP.
    ///
    /// Unmasks all 64 interrupts and configures them as Edge Rising.
    pub fn init(&self) {
        use crate::synchronization::interface::Mutex;
        self.registers.lock(|regs| {
            // 1. Clear any stale interrupts
            regs.CLEAR_LO.set(0xFFFF_FFFF);
            
            // 2. Unmask Host (0 = Unmasked)
            regs.MASK_LO.set(0);
            regs.MASK_HI.set(0);
            
            // 3. Configure as Edge Rising (1 = Edge)
            regs.CFG_LO.set(0xFFFF_FFFF);
            regs.CFG_HI.set(0xFFFF_FFFF);
        });
    }
}
