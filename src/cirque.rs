//! Cirque Pinnacle (TM035035 / TM040040) SPI trackpad driver for CUBE_STUDIO MIX.
//!
//! Wiring matches `felixm12138/zmk-mix` (`boards/shields/mix/mix_right.overlay`):
//!   - Bus:  SPIM2 (`p.SPI2`), 1 MHz, SPI Mode 1 (CPOL=0, CPHA=1)
//!   - SCK:  P1_00
//!   - MOSI: P0_11
//!   - MISO: P0_22
//!   - CS:   P0_24 (active LOW)
//!   - DR:   P1_04 (active HIGH)
//!
//! Runs as a `Runnable` processor on the right half (`peripheral2`, id = 1),
//! publishing relative `PointingEvent` deltas and tap-to-click `KeyboardEvent::keycode`
//! events (`MouseBtn1` / `MouseBtn2` / `MouseBtn3`) across the split BLE link.

use defmt::{error, info, warn};
use embassy_nrf::gpio::{Input, Level, Output, OutputDrive, Pull};
use embassy_nrf::mode::Blocking;
use embassy_nrf::spim::{Config as SpimConfig, Frequency, MODE_1, Spim};
use embassy_nrf::{Peri, peripherals};
use embassy_time::{Duration, Instant, Timer};
use rmk::core_traits::Runnable;
use rmk::event::{Axis, AxisEvent, AxisValType, KeyboardEvent, PointingEvent, publish_event_async};
use rmk::types::keycode::HidKeyCode;

const PINNACLE_READ: u8 = 0xA0;
const PINNACLE_WRITE: u8 = 0x80;
const PINNACLE_AUTOINC: u8 = 0xFC;
const PINNACLE_FILLER: u8 = 0xFB;

// Register addresses
const REG_FW_ID: u8 = 0x00;
const REG_STATUS1: u8 = 0x02;
const REG_SYS_CFG: u8 = 0x03;
const REG_FEED_CFG1: u8 = 0x04;
const REG_FEED_CFG2: u8 = 0x05;
const REG_CAL_CFG: u8 = 0x07;
const REG_Z_IDLE: u8 = 0x0A;
const REG_SLEEP_INTERVAL: u8 = 0x0C;
const REG_PACKET0: u8 = 0x12;

const REG_ERA_VALUE: u8 = 0x1B;
const REG_ERA_HIGH_BYTE: u8 = 0x1C;
const REG_ERA_LOW_BYTE: u8 = 0x1D;
const REG_ERA_CONTROL: u8 = 0x1E;

const ERA_CONTROL_READ: u8 = 0x01;
const ERA_CONTROL_WRITE: u8 = 0x02;

const ERA_REG_X_AXIS_WIDE_Z_MIN: u16 = 0x0149;
const ERA_REG_Y_AXIS_WIDE_Z_MIN: u16 = 0x0168;
const ERA_REG_TRACKING_ADC_CONFIG: u16 = 0x0187;

// Sensitivity 2x (matches zmk-mix MIX_CIRQUE_SENSITIVITY = "2x")
const TRACKING_ADC_CONFIG_2X: u8 = 0x40;

const STATUS1_SW_DR: u8 = 0x04;
const SYS_CFG_RESET: u8 = 0x01;
const SYS_CFG_EN_SLEEP: u8 = 0x04;
const FEED_CFG1_EN_FEED: u8 = 0x01;
// EN_IM (0x01) | EN_BTN_SCRL (0x40); taps enabled
const FEED_CFG2_CONFIG: u8 = 0x41;

const PKT0_X_SIGN: u8 = 0x10;
const PKT0_Y_SIGN: u8 = 0x20;

const POINTING_DEVICE_ID: u8 = 0;

pub struct CirqueTrackpad<'d> {
    spi: Spim<'d, Blocking>,
    cs: Output<'d>,
    dr: Input<'d>,
    last_btn: u8,
    acc_x: i16,
    acc_y: i16,
}

impl<'d> CirqueTrackpad<'d> {
    pub fn new(
        spim: Peri<'d, peripherals::SPI2>,
        sck: Peri<'d, peripherals::P1_00>,
        mosi: Peri<'d, peripherals::P0_11>,
        miso: Peri<'d, peripherals::P0_22>,
        cs: Peri<'d, peripherals::P0_24>,
        dr: Peri<'d, peripherals::P1_04>,
    ) -> Self {
        let mut config = SpimConfig::default();
        config.frequency = Frequency::M1;
        config.mode = MODE_1;
        config.orc = PINNACLE_AUTOINC;

        let spi = Spim::new_blocking(spim, sck, mosi, miso, config);
        let cs = Output::new(cs, Level::High, OutputDrive::Standard);
        let dr = Input::new(dr, Pull::Down);

        Self {
            spi,
            cs,
            dr,
            last_btn: 0,
            acc_x: 0,
            acc_y: 0,
        }
    }

