#![no_main]
#![no_std]

mod big_digits;
mod cube_logo;
mod display;

use rmk::core_traits::Runnable;
use rmk::event::{
    CursorConfig, EventSubscriber, LayerChangeEvent, PointingMode, PointingProcessorEvent,
    ScrollAxis, ScrollConfig, SubscribableEvent, publish_event_async,
};
use rmk::macros::rmk_central;

const CIRQUE_DEVICE_ID: u8 = 0;

/// Cursor mode matching `zmk-mix`: Y-inverted, 5/2 speed.
fn cursor_mode() -> PointingMode {
    PointingMode::Cursor(CursorConfig {
        multiplier_x: 5,
        multiplier_y: 5,
        divisor_x: 2,
        divisor_y: 2,
        invert_x: false,
        invert_y: true,
    })
}

/// Scroll mode matching `zmk-mix`: X-inverted, 1/30 speed on Layers 1 and 2.
fn scroll_mode() -> PointingMode {
    PointingMode::Scroll(ScrollConfig {
        wheel: ScrollAxis {
            multiplier: 1,
            divisor: 30,
            invert: false,
        },
        pan: ScrollAxis {
            multiplier: 1,
            divisor: 30,
            invert: true,
        },
    })
}

struct LayerScrollSwitcher;

impl Runnable for LayerScrollSwitcher {
    async fn run(&mut self) -> ! {
        let mut sub = LayerChangeEvent::subscriber();
        let mut is_scroll = false;
        loop {
            let layer = sub.next_event().await.0;
            let want_scroll = layer == 1 || layer == 2;
            if want_scroll != is_scroll {
                is_scroll = want_scroll;
                let mode = if is_scroll {
                    scroll_mode()
                } else {
                    cursor_mode()
                };
                publish_event_async(PointingProcessorEvent {
                    device_id: CIRQUE_DEVICE_ID,
                    mode,
                })
                .await;
            }
        }
    }
}

#[rmk_central]
mod keyboard_central {
    #[Override(entry)]
    fn run() {
        use ::esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull};
        use ::esp_hal::spi::Mode;
        use ::esp_hal::spi::master::{Config as SpiConfig, Spi};
        use ::esp_hal::time::Rate;
        use ::rmk::core_traits::Runnable;

        ::esp_println::println!("[BOOT] 5: entry run_all");

        // The USB dongle has a 0x0 local matrix; keep `matrix` out of `run_all!`.
        let _ = &mut matrix;

        // Waveshare ESP32-S3-LCD-1.47B ST7789 172x320 IPS display over SPI2 (40 MHz).
        let lcd_spi = Spi::new(
            p.SPI2,
            SpiConfig::default()
                .with_frequency(Rate::from_mhz(40))
                .with_mode(Mode::_0),
        )
        .unwrap()
        .with_sck(p.GPIO40)
        .with_mosi(p.GPIO45);
        let lcd_cs = Output::new(p.GPIO42, Level::High, OutputConfig::default());
        let lcd_dc = Output::new(p.GPIO41, Level::High, OutputConfig::default());
        let lcd_rst = Output::new(p.GPIO39, Level::High, OutputConfig::default());
        let lcd_bl = Output::new(p.GPIO46, Level::Low, OutputConfig::default());
        let boot_btn = Input::new(p.GPIO0, InputConfig::default().with_pull(Pull::Up));
        let mut display_task =
            crate::display::DisplayTask::new(lcd_spi, lcd_cs, lcd_dc, lcd_rst, lcd_bl, boot_btn);

        let mut pointing_processor = ::rmk::input_device::pointing::PointingProcessor::new(
            &keymap,
            ::rmk::input_device::pointing::PointingProcessorConfig {
                device_id: crate::CIRQUE_DEVICE_ID,
                ..Default::default()
            },
        );
        pointing_processor.set_pointing_mode(crate::cursor_mode());
        let mut layer_scroll_switcher = crate::LayerScrollSwitcher;

        let mut wpm_processor = ::rmk::processor::builtin::wpm::WpmProcessor::new();
        let mut usb_transport =
            ::rmk::usb::UsbTransport::new(driver, rmk_config.device_config.clone())
                .with_host_service(&host_service);
        let mut ble_transport = ::rmk::ble::BleTransport::new(
            ble_controller,
            ble_addr,
            rmk_config,
            [
                // Peripheral #0: Left half (rows 0..5, cols 0..6)
                ::rmk::split::PeripheralMatrixConfig {
                    rows: 5,
                    cols: 6,
                    row_offset: 0,
                    col_offset: 0,
                },
                // Peripheral #1: Right half (rows 5..10, cols 0..6)
                ::rmk::split::PeripheralMatrixConfig {
                    rows: 5,
                    cols: 6,
                    row_offset: 5,
                    col_offset: 0,
                },
            ],
        )
        .with_host_service(&host_service);

        ::esp_println::println!("[BOOT] 6: lcd+usb ready");

        ::rmk::run_all!(
            storage,
            keyboard,
            usb_transport,
            ble_transport,
            pointing_processor,
            layer_scroll_switcher,
            wpm_processor,
            display_task
        )
        .await;
    }
}
