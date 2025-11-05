// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2025 Andre Richter <andre.o.richter@gmail.com>
// Copyright (c) 2025 Devansh Lodha <devanshlodha12@gmail.com>

//! BSP driver support for the Raspberry Pi 5.

use super::memory::map::mmio;
use crate::{bsp::device_driver, console, driver as generic_driver};
use core::sync::atomic::{AtomicBool, Ordering};

// Needed to call the .init() method on the UART driver.
#[cfg(feature = "test_build")]
use crate::driver::interface::DeviceDriver;

//--------------------------------------------------------------------------------------------------
// Global instances
//--------------------------------------------------------------------------------------------------

static PL011_UART: device_driver::PL011Uart =
    unsafe { device_driver::PL011Uart::new(mmio::PL011_UART_START) };

static GPIO: device_driver::GPIO =
    unsafe { device_driver::GPIO::new(mmio::GPIO_START, mmio::PADS_BANK0_START) };

//--------------------------------------------------------------------------------------------------
// Private Code
//--------------------------------------------------------------------------------------------------

/// This must be called only after successful init of the UART driver.
fn post_init_uart() -> Result<(), &'static str> {
    console::register_console(&PL011_UART);
    Ok(())
}

/// This must be called only after successful init of the GPIO driver.
fn post_init_gpio() -> Result<(), &'static str> {
    GPIO.map_pl011_uart();
    Ok(())
}

fn driver_uart() -> Result<(), &'static str> {
    let uart_descriptor =
        generic_driver::DeviceDriverDescriptor::new(&PL011_UART, Some(post_init_uart));
    generic_driver::driver_manager().register_driver(uart_descriptor);
    Ok(())
}

fn driver_gpio() -> Result<(), &'static str> {
    let gpio_descriptor = generic_driver::DeviceDriverDescriptor::new(&GPIO, Some(post_init_gpio));
    generic_driver::driver_manager().register_driver(gpio_descriptor);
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

    // On the Raspberry Pi 5, GPIO pins must be configured for their peripheral
    // function (e.g., UART) before the peripheral itself is initialized.
    driver_gpio()?;
    driver_uart()?;

    INIT_DONE.store(true, Ordering::Relaxed);
    Ok(())
}

/// Bring up the console for testing purposes.
///
/// # Note
///
/// This is named `qemu_bring_up_console` in the original RPi3/4 code because for QEMU, no real
/// hardware setup is needed. For the Pi 5, we are running on hardware, so this function
/// must perform the actual, minimal hardware initialization.
#[cfg(feature = "test_build")]
pub unsafe fn qemu_bring_up_console() {
    // This sequence is critical for the RPi5.
    // 1. Initialize GPIO and map UART pins.
    GPIO.map_pl011_uart();

    // 2. Initialize the UART driver.
    PL011_UART.init().unwrap();

    // 3. Register the console.
    console::register_console(&PL011_UART);
}
