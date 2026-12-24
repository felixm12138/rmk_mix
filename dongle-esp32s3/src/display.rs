//! Waveshare ESP32-S3-LCD-1.47B ST7789 172x320 IPS status dashboard (320x172 landscape).
//!
//! Pinout (verified from Waveshare ESP32-S3-LCD-1.47B schematic):
//!   - SCLK: GPIO40
//!   - MOSI: GPIO45
//!   - CS:   GPIO42
//!   - DC:   GPIO41
//!   - RST:  GPIO39
//!   - BL:   GPIO46 (active high)
//!   - BOOT: GPIO0  (short press rotates display 180°)

use core::fmt::Write;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Point, Size};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_9X18_BOLD, FONT_10X20};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, CornerRadii, PrimitiveStyle, Rectangle, RoundedRectangle};
use embedded_graphics::text::{Alignment, Baseline, Text};
use esp_hal::Blocking;
use esp_hal::gpio::{Input, Output};
use esp_hal::spi::master::Spi;
use rmk::core_traits::Runnable;
use rmk::embassy_futures::select::{Either, Either3, select, select3};
use rmk::embassy_futures::yield_now;
use rmk::embassy_time::{Duration, Timer};
use rmk::event::{
    ConnectionStatusChangeEvent, ConnectionType, EventSubscriber, LayerChangeEvent,
    LedIndicatorEvent, PeripheralBatteryEvent, PeripheralConnectedEvent, SubscribableEvent,
    WpmUpdateEvent,
};
use rmk::types::battery::{BatteryStatus, ChargeState};

const WIDTH: usize = 320;
const HEIGHT: usize = 172;
const BAND_H: usize = 22;
const BAND_BYTES: usize = WIDTH * BAND_H * 2;
const Y_OFFSET: u16 = 34;

// ST7789 MADCTL orientations for 172x320 panel rotated to 320x172 landscape.
// 0xA0 = Type-C on LEFT, 0x60 = Type-C on RIGHT (180° flip).
const MADCTL_LANDSCAPE_LEFT: u8 = 0xA0;
const MADCTL_LANDSCAPE_RIGHT: u8 = 0x60;

// Dark-mode color palette (RGB565).
const C_BG: Rgb565 = Rgb565::new(1, 3, 3);
const C_TOPBAR: Rgb565 = Rgb565::new(3, 6, 5);
const C_CARD: Rgb565 = Rgb565::new(3, 7, 6);
const C_BORDER: Rgb565 = Rgb565::new(7, 15, 11);
const C_TEXT: Rgb565 = Rgb565::new(29, 59, 29);
const C_MUTED: Rgb565 = Rgb565::new(14, 30, 17);
const C_CYAN: Rgb565 = Rgb565::new(8, 52, 29);
const C_GREEN: Rgb565 = Rgb565::new(6, 50, 13);
const C_YELLOW: Rgb565 = Rgb565::new(30, 50, 5);
const C_ORANGE: Rgb565 = Rgb565::new(31, 34, 4);
const C_RED: Rgb565 = Rgb565::new(30, 14, 9);
const C_BLUE: Rgb565 = Rgb565::new(7, 34, 31);
const C_TRACK: Rgb565 = Rgb565::new(5, 11, 8);
const C_PILL_OFF: Rgb565 = Rgb565::new(6, 12, 9);

static mut BAND_BUF: [u8; BAND_BYTES] = [0; BAND_BYTES];

struct BandCanvas<'a> {
    buf: &'a mut [u8; BAND_BYTES],
    y_off: i32,
    band_h: i32,
}

impl<'a> BandCanvas<'a> {
    fn new(buf: &'a mut [u8; BAND_BYTES], y_off: i32, band_h: i32) -> Self {
        Self { buf, y_off, band_h }
    }

    fn fill_bg(&mut self, color: Rgb565) {
        let [hi, lo] = color.into_storage().to_be_bytes();
        let active_bytes = WIDTH * self.band_h as usize * 2;
        for px in self.buf[..active_bytes].chunks_exact_mut(2) {
            px[0] = hi;
            px[1] = lo;
        }
    }
}

