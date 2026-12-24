#![no_main]
#![no_std]

mod cirque;

use rmk::macros::rmk_peripheral;

// Peripheral #1: Right half (nice!nano v2 + Cirque Pinnacle SPI trackpad)
#[rmk_peripheral(id = 1)]
mod keyboard_peripheral {
    #[register_processor]
    fn cirque_trackpad() {
        crate::cirque::CirqueTrackpad::new(p.SPI2, p.P1_00, p.P0_11, p.P0_22, p.P0_24, p.P1_04)
    }
}
