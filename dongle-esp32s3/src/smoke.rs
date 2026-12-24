#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Level, Output, OutputConfig};

::esp_bootloader_esp_idf::esp_app_desc!();

#[esp_hal::main]
fn main() -> ! {
    esp_println::println!("[SMOKE] 1: before esp_hal::init");
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_println::println!("[SMOKE] 2: hal_init ok");

    // Turn on Waveshare ESP32-S3-LCD-1.47B backlight (GPIO46).
    let _bl = Output::new(p.GPIO46, Level::High, OutputConfig::default());

    let delay = Delay::new();
    let mut tick: u32 = 0;
    loop {
        esp_println::println!("[SMOKE] 3: alive tick {}", tick);
        tick = tick.wrapping_add(1);
        delay.delay_millis(1000);
    }
}
