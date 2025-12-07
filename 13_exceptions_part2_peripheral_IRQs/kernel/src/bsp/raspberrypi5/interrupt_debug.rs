// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! Raspberry Pi 5 Master Diagnostic Tool.

use crate::{info, cpu, bsp::memory::map::mmio};
use core::ptr::{read_volatile, write_volatile};

// --- Hardware Constants ---

// RP1 (Source)
const UART0_RP1_IRQ: usize = 25; 
const UART0_OFFSET: usize = 0x30000;
const UART_FR_OFFSET: usize = 0x18;
const UART_MIS_OFFSET: usize = 0x40; // Masked Interrupt Status

// RP1 Interrupt Controller (The First Gate)
const IO_BANK0_OFFSET: usize = 0xd0000;
const PCIE_INTE_OFFSET: usize = 0x11c; // Interrupt Enable
const PCIE_INTS_OFFSET: usize = 0x124; // Interrupt Status

// RP1 MSI-X Controller (The Bridge)
const PCIE_APBS_OFFSET: usize = 0x108000;
const MSIX_CFG_BASE_OFFSET: usize = 0x8;

// BCM2712 MIP (The Receiver)
const MIP_STATUS_LO_OFFSET: usize = 0x80;
const MIP_MASK_LO_OFFSET: usize = 0x40;

// BCM2712 GIC (The CPU Interface)
const GICD_ISENABLER_BASE: usize = 0x100;
const GICD_ISPENDR_BASE: usize = 0x200;
const GICD_IGROUPR_BASE: usize = 0x080;
const GICD_ITARGETSR_BASE: usize = 0x800;
const GICD_CTLR_OFFSET: usize = 0x000;
const GICC_CTLR_OFFSET: usize = 0x000;

/// Wait for data in the UART RX FIFO.
pub unsafe fn wait_for_data() {
    let uart0_base = mmio::RP1_BAR_START + UART0_OFFSET;
    let uart_fr_addr = (uart0_base + UART_FR_OFFSET) as *const u32;
    while (read_volatile(uart_fr_addr) & (1 << 4)) != 0 {
        cpu::nop();
    }
}

