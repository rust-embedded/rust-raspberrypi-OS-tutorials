// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! PL011 UART driver.

use crate::{
    bsp::device_driver::common::MMIODerefWrapper,
    console, cpu, driver, exception,
    synchronization,
    synchronization::IRQSafeNullLock,
};
use core::fmt;
use tock_registers::{
    interfaces::{Readable, Writeable},
    register_bitfields, register_structs,
    registers::{ReadOnly, ReadWrite, WriteOnly},
};

use crate::exception::asynchronous::{IRQNumber, IRQHandlerDescriptor, irq_manager};

// PL011 UART registers.
register_bitfields! {
    u32,

    /// Flag Register.
    FR [
        TXFE OFFSET(7) NUMBITS(1) [],
        TXFF OFFSET(5) NUMBITS(1) [],
        RXFE OFFSET(4) NUMBITS(1) [],
        BUSY OFFSET(3) NUMBITS(1) []
    ],

    /// Integer Baud Rate Divisor.
    IBRD [
        BAUD_DIVINT OFFSET(0) NUMBITS(16) []
    ],

    /// Fractional Baud Rate Divisor.
    FBRD [
        BAUD_DIVFRAC OFFSET(0) NUMBITS(6) []
    ],

    /// Line Control Register.
    LCR_H [
        WLEN OFFSET(5) NUMBITS(2) [
            FiveBit = 0b00,
            SixBit = 0b01,
            SevenBit = 0b10,
            EightBit = 0b11
        ],
        FEN  OFFSET(4) NUMBITS(1) [
            FifosDisabled = 0,
            FifosEnabled = 1
        ]
    ],

    /// Control Register.
    CR [
        RXE OFFSET(9) NUMBITS(1) [
            Disabled = 0,
            Enabled = 1
        ],
        TXE OFFSET(8) NUMBITS(1) [
            Disabled = 0,
            Enabled = 1
        ],
        UARTEN OFFSET(0) NUMBITS(1) [
            Disabled = 0,
            Enabled = 1
        ]
    ],

    /// Interrupt FIFO Level Select Register.
    IFLS [
        RXIFLSEL OFFSET(3) NUMBITS(5) [
            OneEigth = 0b000
        ]
    ],

    /// Interrupt Mask Set/Clear Register.
    IMSC [
        RTIM OFFSET(6) NUMBITS(1) [
            Disabled = 0,
            Enabled = 1
        ],
        RXIM OFFSET(4) NUMBITS(1) [
            Disabled = 0,
            Enabled = 1
        ]
    ],

    /// Masked Interrupt Status Register.
    MIS [
        RTMIS OFFSET(6) NUMBITS(1) [],
        RXMIS OFFSET(4) NUMBITS(1) []
    ],

    /// Interrupt Clear Register.
    ICR [
        ALL OFFSET(0) NUMBITS(11) []
    ]
}

register_structs! {
    #[allow(non_snake_case)]
    pub RegisterBlock {
        (0x00 => DR: ReadWrite<u32>),
        (0x04 => _reserved1),
        (0x18 => FR: ReadOnly<u32, FR::Register>),
        (0x1c => _reserved2),
        (0x24 => IBRD: WriteOnly<u32, IBRD::Register>),
        (0x28 => FBRD: WriteOnly<u32, FBRD::Register>),
        (0x2c => LCR_H: WriteOnly<u32, LCR_H::Register>),
        (0x30 => CR: WriteOnly<u32, CR::Register>),
        (0x34 => IFLS: ReadWrite<u32, IFLS::Register>),
        (0x38 => IMSC: ReadWrite<u32, IMSC::Register>),
        (0x3C => _reserved3),
        (0x40 => MIS: ReadOnly<u32, MIS::Register>),
        (0x44 => ICR: WriteOnly<u32, ICR::Register>),
        (0x48 => @END),
    }
}

type Registers = MMIODerefWrapper<RegisterBlock>;

#[derive(PartialEq)]
enum BlockingMode {
    Blocking,
    NonBlocking,
}

struct PL011UartInner {
    registers: Registers,
    chars_written: usize,
    chars_read: usize,
}

pub struct PL011Uart {
    inner: IRQSafeNullLock<PL011UartInner>,
}

impl PL011UartInner {
    pub const unsafe fn new(mmio_start_addr: usize) -> Self {
        Self {
            registers: Registers::new(mmio_start_addr),
            chars_written: 0,
            chars_read: 0,
        }
    }

    pub fn init(&mut self) {
        self.flush();
        self.registers.CR.set(0);
        self.registers.ICR.write(ICR::ALL::CLEAR);

        #[cfg(feature = "bsp_rpi5")]
        {
             // 48MHz reference clock on RP1
             self.registers.IBRD.write(IBRD::BAUD_DIVINT.val(26));
             self.registers.FBRD.write(FBRD::BAUD_DIVFRAC.val(3));
        }
        #[cfg(not(feature = "bsp_rpi5"))]
        {
             // 48MHz reference clock on BCM2837/2711
             self.registers.IBRD.write(IBRD::BAUD_DIVINT.val(3));
             self.registers.FBRD.write(FBRD::BAUD_DIVFRAC.val(16));
        }

        self.registers.LCR_H.write(LCR_H::WLEN::EightBit + LCR_H::FEN::FifosEnabled);
        self.registers.IFLS.write(IFLS::RXIFLSEL::OneEigth);
        self.registers.IMSC.write(IMSC::RXIM::Enabled + IMSC::RTIM::Enabled);
        self.registers.CR.write(CR::UARTEN::Enabled + CR::TXE::Enabled + CR::RXE::Enabled);
    }

