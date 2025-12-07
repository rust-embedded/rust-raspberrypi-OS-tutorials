// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>

//! RP1 GPIO Driver for Raspberry Pi 5.

use crate::{
    bsp::device_driver::common::MMIODerefWrapper, driver,
    exception::asynchronous::IRQNumber,
    synchronization::{IRQSafeNullLock},
};
use tock_registers::{
    interfaces::{Readable, Writeable},
    register_structs,
    registers::ReadWrite,
};

//--------------------------------------------------------------------------------------------------
// Private Definitions
//--------------------------------------------------------------------------------------------------

register_structs! {
    #[allow(non_snake_case)]
    IoBank0RegisterBlock {
        (0x000 => _reserved1),
        (0x074 => GPIO14_CTRL: ReadWrite<u32>),
        (0x078 => _reserved2),
        (0x07c => GPIO15_CTRL: ReadWrite<u32>),
        (0x080 => @END),
    }
}

register_structs! {
    #[allow(non_snake_case)]
    PadsBank0RegisterBlock {
        (0x000 => _reserved1),
        (0x03c => GPIO14: ReadWrite<u32>),
        (0x040 => GPIO15: ReadWrite<u32>),
        (0x044 => @END),
    }
}

type IoBank0Registers = MMIODerefWrapper<IoBank0RegisterBlock>;
type PadsBank0Registers = MMIODerefWrapper<PadsBank0RegisterBlock>;

struct GPIOInner {
    io_bank0: IoBank0Registers,
    pads_bank0: PadsBank0Registers,
}

//--------------------------------------------------------------------------------------------------
// Public Definitions
//--------------------------------------------------------------------------------------------------

pub struct GPIO {
    inner: IRQSafeNullLock<GPIOInner>,
}

//--------------------------------------------------------------------------------------------------
// Implementation
//--------------------------------------------------------------------------------------------------

impl GPIOInner {
    pub const unsafe fn new(
        io_bank0_mmio_start_addr: usize,
        pads_bank0_mmio_start_addr: usize,
    ) -> Self {
        Self {
            io_bank0: IoBank0Registers::new(io_bank0_mmio_start_addr),
            pads_bank0: PadsBank0Registers::new(pads_bank0_mmio_start_addr),
        }
    }

    pub fn map_pl011_uart(&mut self) {
        const BIT_PADS_OD: u32 = 1 << 7;
        const BIT_PADS_IE: u32 = 1 << 6;
        const BIT_PADS_PUE: u32 = 1 << 3;
        const FUNCSEL_FIELD_LSB: u32 = 0;
        const FUNCSEL_FIELD_MASK: u32 = 0x1F << FUNCSEL_FIELD_LSB;
        const FUNC_UART0: u32 = 4;

        // GPIO 14 (TX)
        let mut pads14_val = self.pads_bank0.GPIO14.get();
        pads14_val &= !BIT_PADS_OD;
        self.pads_bank0.GPIO14.set(pads14_val);

        let mut io14_val = self.io_bank0.GPIO14_CTRL.get();
        io14_val &= !FUNCSEL_FIELD_MASK;
        io14_val |= FUNC_UART0 << FUNCSEL_FIELD_LSB;
        self.io_bank0.GPIO14_CTRL.set(io14_val);

        // GPIO 15 (RX)
        let mut pads15_val = self.pads_bank0.GPIO15.get();
        pads15_val |= BIT_PADS_IE | BIT_PADS_PUE;
        self.pads_bank0.GPIO15.set(pads15_val);

        let mut io15_val = self.io_bank0.GPIO15_CTRL.get();
        io15_val &= !FUNCSEL_FIELD_MASK;
        io15_val |= FUNC_UART0 << FUNCSEL_FIELD_LSB;
        self.io_bank0.GPIO15_CTRL.set(io15_val);
    }
}

impl GPIO {
    pub const COMPATIBLE: &'static str = "RP1 GPIO";

    pub const unsafe fn new(
        io_bank0_mmio_start_addr: usize,
        pads_bank0_mmio_start_addr: usize,
    ) -> Self {
        Self {
            inner: IRQSafeNullLock::new(GPIOInner::new(
                io_bank0_mmio_start_addr,
                pads_bank0_mmio_start_addr,
            )),
        }
    }

    pub fn map_pl011_uart(&self) {
        // Fix: import Mutex to use lock()
        use crate::synchronization::interface::Mutex;
        self.inner.lock(|inner| inner.map_pl011_uart())
    }
}

//------------------------------------------------------------------------------
// OS Interface Code
//------------------------------------------------------------------------------

impl driver::interface::DeviceDriver for GPIO {
    type IRQNumberType = IRQNumber;

    fn compatible(&self) -> &'static str {
        Self::COMPATIBLE
    }
}