/// Runs a full audit of the interrupt chain, attempting to fix issues on the fly.
pub unsafe fn dump_state() {
    info!("===================================================");
    info!("       RASPBERRY PI 5 INTERRUPT CHAIN AUDIT        ");
    info!("===================================================");

    // -----------------------------------------------------------------------
    // STAGE 1: The Peripheral (UART)
    // -----------------------------------------------------------------------
    let uart0_base = mmio::RP1_BAR_START + UART0_OFFSET;
    let uart_mis = read_volatile((uart0_base + UART_MIS_OFFSET) as *const u32);
    let has_data = (uart_mis & (1 << 4)) != 0; // RXMIS
    info!("[1] UART Peripheral: Status=0x{:x}", uart_mis);
    if has_data {
        info!("    -> SUCCESS: UART is asserting interrupt line.");
    } else {
        info!("    -> WAITING: No data in FIFO / Interrupt masked at UART.");
    }

    // -----------------------------------------------------------------------
    // STAGE 2: RP1 Internal Interrupt Controller (IO_BANK0)
    // -----------------------------------------------------------------------
    let io_bank0_base = mmio::RP1_BAR_START + IO_BANK0_OFFSET;
    let pcie_inte_addr = (io_bank0_base + PCIE_INTE_OFFSET) as *mut u32;
    let pcie_inte = read_volatile(pcie_inte_addr);
    
    let pcie_ints = read_volatile((io_bank0_base + PCIE_INTS_OFFSET) as *const u32);
    let is_enabled = (pcie_inte & (1 << UART0_RP1_IRQ)) != 0;
    // Note: PCIE_INTS reflects the status *before* MSI-X processing, typically.
    
    info!("[2] RP1 INT Controller: Enable=0x{:x} | Pending=0x{:x}", pcie_inte, pcie_ints);
    
    if !is_enabled {
        info!("    -> FAILURE: Interrupt 25 masked. ATTEMPTING FORCE ENABLE...");
        // Try direct write
        write_volatile(pcie_inte_addr, pcie_inte | (1 << UART0_RP1_IRQ));
    } else if has_data && (pcie_ints & (1 << UART0_RP1_IRQ)) == 0 {
        info!("    -> WARNING: UART asserts IRQ, but RP1 Controller Status is 0.");
        // Check GPIO Level Config (Offset 0xCC for GPIO25)
        let gpio_ctrl = read_volatile((io_bank0_base + 0xCC) as *const u32);
        info!("       GPIO25_CTRL: 0x{:x} (Bit 23 LevelHigh: {})", gpio_ctrl, (gpio_ctrl & (1<<23)) != 0);
    } else {
        info!("    -> SUCCESS: Signal passed to MSI-X Logic.");
    }

    // -----------------------------------------------------------------------
    // STAGE 3: RP1 MSI-X Controller
    // -----------------------------------------------------------------------
    let msix_base = mmio::RP1_BAR_START + PCIE_APBS_OFFSET;
    let msix_cfg_addr = (msix_base + MSIX_CFG_BASE_OFFSET + (UART0_RP1_IRQ * 4)) as *const u32;
    let msix_cfg = read_volatile(msix_cfg_addr);
    let msix_en = (msix_cfg & 1) != 0;
    let msix_iack = (msix_cfg & 8) != 0;

    info!("[3] RP1 MSI-X Config: 0x{:x}", msix_cfg);
    if !msix_en || !msix_iack {
        info!("    -> FAILURE: MSI-X not fully configured (Need Enable + IACK).");
    } else {
        info!("    -> SUCCESS: MSI-X Logic enabled.");
    }

    // -----------------------------------------------------------------------
    // STAGE 4: MSI-X Table (PCIe Packet Generation)
    // -----------------------------------------------------------------------
    let table_addr = mmio::RP1_BAR1_START + (UART0_RP1_IRQ * 16);
    let msg_addr_lo = read_volatile(table_addr as *const u32);
    let msg_addr_hi = read_volatile((table_addr + 4) as *const u32);
    let msg_data = read_volatile((table_addr + 8) as *const u32);

    info!("[4] MSI-X Table Entry: Addr=0x{:x}_{:x} | Data=0x{:x}", msg_addr_hi, msg_addr_lo, msg_data);
    
    // We expect the alias address 0xff_fffff000
    if msg_addr_lo != 0xfffff000 {
        info!("    -> WARNING: Address does not match standard alias 0xfffff000.");
    }

    // -----------------------------------------------------------------------
    // STAGE 5: BCM2712 MIP (The Mailbox)
    // -----------------------------------------------------------------------
    let mip_base = mmio::MIP0_START;
    let mip_status = read_volatile((mip_base + MIP_STATUS_LO_OFFSET) as *const u32);
    let mip_mask = read_volatile((mip_base + MIP_MASK_LO_OFFSET) as *const u32);
    
    info!("[5] MIP Status: 0x{:x} | Mask: 0x{:x}", mip_status, mip_mask);
    
    if (mip_status & (1 << UART0_RP1_IRQ)) == 0 {
        info!("    -> FAILURE: Signal did not cross PCIe link.");
        info!("       Possible causes: Bus Master Disabled, Address Translation, or IACK missing.");
    } else {
        info!("    -> SUCCESS: Interrupt latched in BCM2712.");
    }

    // -----------------------------------------------------------------------
    // STAGE 6: GIC Distributor
    // -----------------------------------------------------------------------
    let gicd_base = mmio::GICD_START;
    let gic_pending = (read_volatile((gicd_base + GICD_ISPENDR_BASE + (4 * 4)) as *const u32) & (1 << 25)) != 0;
    let gic_enable = (read_volatile((gicd_base + GICD_ISENABLER_BASE + (4 * 4)) as *const u32) & (1 << 25)) != 0;
    let gic_group = (read_volatile((gicd_base + GICD_IGROUPR_BASE + (4 * 4)) as *const u32) & (1 << 25)) != 0;
    
    // Fix: Use the constants here to read CTLR and Target
    let gicd_ctlr = read_volatile((gicd_base + GICD_CTLR_OFFSET) as *const u32);
    // 153 / 4 = Index 38. 153 % 4 = Byte 1.
    let gic_target_reg = read_volatile((gicd_base + GICD_ITARGETSR_BASE + (38 * 4)) as *const u32);
    let gic_target = (gic_target_reg >> 8) & 0xFF;

    info!("[6] GIC SPI 153: Pending={} | Enable={} | Group={} | Target={:#x}", 
        gic_pending, gic_enable, if gic_group { "1 (NS)" } else { "0 (S)" }, gic_target);
    info!("    GICD_CTLR: {:#x}", gicd_ctlr);

    if !gic_group {
         info!("    -> WARNING: Group 0 means Secure. CPU must allow FIQ or have AckCtl enabled.");
    }

    // -----------------------------------------------------------------------
    // STAGE 7: CPU Interface
    // -----------------------------------------------------------------------
    let gicc_base = mmio::GICC_START;
    let gicc_ctlr = read_volatile((gicc_base + GICC_CTLR_OFFSET) as *const u32);
    info!("[7] GICC_CTLR: 0x{:x}", gicc_ctlr);
}

/// Empty function to satisfy dependencies if needed
pub fn mip_test() {}