impl OriginDimensions for BandCanvas<'_> {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for BandCanvas<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let y_end = self.y_off + self.band_h;
        for Pixel(Point { x, y }, color) in pixels {
            if x >= 0 && x < WIDTH as i32 && y >= self.y_off && y < y_end {
                let ly = (y - self.y_off) as usize;
                let idx = (ly * WIDTH + x as usize) * 2;
                let [hi, lo] = color.into_storage().to_be_bytes();
                self.buf[idx] = hi;
                self.buf[idx + 1] = lo;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct HalfState {
    connected: bool,
    battery: Option<u8>,
    charging: bool,
}

impl HalfState {
    const fn new() -> Self {
        Self {
            connected: false,
            battery: None,
            charging: false,
        }
    }
}

#[derive(Clone, Copy)]
struct DashboardState {
    host: Option<ConnectionType>,
    ble_profile: u8,
    left: HalfState,
    right: HalfState,
    layer: u8,
    caps_lock: bool,
    wpm: u16,
    flipped: bool,
}

impl DashboardState {
    const fn new() -> Self {
        Self {
            host: None,
            ble_profile: 1,
            left: HalfState::new(),
            right: HalfState::new(),
            layer: 0,
            caps_lock: false,
            wpm: 0,
            flipped: false,
        }
    }
}

struct FmtBuf<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> FmtBuf<N> {
    const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        // SAFETY: `write_str` only appends valid UTF-8 `&str` slices within bounds.
        unsafe { core::str::from_utf8_unchecked(&self.bytes[..self.len]) }
    }
}

impl<const N: usize> Write for FmtBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let n = src.len().min(avail);
        self.bytes[self.len..self.len + n].copy_from_slice(&src[..n]);
        self.len += n;
        Ok(())
    }
}

pub struct DisplayTask<'d> {
    spi: Spi<'d, Blocking>,
    cs: Output<'d>,
    dc: Output<'d>,
    rst: Output<'d>,
    bl: Output<'d>,
    boot_btn: Input<'d>,
    state: DashboardState,
}

impl<'d> DisplayTask<'d> {
    pub fn new(
        spi: Spi<'d, Blocking>,
        cs: Output<'d>,
        dc: Output<'d>,
        rst: Output<'d>,
        bl: Output<'d>,
        boot_btn: Input<'d>,
    ) -> Self {
        Self {
            spi,
            cs,
            dc,
            rst,
            bl,
            boot_btn,
            state: DashboardState::new(),
        }
    }

    fn send_cmd(&mut self, cmd: u8) {
        self.dc.set_low();
        self.cs.set_low();
        let _ = self.spi.write(&[cmd]);
        self.cs.set_high();
    }

    fn send_data(&mut self, data: &[u8]) {
        self.dc.set_high();
        self.cs.set_low();
        let _ = self.spi.write(data);
        self.cs.set_high();
    }

    fn send_cmd_data(&mut self, cmd: u8, data: &[u8]) {
        self.send_cmd(cmd);
        self.send_data(data);
    }

    fn set_window(&mut self, x0: u16, y0: u16, x1: u16, y1: u16) {
        let ys = y0 + Y_OFFSET;
        let ye = y1 + Y_OFFSET;
        self.send_cmd_data(0x2A, &[
            (x0 >> 8) as u8,
            (x0 & 0xFF) as u8,
            (x1 >> 8) as u8,
            (x1 & 0xFF) as u8,
        ]);
        self.send_cmd_data(0x2B, &[
            (ys >> 8) as u8,
            (ys & 0xFF) as u8,
            (ye >> 8) as u8,
            (ye & 0xFF) as u8,
        ]);
        self.send_cmd(0x2C);
    }

    fn set_orientation(&mut self, flipped: bool) {
        let madctl = if flipped {
            MADCTL_LANDSCAPE_RIGHT
        } else {
            MADCTL_LANDSCAPE_LEFT
        };
        self.send_cmd_data(0x36, &[madctl]);
    }

    async fn init_panel(&mut self) {
        self.bl.set_low();
        self.cs.set_high();
        self.dc.set_high();

        // Hardware reset pulse.
        self.rst.set_high();
        Timer::after(Duration::from_millis(10)).await;
        self.rst.set_low();
        Timer::after(Duration::from_millis(20)).await;
        self.rst.set_high();
        Timer::after(Duration::from_millis(120)).await;

        self.send_cmd(0x01); // SWRESET
        Timer::after(Duration::from_millis(150)).await;

        self.send_cmd(0x11); // SLPOUT
        Timer::after(Duration::from_millis(120)).await;

        // 16-bit RGB565 pixel format.
        self.send_cmd_data(0x3A, &[0x55]);
        self.set_orientation(self.state.flipped);

        // Waveshare 1.47" ST7789 IPS tuning parameters.
        self.send_cmd_data(0xB2, &[0x0C, 0x0C, 0x00, 0x33, 0x33]);
        self.send_cmd_data(0xB7, &[0x35]);
        self.send_cmd_data(0xBB, &[0x35]);
        self.send_cmd_data(0xC0, &[0x2C]);
        self.send_cmd_data(0xC2, &[0x01]);
        self.send_cmd_data(0xC3, &[0x13]);
        self.send_cmd_data(0xC4, &[0x20]);
        self.send_cmd_data(0xC6, &[0x0F]);
        self.send_cmd_data(0xD0, &[0xA4, 0xA1]);
        self.send_cmd_data(0xE0, &[
            0xF0, 0x00, 0x04, 0x04, 0x04, 0x05, 0x29, 0x33, 0x3E, 0x38, 0x12, 0x12, 0x28, 0x30,
        ]);
        self.send_cmd_data(0xE1, &[
            0xF0, 0x07, 0x0A, 0x0D, 0x0B, 0x07, 0x28, 0x33, 0x3E, 0x36, 0x14, 0x14, 0x29, 0x32,
        ]);

        self.send_cmd(0x21); // INVON (required for IPS)
        self.send_cmd(0x13); // NORON
        Timer::after(Duration::from_millis(10)).await;
        self.send_cmd(0x29); // DISPON
        Timer::after(Duration::from_millis(50)).await;
    }

