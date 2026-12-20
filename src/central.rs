#![no_main]
#![no_std]

use rmk::macros::rmk_central;

#[rmk_central]
mod keyboard_central {
    #[Override(entry)]
    fn run() {
        use ::rmk::core_traits::Runnable;

        // The USB dongle has a 0x0 local matrix; keep `matrix` out of `run_all!`
        // so `async_matrix` never calls `select_array` on a zero-length pin array.
        let _ = &mut matrix;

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
            wpm_processor,
            watchdog_runner
        )
        .await;
    }
}