    async fn write_reg(&mut self, addr: u8, val: u8) -> Result<(), ()> {
        let tx = [PINNACLE_WRITE | addr, val];
        let mut rx = [0u8; 2];

        self.cs.set_low();
        let res = self.spi.blocking_transfer(&mut rx, &tx);
        self.cs.set_high();

        if res.is_err() {
            warn!("[cirque] SPI write error at reg 0x{:02x}", addr);
            return Err(());
        }
        if rx[1] != PINNACLE_FILLER {
            warn!(
                "[cirque] unexpected write filler at 0x{:02x}: 0x{:02x} 0x{:02x}",
                addr, rx[0], rx[1]
            );
        }

        Timer::after_micros(50).await;
        Ok(())
    }

    fn read_regs(&mut self, addr: u8, out: &mut [u8]) -> Result<(), ()> {
        let n = out.len();
        assert!(n <= 12);

        let mut tx = [PINNACLE_AUTOINC; 16];
        let mut rx = [0u8; 16];
        tx[0] = PINNACLE_READ | addr;

        let total = n + 3;
        self.cs.set_low();
        let res = self.spi.blocking_transfer(&mut rx[..total], &tx[..total]);
        self.cs.set_high();

        if res.is_err() {
            warn!("[cirque] SPI read error at reg 0x{:02x}", addr);
            return Err(());
        }

        out.copy_from_slice(&rx[3..total]);
        Ok(())
    }

    async fn wait_era_idle(&mut self) -> Result<(), ()> {
        let mut ctrl = [0u8; 1];
        for _ in 0..200 {
            self.read_regs(REG_ERA_CONTROL, &mut ctrl)?;
            if ctrl[0] == 0x00 {
                return Ok(());
            }
            Timer::after_millis(1).await;
        }
        warn!("[cirque] ERA command timeout");
        Err(())
    }

    async fn era_read(&mut self, addr: u16) -> Result<u8, ()> {
        self.write_reg(REG_ERA_HIGH_BYTE, (addr >> 8) as u8).await?;
        self.write_reg(REG_ERA_LOW_BYTE, (addr & 0xFF) as u8).await?;
        self.write_reg(REG_ERA_CONTROL, ERA_CONTROL_READ).await?;
        self.wait_era_idle().await?;

        let mut val = [0u8; 1];
        self.read_regs(REG_ERA_VALUE, &mut val)?;
        self.write_reg(REG_STATUS1, 0).await?;
        Ok(val[0])
    }

    async fn era_write(&mut self, addr: u16, val: u8) -> Result<(), ()> {
        self.write_reg(REG_ERA_VALUE, val).await?;
        self.write_reg(REG_ERA_HIGH_BYTE, (addr >> 8) as u8).await?;
        self.write_reg(REG_ERA_LOW_BYTE, (addr & 0xFF) as u8).await?;
        self.write_reg(REG_ERA_CONTROL, ERA_CONTROL_WRITE).await?;
        self.wait_era_idle().await?;
        self.write_reg(REG_STATUS1, 0).await?;
        Ok(())
    }

    async fn init_sensor(&mut self) -> Result<(), ()> {
        let mut id = [0u8; 2];
        self.read_regs(REG_FW_ID, &mut id)?;
        info!("[cirque] FW ID: 0x{:02x}, Ver: 0x{:02x}", id[0], id[1]);
        if (id[0] == 0x00 && id[1] == 0x00) || (id[0] == 0xFF && id[1] == 0xFF) {
            return Err(());
        }

        Timer::after_millis(10).await;
        self.write_reg(REG_STATUS1, 0).await?;
        Timer::after_micros(50).await;

        // Soft reset
        self.write_reg(REG_SYS_CFG, SYS_CFG_RESET).await?;
        Timer::after_millis(20).await;

        // Z-idle packet count (3 + 2 pad matches zmk-mix driver)
        self.write_reg(REG_Z_IDLE, 5).await?;

        // ADC tracking sensitivity: 2x
        let adc = self.era_read(ERA_REG_TRACKING_ADC_CONFIG).await?;
        let new_adc = (adc & 0x3F) | TRACKING_ADC_CONFIG_2X;
        self.era_write(ERA_REG_TRACKING_ADC_CONFIG, new_adc).await?;

        // Edge sensitivity tuning
        self.era_write(ERA_REG_X_AXIS_WIDE_Z_MIN, 5).await?;
        self.era_write(ERA_REG_Y_AXIS_WIDE_Z_MIN, 4).await?;

        // Force recalibration
        let mut cal = [0u8; 1];
        self.read_regs(REG_CAL_CFG, &mut cal)?;
        self.write_reg(REG_CAL_CFG, cal[0] | 0x01).await?;
        let cal_deadline = Instant::now() + Duration::from_millis(500);
        loop {
            self.read_regs(REG_CAL_CFG, &mut cal)?;
            if (cal[0] & 0x01) == 0 {
                break;
            }
            if Instant::now() >= cal_deadline {
                warn!("[cirque] calibration timeout");
                break;
            }
            Timer::after_millis(2).await;
        }

        // Enable hardware sleep
        let mut sys_cfg = [0u8; 1];
        self.read_regs(REG_SYS_CFG, &mut sys_cfg)?;
        self.write_reg(REG_SYS_CFG, sys_cfg[0] | SYS_CFG_EN_SLEEP)
            .await?;
        self.write_reg(REG_SLEEP_INTERVAL, 255).await?;

        // Relative mode with hardware taps enabled
        self.write_reg(REG_FEED_CFG2, FEED_CFG2_CONFIG).await?;
        self.write_reg(REG_FEED_CFG1, FEED_CFG1_EN_FEED).await?;
        self.write_reg(REG_STATUS1, 0).await?;
        self.write_reg(REG_FEED_CFG1, FEED_CFG1_EN_FEED).await?;

        info!("[cirque] initialized successfully (2x sensitivity, rel + taps + sleep)");
        Ok(())
    }