    fn write_char(&mut self, c: char) {
        if c == '\n' {
            while self.registers.FR.matches_all(FR::TXFF::SET) { cpu::nop(); }
            self.registers.DR.set('\r' as u32);
        }
        while self.registers.FR.matches_all(FR::TXFF::SET) { cpu::nop(); }
        self.registers.DR.set(c as u32);
        self.chars_written += 1;
    }

    fn flush(&self) {
        while self.registers.FR.matches_all(FR::BUSY::SET) { cpu::nop(); }
    }

    fn read_char_converting(&mut self, blocking_mode: BlockingMode) -> Option<char> {
        if self.registers.FR.matches_all(FR::RXFE::SET) {
            if blocking_mode == BlockingMode::NonBlocking {
                return None;
            }
            while self.registers.FR.matches_all(FR::RXFE::SET) { cpu::nop(); }
        }
        let mut ret = self.registers.DR.get() as u8 as char;
        if ret == '\r' { ret = '\n' }
        self.chars_read += 1;
        Some(ret)
    }
}

impl fmt::Write for PL011UartInner {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            self.write_char(c);
        }
        Ok(())
    }
}

impl PL011Uart {
    pub const COMPATIBLE: &'static str = "BCM PL011 UART";

    pub const unsafe fn new(mmio_start_addr: usize) -> Self {
        Self {
            inner: IRQSafeNullLock::new(PL011UartInner::new(mmio_start_addr)),
        }
    }
}

use synchronization::interface::Mutex;

impl driver::interface::DeviceDriver for PL011Uart {
    type IRQNumberType = IRQNumber;

    fn compatible(&self) -> &'static str {
        Self::COMPATIBLE
    }

    unsafe fn init(&self) -> Result<(), &'static str> {
        self.inner.lock(|inner| inner.init());
        Ok(())
    }

    fn register_and_enable_irq_handler(
        &'static self,
        irq_number: &Self::IRQNumberType,
    ) -> Result<(), &'static str> {
        
        let descriptor = IRQHandlerDescriptor::new(*irq_number, Self::COMPATIBLE, self);

        irq_manager().register_handler(descriptor)?;
        irq_manager().enable(irq_number);

        // --- RPi 5 Architecture Logic ---
        #[cfg(feature = "bsp_rpi5")]
        {
             use crate::bsp::memory::map::mmio;
             
             if irq_number.get() == 153 {
                 
                 // 1. Enable MSI-X Vector 25
                 use crate::bsp::device_driver::rp1::RP1Msix;
                 let msix = unsafe { RP1Msix::new(mmio::RP1_PCIE_APBS_START) };
                 msix.enable(25);

                 // 2. Program MSI-X Table Entry 25
                 let table_entry_addr = (mmio::RP1_BAR1_START + (25 * 16)) as *mut u32;
                 
                 // Target: Alias Address (0xff_fffff000)
                 let mip_doorbell_addr_lo: u32 = 0xfffff000; 
                 let mip_doorbell_addr_hi: u32 = 0x000000ff; 
                 
                 // Data: Index 25
                 let msg_data: u32 = 25; 

                 unsafe {
                     // Msg Addr Lo
                     core::ptr::write_volatile(table_entry_addr, mip_doorbell_addr_lo); 
                     // Msg Addr Hi
                     core::ptr::write_volatile(table_entry_addr.add(1), mip_doorbell_addr_hi); 
                     // Msg Data
                     core::ptr::write_volatile(table_entry_addr.add(2), msg_data); 
                     // Vector Control (0 = Unmasked)
                     core::ptr::write_volatile(table_entry_addr.add(3), 0); 
                 }
             }
        }
        
        Ok(())
    }
}

impl console::interface::Write for PL011Uart {
    fn write_char(&self, c: char) {
        self.inner.lock(|inner| inner.write_char(c));
    }

    fn write_fmt(&self, args: core::fmt::Arguments) -> fmt::Result {
        self.inner.lock(|inner| fmt::Write::write_fmt(inner, args))
    }

    fn flush(&self) {
        self.inner.lock(|inner| inner.flush());
    }
}

impl console::interface::Read for PL011Uart {
    fn read_char(&self) -> char {
        self.inner.lock(|inner| inner.read_char_converting(BlockingMode::Blocking).unwrap())
    }

    fn clear_rx(&self) {
        while self.inner.lock(|inner| inner.read_char_converting(BlockingMode::NonBlocking)).is_some() {}
    }
}

impl console::interface::Statistics for PL011Uart {
    fn chars_written(&self) -> usize {
        self.inner.lock(|inner| inner.chars_written)
    }

    fn chars_read(&self) -> usize {
        self.inner.lock(|inner| inner.chars_read)
    }
}

impl console::interface::All for PL011Uart {}

impl exception::asynchronous::interface::IRQHandler for PL011Uart {
    fn handle(&self) -> Result<(), &'static str> {
        self.inner.lock(|inner| {
            let pending = inner.registers.MIS.extract();
            inner.registers.ICR.write(ICR::ALL::CLEAR);

            if pending.matches_any(MIS::RXMIS::SET + MIS::RTMIS::SET) {
                while let Some(c) = inner.read_char_converting(BlockingMode::NonBlocking) {
                    inner.write_char(c)
                }
            }
        });
        Ok(())
    }
}
