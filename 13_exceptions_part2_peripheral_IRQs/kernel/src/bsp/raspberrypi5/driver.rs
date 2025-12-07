// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BSP driver support for the Raspberry Pi 5.

use super::memory::map::mmio;
use crate::{bsp::device_driver, console, driver as generic_driver, exception as generic_exception};
use core::sync::atomic::{AtomicBool, Ordering};

//--------------------------------------------------------------------------------------------------
// Global instances
//--------------------------------------------------------------------------------------------------

static PL011_UART: device_driver::PL011Uart =
    unsafe { device_driver::PL011Uart::new(mmio::PL011_UART_START) };

static GPIO: device_driver::GPIO =
    unsafe { device_driver::GPIO::new(mmio::GPIO_START, mmio::PADS_BANK0_START) };

// GICv2 for the BCM2712 CPU
static GIC: device_driver::GICv2 =
    unsafe { device_driver::GICv2::new(mmio::GICD_START, mmio::GICC_START) };

// BCM2712 MIP (MSI Inbox Programming)
static MIP: device_driver::MIP =
    unsafe { device_driver::MIP::new(mmio::MIP0_START) };

// RP1 Global Controller (for PCIe Bus Master Enable)
static RP1: device_driver::rp1::RP1 = device_driver::rp1::RP1::new();

//--------------------------------------------------------------------------------------------------
// Private Code
//--------------------------------------------------------------------------------------------------

fn post_init_uart() -> Result<(), &'static str> {
    console::register_console(&PL011_UART);
    Ok(())
}

fn post_init_gpio() -> Result<(), &'static str> {
    GPIO.map_pl011_uart();
    Ok(())
}

fn post_init_interrupt_controller() -> Result<(), &'static str> {
    // 1. Enable PCIe Bus Master on RP1.
    // This allows RP1 to send MSI memory writes to the MIP.
    unsafe { RP1.enable_bus_master() };

    // 2. Initialize the MIP.
    // Unmasks the MIP so it can forward signals to the GIC.
    MIP.init();

    // 3. Register GIC as the global IRQ manager.
    generic_exception::asynchronous::register_irq_manager(&GIC);
    
    Ok(())
}

fn driver_uart() -> Result<(), &'static str> {
    // UART0 is interrupt 25 on RP1.
    // This maps to GIC SPI 153 via the MIP (MIP Output 25 -> SPI 153).
    let irq_number = device_driver::IRQNumber::new(153);

    let uart_descriptor =
        generic_driver::DeviceDriverDescriptor::new(&PL011_UART, Some(post_init_uart), Some(irq_number));
    generic_driver::driver_manager().register_driver(uart_descriptor);
    Ok(())
}

fn driver_gpio() -> Result<(), &'static str> {
    let gpio_descriptor = generic_driver::DeviceDriverDescriptor::new(&GPIO, Some(post_init_gpio), None);
    generic_driver::driver_manager().register_driver(gpio_descriptor);
    Ok(())
}

fn driver_interrupt_controller() -> Result<(), &'static str> {
    let gic_descriptor = generic_driver::DeviceDriverDescriptor::new(&GIC, Some(post_init_interrupt_controller), None);
    generic_driver::driver_manager().register_driver(gic_descriptor);
    Ok(())
}

//--------------------------------------------------------------------------------------------------
// Public Code
//--------------------------------------------------------------------------------------------------

/// Initialize the driver subsystem.
///
/// # Safety
///
/// See child function calls.
pub unsafe fn init() -> Result<(), &'static str> {
    static INIT_DONE: AtomicBool = AtomicBool::new(false);
    if INIT_DONE.load(Ordering::Relaxed) {
        return Err("Init already done");
    }

    // Order matters:
    // 1. GPIO: Sets up pins.
    // 2. Interrupt Controller: Sets up GIC + MIP + PCIe Bus Master.
    // 3. UART: Configures UART IRQs (which requires Step 2 to be done).
    driver_gpio()?;
    driver_interrupt_controller()?;
    driver_uart()?;

    INIT_DONE.store(true, Ordering::Relaxed);
    Ok(())
}