    async fn render(&mut self) {
        let state = self.state;
        let mut y = 0usize;
        while y < HEIGHT {
            let bh = (HEIGHT - y).min(BAND_H);
            let byte_len = WIDTH * bh * 2;
            // SAFETY: only `DisplayTask::render` accesses `BAND_BUF`, and never across an `.await`.
            let buf = unsafe { &mut *core::ptr::addr_of_mut!(BAND_BUF) };
            {
                let mut canvas = BandCanvas::new(buf, y as i32, bh as i32);
                canvas.fill_bg(C_BG);
                draw_dashboard(&mut canvas, &state);
            }
            self.set_window(0, y as u16, (WIDTH - 1) as u16, (y + bh - 1) as u16);
            self.send_data(&buf[..byte_len]);
            y += bh;
            yield_now().await;
        }
    }
}

fn draw_card(target: &mut BandCanvas<'_>, x: i32, y: i32, w: u32, h: u32, fill: Rgb565, border: Rgb565) {
    let rect = RoundedRectangle::with_equal_corners(
        Rectangle::new(Point::new(x, y), Size::new(w, h)),
        Size::new(8, 8),
    );
    let _ = rect.into_styled(PrimitiveStyle::with_fill(fill)).draw(target);
    let _ = rect
        .into_styled(PrimitiveStyle::with_stroke(border, 1))
        .draw(target);
}

fn draw_half_card(target: &mut BandCanvas<'_>, x: i32, title: &str, half: HalfState) {
    let border = if half.connected { C_CYAN } else { C_BORDER };
    draw_card(target, x, 34, 150, 72, C_CARD, border);

    let title_style = MonoTextStyle::new(&FONT_9X18_BOLD, C_TEXT);
    let _ = Text::with_baseline(title, Point::new(x + 12, 43), title_style, Baseline::Top)
        .draw(target);

    let (dot_color, status_text) = if half.connected {
        (C_GREEN, "ON")
    } else {
        (C_MUTED, "OFF")
    };
    let _ = Circle::new(Point::new(x + 102, 47), 9)
        .into_styled(PrimitiveStyle::with_fill(dot_color))
        .draw(target);
    let status_style = MonoTextStyle::new(&FONT_6X10, dot_color);
    let _ = Text::with_baseline(status_text, Point::new(x + 115, 47), status_style, Baseline::Top)
        .draw(target);

    // Battery text.
    let mut btxt: FmtBuf<12> = FmtBuf::new();
    let pct = half.battery.unwrap_or(0).min(100);
    let bar_color = if !half.connected && half.battery.is_none() {
        let _ = btxt.write_str("--%");
        C_MUTED
    } else if half.charging {
        if half.battery.is_some() {
            let _ = write!(btxt, "CHG {pct}%");
        } else {
            let _ = btxt.write_str("CHG");
        }
        C_CYAN
    } else if half.battery.is_some() {
        let _ = write!(btxt, "{pct}%");
        if pct >= 50 {
            C_GREEN
        } else if pct >= 20 {
            C_YELLOW
        } else {
            C_RED
        }
    } else {
        let _ = btxt.write_str("--%");
        C_MUTED
    };

    let val_color = if half.connected { C_TEXT } else { C_MUTED };
    let val_style = MonoTextStyle::new(&FONT_10X20, val_color);
    let _ = Text::with_baseline(btxt.as_str(), Point::new(x + 12, 65), val_style, Baseline::Top)
        .draw(target);

    // Battery bar.
    let bar_x = x + 12;
    let bar_y = 90;
    let bar_w = 126u32;
    let bar_h = 8u32;
    let track = RoundedRectangle::new(
        Rectangle::new(Point::new(bar_x, bar_y), Size::new(bar_w, bar_h)),
        CornerRadii::new(Size::new(4, 4)),
    );
    let _ = track
        .into_styled(PrimitiveStyle::with_fill(C_TRACK))
        .draw(target);
    if half.battery.is_some() && pct > 0 {
        let fill_w = ((bar_w * pct as u32) / 100).max(6);
        let fill_rect = RoundedRectangle::new(
            Rectangle::new(Point::new(bar_x, bar_y), Size::new(fill_w, bar_h)),
            CornerRadii::new(Size::new(4, 4)),
        );
        let _ = fill_rect
            .into_styled(PrimitiveStyle::with_fill(bar_color))
            .draw(target);
    }
}

