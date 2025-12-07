// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2020-2023 Andre Richter <andre.o.richter@gmail.com>

//! GICD Driver - GIC Distributor.

use crate::{
    bsp::device_driver::common::MMIODerefWrapper, state, synchronization,
    synchronization::IRQSafeNullLock,
};
use tock_registers::{
    interfaces::{Readable, Writeable},
    register_bitfields, register_structs,
    registers::{ReadOnly, ReadWrite},
};

register_bitfields! {
    u32,

    /// Distributor Control Register
    CTLR [
        EnableGrp1 OFFSET(1) NUMBITS(1) [],
        EnableGrp0 OFFSET(0) NUMBITS(1) []
    ],

    /// Interrupt Controller Type Register
    TYPER [
        ITLinesNumber OFFSET(0)  NUMBITS(5) []
    ],

    /// Interrupt Processor Targets Registers
    ITARGETSR [
        Offset3 OFFSET(24) NUMBITS(8) [],
        Offset2 OFFSET(16) NUMBITS(8) [],
        Offset1 OFFSET(8)  NUMBITS(8) [],
        Offset0 OFFSET(0)  NUMBITS(8) []
    ],

    /// Interrupt Group Registers
    IGROUPR [
        Offset31 OFFSET(31) NUMBITS(1) [],
        ALL      OFFSET(0)  NUMBITS(32) []
    ]
}

register_structs! {
    #[allow(non_snake_case)]
    SharedRegisterBlock {
        (0x000 => CTLR: ReadWrite<u32, CTLR::Register>),
        (0x004 => TYPER: ReadOnly<u32, TYPER::Register>),
        (0x008 => _reserved1),
        (0x084 => IGROUPR: [ReadWrite<u32, IGROUPR::Register>; 31]), 
        (0x100 => _reserved2),
        (0x104 => ISENABLER: [ReadWrite<u32>; 31]),
        (0x180 => _reserved3),
        (0x820 => ITARGETSR: [ReadWrite<u32, ITARGETSR::Register>; 248]),
        (0xC00 => @END),
    }
}

register_structs! {
    #[allow(non_snake_case)]
    BankedRegisterBlock {
        (0x000 => _reserved1),
        (0x080 => IGROUPR: ReadWrite<u32, IGROUPR::Register>),
        (0x084 => _reserved2),
        (0x100 => ISENABLER: ReadWrite<u32>),
        (0x104 => _reserved3),
        (0x800 => ITARGETSR: [ReadOnly<u32, ITARGETSR::Register>; 8]),
        (0x820 => @END),
    }
}

type SharedRegisters = MMIODerefWrapper<SharedRegisterBlock>;
type BankedRegisters = MMIODerefWrapper<BankedRegisterBlock>;

pub struct GICD {
    shared_registers: IRQSafeNullLock<SharedRegisters>,
    banked_registers: BankedRegisters,
}

impl SharedRegisters {
    #[inline(always)]
    fn num_irqs(&mut self) -> usize {
        ((self.TYPER.read(TYPER::ITLinesNumber) as usize) + 1) * 32
    }

    #[inline(always)]
    fn implemented_itargets_slice(&mut self) -> &[ReadWrite<u32, ITARGETSR::Register>] {
        assert!(self.num_irqs() >= 36);
        let spi_itargetsr_max_index = ((self.num_irqs() - 32) >> 2) - 1;
        &self.ITARGETSR[0..spi_itargetsr_max_index]
    }
}

use synchronization::interface::Mutex;

impl GICD {
    pub const unsafe fn new(mmio_start_addr: usize) -> Self {
        Self {
            shared_registers: IRQSafeNullLock::new(SharedRegisters::new(mmio_start_addr)),
            banked_registers: BankedRegisters::new(mmio_start_addr),
        }
    }

    fn local_gic_target_mask(&self) -> u32 {
        self.banked_registers.ITARGETSR[0].read(ITARGETSR::Offset0)
    }

    pub fn boot_core_init(&self) {
        assert!(
            state::state_manager().is_init(),
            "Only allowed during kernel init phase"
        );

        let mask = self.local_gic_target_mask();

        self.shared_registers.lock(|regs| {
            for i in regs.implemented_itargets_slice().iter() {
                i.write(
                    ITARGETSR::Offset3.val(mask)
                        + ITARGETSR::Offset2.val(mask)
                        + ITARGETSR::Offset1.val(mask)
                        + ITARGETSR::Offset0.val(mask),
                );
            }

            // ENABLE BOTH GROUPS
            regs.CTLR.write(CTLR::EnableGrp0::SET + CTLR::EnableGrp1::SET);
            let val = regs.CTLR.get();
            crate::info!("GICD Init: CTLR written. Result: {:#x}", val);
        });
    }

    pub fn enable(&self, irq_num: &super::IRQNumber) {
        let irq_num = irq_num.get();
        let reg_index = irq_num >> 5;
        let bit_mask: u32 = 1u32 << (irq_num % 32);

        match irq_num {
            0..=31 => {
                let enable_reg = &self.banked_registers.ISENABLER;
                enable_reg.set(enable_reg.get() | bit_mask);
                
                let group_reg = &self.banked_registers.IGROUPR;
                group_reg.set(group_reg.get() | bit_mask);
            }
            _ => {
                let reg_index_shared = reg_index - 1;
                self.shared_registers.lock(|regs| {
                    let enable_reg = &regs.ISENABLER[reg_index_shared];
                    enable_reg.set(enable_reg.get() | bit_mask);

                    let group_reg = &regs.IGROUPR[reg_index_shared];
                    group_reg.set(group_reg.get() | bit_mask);
                });
            }
        }
    }
}
