#![no_main]
#![no_std]

use rmk::macros::rmk_central;

// Left half (nice!nano v2): Split Central with 5 BLE host profiles + 1 dedicated Dongle slot
#[rmk_central]
mod keyboard_central {}
