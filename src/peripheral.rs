#![no_main]
#![no_std]

use rmk::macros::rmk_peripheral;

// Right half (nice!nano v2): Split Peripheral #0
#[rmk_peripheral(id = 0)]
mod keyboard_peripheral {}