fn draw_dashboard(target: &mut BandCanvas<'_>, state: &DashboardState) {
    // Top bar.
    let _ = Rectangle::new(Point::new(0, 0), Size::new(WIDTH as u32, 28))
        .into_styled(PrimitiveStyle::with_fill(C_TOPBAR))
        .draw(target);
    let _ = Rectangle::new(Point::new(0, 27), Size::new(WIDTH as u32, 1))
        .into_styled(PrimitiveStyle::with_fill(C_BORDER))
        .draw(target);

    let brand_style = MonoTextStyle::new(&FONT_9X18_BOLD, C_CYAN);
    let _ = Text::with_baseline("MIX DONGLE", Point::new(10, 6), brand_style, Baseline::Top)
        .draw(target);

    // Host transport pill on top right.
    let mut host_buf: FmtBuf<8> = FmtBuf::new();
    let (pill_color, pill_text_color) = match state.host {
        Some(ConnectionType::Usb) => {
            let _ = host_buf.write_str("USB");
            (C_GREEN, Rgb565::BLACK)
        }
        Some(ConnectionType::Ble) => {
            let _ = write!(host_buf, "BLE {}", state.ble_profile);
            (C_BLUE, C_TEXT)
        }
        None => {
            let _ = host_buf.write_str("IDLE");
            (C_PILL_OFF, C_MUTED)
        }
    };
    let pill = RoundedRectangle::with_equal_corners(
        Rectangle::new(Point::new(242, 4), Size::new(68, 19)),
        Size::new(6, 6),
    );
    let _ = pill
        .into_styled(PrimitiveStyle::with_fill(pill_color))
        .draw(target);
    let host_style = MonoTextStyle::new(&FONT_6X10, pill_text_color);
    let _ = Text::with_alignment(
        host_buf.as_str(),
        Point::new(276, 17),
        host_style,
        Alignment::Center,
    )
    .draw(target);

    // Middle row: Left & Right half cards.
    draw_half_card(target, 6, "LEFT", state.left);
    draw_half_card(target, 164, "RIGHT", state.right);

    // Bottom row: Layer card.
    draw_card(target, 6, 112, 108, 54, C_CARD, C_BORDER);
    let lbl_style = MonoTextStyle::new(&FONT_6X10, C_MUTED);
    let _ = Text::with_baseline("LAYER", Point::new(16, 120), lbl_style, Baseline::Top)
        .draw(target);
    let layer_label = match state.layer {
        0 => "0 BASE",
        1 => "1 FN",
        2 => "2 SYM",
        3 => "3 BT",
        4 => "4 L4",
        5 => "5 L5",
        _ => "EXT",
    };
    let layer_color = if state.layer == 0 { C_TEXT } else { C_CYAN };
    let _ = Text::with_baseline(
        layer_label,
        Point::new(16, 136),
        MonoTextStyle::new(&FONT_9X18_BOLD, layer_color),
        Baseline::Top,
    )
    .draw(target);

    // Bottom row: Trackpad mode card.
    let is_scroll = state.layer == 1 || state.layer == 2;
    let pad_color = if is_scroll { C_ORANGE } else { C_CYAN };
    draw_card(target, 120, 112, 106, 54, C_CARD, if is_scroll { C_ORANGE } else { C_BORDER });
    let _ = Text::with_baseline("TRACKPAD", Point::new(130, 120), lbl_style, Baseline::Top)
        .draw(target);
    let _ = Text::with_baseline(
        if is_scroll { "SCROLL" } else { "CURSOR" },
        Point::new(130, 136),
        MonoTextStyle::new(&FONT_9X18_BOLD, pad_color),
        Baseline::Top,
    )
    .draw(target);

    // Bottom row: Caps Lock + WPM card.
    draw_card(target, 232, 112, 82, 54, C_CARD, if state.caps_lock { C_ORANGE } else { C_BORDER });
    let caps_fill = if state.caps_lock { C_ORANGE } else { C_PILL_OFF };
    let caps_fg = if state.caps_lock { Rgb565::BLACK } else { C_MUTED };
    let caps_pill = RoundedRectangle::with_equal_corners(
        Rectangle::new(Point::new(244, 120), Size::new(58, 17)),
        Size::new(5, 5),
    );
    let _ = caps_pill
        .into_styled(PrimitiveStyle::with_fill(caps_fill))
        .draw(target);
    let _ = Text::with_alignment(
        "CAPS",
        Point::new(273, 132),
        MonoTextStyle::new(&FONT_6X10, caps_fg),
        Alignment::Center,
    )
    .draw(target);

    let mut wpm_buf: FmtBuf<12> = FmtBuf::new();
    let _ = write!(wpm_buf, "WPM {}", state.wpm.min(999));
    let _ = Text::with_alignment(
        wpm_buf.as_str(),
        Point::new(273, 155),
        MonoTextStyle::new(&FONT_6X10, C_TEXT),
        Alignment::Center,
    )
    .draw(target);
}

