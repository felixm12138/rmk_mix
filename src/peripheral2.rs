#![no_main]
#![no_std]

use rmk::macros::rmk_peripheral;

// Peripheral #1: Right half (nice!nano v2)
#[rmk_peripheral(id = 1)]
mod keyboard_peripheral {}
