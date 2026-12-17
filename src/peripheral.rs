#![no_main]
#![no_std]

use rmk::macros::rmk_peripheral;

// Peripheral #0: Left half (nice!nano v2)
#[rmk_peripheral(id = 0)]
mod keyboard_peripheral {}
