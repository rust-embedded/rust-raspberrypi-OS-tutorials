// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright (c) 2018-2023 Andre Richter <andre.o.richter@gmail.com>

// Rust embedded logo for `make doc`.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/rust-embedded/wg/master/assets/logo/ewg-logo-blue-white-on-transparent.png"
)]

//! The `kernel` binary.

#![feature(format_args_nl)]
#![no_main]
#![no_std]

use libkernel::{bsp, cpu, driver, exception, info, memory, state};

/// Early init code.
#[no_mangle]
unsafe fn kernel_init() -> ! {
    use memory::mmu::interface::MMU;

    exception::handling_init();

    if let Err(string) = memory::mmu::mmu().enable_mmu_and_caching() {
        panic!("MMU: {}", string);
    }

    // Initialize the BSP driver subsystem.
    if let Err(x) = bsp::driver::init() {
        panic!("Error initializing BSP driver subsystem: {}", x);
    }

    // Initialize all device drivers.
    driver::driver_manager().init_drivers_and_irqs();

    // Announce conclusion of the kernel_init() phase.
    state::state_manager().transition_to_single_core_main();

    // Transition from unsafe to safe.
    kernel_main()
}

/// The main function running after the early init.
fn kernel_main() -> ! {
    info!("{}", libkernel::version());
    info!("Booting on: {}", bsp::board_name());

    info!("MMU online. Special regions:");
    bsp::memory::mmu::virt_mem_layout().print_layout();

    let (_, privilege_level) = exception::current_privilege_level();
    info!("Current privilege level: {}", privilege_level);

    info!("Exception handling state:");
    exception::asynchronous::print_state();

    info!("Drivers loaded:");
    driver::driver_manager().enumerate();

    info!("Registered IRQ handlers:");
    exception::asynchronous::irq_manager().print_handler();

    // --- DIAGNOSTIC START ---
    #[cfg(feature = "bsp_rpi5")]
    unsafe {
        use libkernel::bsp::interrupt_debug;
        
        info!("---------------------------------------------------");
        info!("PI 5 INTERRUPT DIAGNOSTIC MODE");
        info!("---------------------------------------------------");
        
        info!("Initial Config Audit:");
        interrupt_debug::dump_state();

        info!("---------------------------------------------------");
        info!("Unmasking IRQs and FIQs...");
        exception::asynchronous::local_irq_unmask();
        exception::asynchronous::local_fiq_unmask();

        info!("Please type characters now...");
        
        interrupt_debug::wait_for_data();
        
        for _ in 0..5000000 { cpu::nop(); }
        
        info!("---------------------------------------------------");
        info!("State After Data RX:");
        interrupt_debug::dump_state();

        loop {
            cpu::wait_forever();
        }
    }
    // --- DIAGNOSTIC END ---

    #[cfg(not(feature = "bsp_rpi5"))]
    {
        info!("Echoing input now");
        cpu::wait_forever();
    }
}
