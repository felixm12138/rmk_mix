#![no_main]
#![no_std]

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
        use ::rmk::core_traits::Runnable;

        // The USB dongle has a 0x0 local matrix; keep `matrix` out of `run_all!`
        // so `async_matrix` never calls `select_array` on a zero-length pin array.
        let _ = &mut matrix;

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

        ::rmk::run_all!(
            storage,
            keyboard,
            usb_transport,
            ble_transport,
            pointing_processor,
            layer_scroll_switcher,
            wpm_processor,
            watchdog_runner
        )
        .await;
    }
}