impl Runnable for DisplayTask<'_> {
    async fn run(&mut self) -> ! {
        self.init_panel().await;
        self.render().await;
        self.bl.set_high();

        let mut conn_sub = PeripheralConnectedEvent::subscriber();
        let mut bat_sub = PeripheralBatteryEvent::subscriber();
        let mut layer_sub = LayerChangeEvent::subscriber();
        let mut led_sub = LedIndicatorEvent::subscriber();
        let mut wpm_sub = WpmUpdateEvent::subscriber();
        let mut host_sub = ConnectionStatusChangeEvent::subscriber();

        let mut btn_was_low = false;
        let mut dirty = false;

        loop {
            let group_a = select3(
                conn_sub.next_event(),
                bat_sub.next_event(),
                layer_sub.next_event(),
            );
            let group_b = select3(
                led_sub.next_event(),
                wpm_sub.next_event(),
                host_sub.next_event(),
            );
            let events = select(group_a, group_b);

            match select(events, Timer::after(Duration::from_millis(120))).await {
                Either::First(Either::First(ev)) => match ev {
                    Either3::First(e) => {
                        let target = if e.id == 0 {
                            &mut self.state.left
                        } else if e.id == 1 {
                            &mut self.state.right
                        } else {
                            continue;
                        };
                        if target.connected != e.connected {
                            target.connected = e.connected;
                            dirty = true;
                        }
                    }
                    Either3::Second(e) => {
                        let target = if e.id == 0 {
                            &mut self.state.left
                        } else if e.id == 1 {
                            &mut self.state.right
                        } else {
                            continue;
                        };
                        let (battery, charging) = match e.state.0 {
                            BatteryStatus::Available {
                                charge_state,
                                level,
                            } => (level, matches!(charge_state, ChargeState::Charging)),
                            BatteryStatus::Unavailable => (None, false),
                        };
                        if target.battery != battery || target.charging != charging {
                            target.battery = battery;
                            target.charging = charging;
                            dirty = true;
                        }
                    }
                    Either3::Third(e) => {
                        if self.state.layer != e.0 {
                            self.state.layer = e.0;
                            dirty = true;
                        }
                    }
                },
                Either::First(Either::Second(ev)) => match ev {
                    Either3::First(e) => {
                        let caps = e.0.caps_lock();
                        if self.state.caps_lock != caps {
                            self.state.caps_lock = caps;
                            dirty = true;
                        }
                    }
                    Either3::Second(e) => {
                        if self.state.wpm != e.0 {
                            self.state.wpm = e.0;
                            dirty = true;
                        }
                    }
                    Either3::Third(e) => {
                        let host = e.0.decide_active();
                        let profile = e.0.selected.saturating_add(1);
                        if self.state.host != host || self.state.ble_profile != profile {
                            self.state.host = host;
                            self.state.ble_profile = profile;
                            dirty = true;
                        }
                    }
                },
                Either::Second(()) => {
                    // Check onboard BOOT button (GPIO0, active low) to flip landscape 180°.
                    let is_low = self.boot_btn.is_low();
                    if is_low && !btn_was_low {
                        self.state.flipped = !self.state.flipped;
                        self.set_orientation(self.state.flipped);
                        dirty = true;
                    }
                    btn_was_low = is_low;
                }
            }

            if dirty {
                dirty = false;
                self.render().await;
            }
        }
    }
}