    async fn read_and_accumulate(&mut self) -> bool {
        let mut status = [0u8; 1];
        if self.read_regs(REG_STATUS1, &mut status).is_err() {
            return false;
        }
        if status[0] == 0xFF || (status[0] & STATUS1_SW_DR) == 0 {
            return false;
        }

        let mut pkt = [0u8; 3];
        if self.read_regs(REG_PACKET0, &mut pkt).is_err() {
            return false;
        }
        let _ = self.write_reg(REG_STATUS1, 0).await;

        let pkt0 = pkt[0];
        let mut raw_dx = pkt[1];
        let mut raw_dy = pkt[2];
        if (pkt0 & PKT0_X_SIGN) != 0 {
            raw_dx |= 0x80;
        }
        if (pkt0 & PKT0_Y_SIGN) != 0 {
            raw_dy |= 0x80;
        }
        let dx = raw_dx as i8;
        let dy = raw_dy as i8;

        self.acc_x = self.acc_x.saturating_add(dx as i16);
        self.acc_y = self.acc_y.saturating_add(dy as i16);

        let btn = pkt0 & 0x07;
        for (bit, kc) in [
            (0x01u8, HidKeyCode::MouseBtn1),
            (0x02u8, HidKeyCode::MouseBtn2),
            (0x04u8, HidKeyCode::MouseBtn3),
        ] {
            if (btn & bit) != (self.last_btn & bit) {
                publish_event_async(KeyboardEvent::keycode(kc, (btn & bit) != 0)).await;
            }
        }
        self.last_btn = btn;

        true
    }
}

impl Runnable for CirqueTrackpad<'_> {
    async fn run(&mut self) -> ! {
        Timer::after_millis(200).await;

        let mut ok = false;
        for attempt in 1..=5 {
            info!("[cirque] init attempt {}/5", attempt);
            if self.init_sensor().await.is_ok() {
                ok = true;
                break;
            }
            Timer::after_millis(250).await;
        }

        if !ok {
            error!("[cirque] initialization failed after 5 attempts; trackpad disabled");
            core::future::pending::<()>().await;
            unreachable!()
        }

        let mut last_active = Instant::now();
        let mut last_report = Instant::now();

        loop {
            if self.dr.is_high() && self.read_and_accumulate().await {
                last_active = Instant::now();
            }

            if (self.acc_x != 0 || self.acc_y != 0)
                && last_report.elapsed() >= Duration::from_millis(8)
            {
                let event = PointingEvent {
                    device_id: POINTING_DEVICE_ID,
                    axes: [
                        AxisEvent {
                            typ: AxisValType::Rel,
                            axis: Axis::X,
                            value: self.acc_x,
                        },
                        AxisEvent {
                            typ: AxisValType::Rel,
                            axis: Axis::Y,
                            value: self.acc_y,
                        },
                        AxisEvent {
                            typ: AxisValType::Rel,
                            axis: Axis::Z,
                            value: 0,
                        },
                    ],
                };
                self.acc_x = 0;
                self.acc_y = 0;
                last_report = Instant::now();
                publish_event_async(event).await;
            }

            let delay = if last_active.elapsed() < Duration::from_secs(2) {
                Duration::from_millis(4)
            } else {
                Duration::from_millis(20)
            };
            Timer::after(delay).await;
        }
    }
}
