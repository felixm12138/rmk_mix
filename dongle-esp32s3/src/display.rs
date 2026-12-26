//! Waveshare ESP32-S3-LCD-1.47B ST7789 172x320 IPS status dashboard (320x172 landscape).
//!
//! Design: Scheme B "Split Monolith" styled after https://cubekb.com
//!   - Strict monochrome palette (#030303 / #111113 / #242428 / #FFFFFF)
//!   - Single warm champagne-gold accent (#D8A56C) — no green/rainbow clutter
//!   - Official CUBE wordmark (alpha-blended from cubekb.com/cube-logo.png)
//!   - Smooth anti-aliased big numeric battery readouts
//!
//! Pinout (verified from Waveshare ESP32-S3-LCD-1.47B schematic):
//!   - SCLK: GPIO40, MOSI: GPIO45, CS: GPIO42, DC: GPIO41, RST: GPIO39, BL: GPIO46
//!   - BOOT: GPIO0 (short press toggles 180° landscape flip)

use core::fmt::Write;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Point, Size};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_6X12};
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

use crate::big_digits;
use crate::cube_logo::{LOGO_ALPHA, LOGO_H, LOGO_W};

const WIDTH: usize = 320;
const HEIGHT: usize = 172;
const BAND_H: usize = 22;
const BAND_BYTES: usize = WIDTH * BAND_H * 2;
const Y_OFFSET: u16 = 34;

// ST7789 MADCTL orientations for 172x320 panel rotated to 320x172 landscape.
// 0xA0 = Type-C on LEFT, 0x60 = Type-C on RIGHT (180° flip).
const MADCTL_LANDSCAPE_LEFT: u8 = 0xA0;
const MADCTL_LANDSCAPE_RIGHT: u8 = 0x60;

// Strict Cube_Studio monochrome + champagne gold palette (RGB565).
const C_BG: Rgb565 = Rgb565::new(0, 1, 0);          // ~#030303 pure OLED black
const C_SURFACE: Rgb565 = Rgb565::new(2, 4, 2);     // ~#111113 matte charcoal
const C_HAIR: Rgb565 = Rgb565::new(4, 9, 5);        // ~#242428 subtle hairline
const C_HAIR_ON: Rgb565 = Rgb565::new(7, 14, 8);    // ~#3A3A40 connected module edge
const C_WHITE: Rgb565 = Rgb565::new(31, 63, 31);    // #FFFFFF primary text & active bar
const C_SEC: Rgb565 = Rgb565::new(21, 42, 22);      // ~#A8A8B0 secondary text
const C_MUTED: Rgb565 = Rgb565::new(13, 27, 14);    // ~#6E6E75 muted labels
const C_DIM: Rgb565 = Rgb565::new(7, 15, 8);        // ~#3E3E44 inactive pills/dots
const C_GOLD: Rgb565 = Rgb565::new(27, 41, 13);     // ~#D8A56C brand champagne gold
const C_GOLD_BG: Rgb565 = Rgb565::new(4, 7, 2);     // ~#221B12 warm gold tint
const C_TRACK: Rgb565 = Rgb565::new(3, 7, 4);       // ~#1E1E22 bar track

static mut BAND_BUF: [u8; BAND_BYTES] = [0; BAND_BYTES];

fn blend_rgb565(bg: Rgb565, fg: Rgb565, alpha: u8) -> Rgb565 {
    let a = alpha as u16;
    let inv = 255 - a;
    let r = (bg.r() as u16 * inv + fg.r() as u16 * a + 127) / 255;
    let g = (bg.g() as u16 * inv + fg.g() as u16 * a + 127) / 255;
    let b = (bg.b() as u16 * inv + fg.b() as u16 * a + 127) / 255;
    Rgb565::new(r as u8, g as u8, b as u8)
}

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

    fn blend_pixel(&mut self, x: i32, y: i32, fg: Rgb565, alpha: u8) {
        if alpha == 0 || x < 0 || x >= WIDTH as i32 || y < self.y_off || y >= self.y_off + self.band_h {
            return;
        }
        let ly = (y - self.y_off) as usize;
        let idx = (ly * WIDTH + x as usize) * 2;
        let out = if alpha == 255 {
            fg
        } else {
            let raw = u16::from_be_bytes([self.buf[idx], self.buf[idx + 1]]);
            let bg = Rgb565::from(embedded_graphics::pixelcolor::raw::RawU16::new(raw));
            blend_rgb565(bg, fg, alpha)
        };
        let [hi, lo] = out.into_storage().to_be_bytes();
        self.buf[idx] = hi;
        self.buf[idx + 1] = lo;
    }

    fn draw_alpha_bitmap(&mut self, x0: i32, y0: i32, w: usize, h: usize, data: &[u8], fg: Rgb565) {
        let y_end = self.y_off + self.band_h;
        let sy_start = (self.y_off - y0).max(0) as usize;
        let sy_end = (y_end - y0).max(0).min(h as i32) as usize;
        for sy in sy_start..sy_end {
            let dy = y0 + sy as i32;
            let row_off = sy * w;
            for sx in 0..w {
                let a = data[row_off + sx];
                if a > 4 {
                    self.blend_pixel(x0 + sx as i32, dy, fg, a);
                }
            }
        }
    }

    fn draw_big_centered(&mut self, text: &str, cx: i32, y0: i32, fg: Rgb565) {
        let spacing = 2usize;
        let mut total_w = 0usize;
        let mut count = 0usize;
        for ch in text.chars() {
            if let Some(g) = big_digits::glyph(ch) {
                total_w += g.w;
                count += 1;
            }
        }
        if count > 1 {
            total_w += (count - 1) * spacing;
        }
        let mut x = cx - (total_w as i32 / 2);
        for ch in text.chars() {
            if let Some(g) = big_digits::glyph(ch) {
                self.draw_alpha_bitmap(x, y0, g.w, big_digits::GLYPH_H, g.data, fg);
                x += (g.w + spacing) as i32;
            }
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

        self.send_cmd_data(0x3A, &[0x55]); // 16-bit RGB565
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

fn draw_pill(target: &mut BandCanvas<'_>, x: i32, y: i32, w: u32, h: u32, r: u32, fill: Rgb565, border: Rgb565) {
    let rect = RoundedRectangle::with_equal_corners(
        Rectangle::new(Point::new(x, y), Size::new(w, h)),
        Size::new(r, r),
    );
    let _ = rect.into_styled(PrimitiveStyle::with_fill(fill)).draw(target);
    let _ = rect
        .into_styled(PrimitiveStyle::with_stroke(border, 1))
        .draw(target);
}

fn draw_split_module(target: &mut BandCanvas<'_>, x: i32, label: &str, half: HalfState) {
    let w = 138u32;
    let h = 84u32;
    let y = 37i32;
    let border = if half.connected { C_HAIR_ON } else { C_HAIR };
    draw_pill(target, x, y, w, h, 12, C_SURFACE, border);

    // Status dot: warm champagne gold when online, dim gray when offline.
    let dot_color = if half.connected { C_GOLD } else { C_DIM };
    let _ = Circle::new(Point::new(x + 14, y + 13), 5)
        .into_styled(PrimitiveStyle::with_fill(dot_color))
        .draw(target);

    let lbl_color = if half.connected { C_SEC } else { C_MUTED };
    let _ = Text::with_baseline(
        label,
        Point::new(x + 24, y + 11),
        MonoTextStyle::new(&FONT_6X10, lbl_color),
        Baseline::Top,
    )
    .draw(target);

    // Subtle right-aligned charging tag in gold when charging.
    if half.charging {
        let _ = Text::with_alignment(
            "CHG",
            Point::new(x + w as i32 - 14, y + 18),
            MonoTextStyle::new(&FONT_6X10, C_GOLD),
            Alignment::Right,
        )
        .draw(target);
    }

    // Hero centered smooth battery percentage.
    let mut btxt: FmtBuf<8> = FmtBuf::new();
    let pct = half.battery.unwrap_or(0).min(100);
    if half.battery.is_some() {
        let _ = write!(btxt, "{pct}%");
    } else {
        let _ = btxt.write_str("--%");
    }
    let val_color = if half.connected { C_WHITE } else { C_MUTED };
    target.draw_big_centered(btxt.as_str(), x + (w as i32 / 2), y + 29, val_color);

    // Slim 3px battery bar: clean white normally, champagne gold when charging, muted when offline.
    let bar_x = x + 14;
    let bar_y = y + 68;
    let bar_w = 110u32;
    let bar_h = 3u32;
    let track = RoundedRectangle::new(
        Rectangle::new(Point::new(bar_x, bar_y), Size::new(bar_w, bar_h)),
        CornerRadii::new(Size::new(1, 1)),
    );
    let _ = track
        .into_styled(PrimitiveStyle::with_fill(C_TRACK))
        .draw(target);

    if half.battery.is_some() && pct > 0 {
        let fill_w = ((bar_w * pct as u32) / 100).max(4);
        let bar_color = if half.charging {
            C_GOLD
        } else if half.connected {
            C_WHITE
        } else {
            C_MUTED
        };
        let fill_rect = RoundedRectangle::new(
            Rectangle::new(Point::new(bar_x, bar_y), Size::new(fill_w, bar_h)),
            CornerRadii::new(Size::new(1, 1)),
        );
        let _ = fill_rect
            .into_styled(PrimitiveStyle::with_fill(bar_color))
            .draw(target);
    }
}

fn draw_dashboard(target: &mut BandCanvas<'_>, state: &DashboardState) {
    // --- Top bar: official CUBE logo + host status dot + WPM ---
    target.draw_alpha_bitmap(16, 12, LOGO_W, LOGO_H, &LOGO_ALPHA, C_WHITE);

    let mut host_buf: FmtBuf<8> = FmtBuf::new();
    let (dot_color, host_color) = match state.host {
        Some(ConnectionType::Usb) => {
            let _ = host_buf.write_str("USB");
            (C_GOLD, C_SEC)
        }
        Some(ConnectionType::Ble) => {
            let _ = write!(host_buf, "BLE {}", state.ble_profile);
            (C_GOLD, C_SEC)
        }
        None => {
            let _ = host_buf.write_str("IDLE");
            (C_DIM, C_MUTED)
        }
    };
    let _ = Circle::new(Point::new(94, 16), 5)
        .into_styled(PrimitiveStyle::with_fill(dot_color))
        .draw(target);
    let _ = Text::with_baseline(
        host_buf.as_str(),
        Point::new(104, 14),
        MonoTextStyle::new(&FONT_6X10, host_color),
        Baseline::Top,
    )
    .draw(target);

    let mut wpm_buf: FmtBuf<12> = FmtBuf::new();
    let _ = write!(wpm_buf, "{} WPM", state.wpm.min(999));
    let _ = Text::with_alignment(
        wpm_buf.as_str(),
        Point::new(304, 21),
        MonoTextStyle::new(&FONT_6X10, C_MUTED),
        Alignment::Right,
    )
    .draw(target);

    // --- Middle: symmetrical Left & Right split modules ---
    draw_split_module(target, 16, "LEFT", state.left);
    draw_split_module(target, 166, "RIGHT", state.right);

    // --- Bottom: layer pill strip (echoing cubekb.com/wiki/products/mix) + SCR/CUR + CAPS ---
    let mut lx = 16i32;
    let ly = 136i32;
    let lh = 22u32;
    for idx in 0u8..4 {
        let active = state.layer == idx;
        if active {
            let label = match idx {
                0 => "0 Base",
                1 => "1 FN",
                2 => "2 Sym",
                _ => "3 BT",
            };
            let pw = 66u32;
            draw_pill(target, lx, ly, pw, lh, 11, C_GOLD_BG, C_GOLD);
            let _ = Text::with_alignment(
                label,
                Point::new(lx + pw as i32 / 2, ly + 15),
                MonoTextStyle::new(&FONT_6X12, C_GOLD),
                Alignment::Center,
            )
            .draw(target);
            lx += pw as i32 + 6;
        } else {
            let num = match idx {
                0 => "0",
                1 => "1",
                2 => "2",
                _ => "3",
            };
            let pw = 24u32;
            draw_pill(target, lx, ly, pw, lh, 11, C_SURFACE, C_HAIR);
            let _ = Text::with_alignment(
                num,
                Point::new(lx + pw as i32 / 2, ly + 15),
                MonoTextStyle::new(&FONT_6X10, C_MUTED),
                Alignment::Center,
            )
            .draw(target);
            lx += pw as i32 + 6;
        }
    }

    // Extra badge if layer >= 4 (spare Vial layers)
    if state.layer >= 4 {
        let lbl = if state.layer == 4 { "L4" } else { "L5" };
        draw_pill(target, lx, ly, 28, lh, 11, C_GOLD_BG, C_GOLD);
        let _ = Text::with_alignment(
            lbl,
            Point::new(lx + 14, ly + 15),
            MonoTextStyle::new(&FONT_6X10, C_GOLD),
            Alignment::Center,
        )
        .draw(target);
    }

    // Trackpad chip: monochrome CUR normally, champagne gold SCR on Layer 1/2.
    let is_scroll = state.layer == 1 || state.layer == 2;
    let (tp_fill, tp_border, tp_fg, tp_txt) = if is_scroll {
        (C_GOLD_BG, C_GOLD, C_GOLD, "SCR")
    } else {
        (C_SURFACE, C_HAIR, C_SEC, "CUR")
    };
    draw_pill(target, 216, ly, 42, lh, 6, tp_fill, tp_border);
    let _ = Text::with_alignment(
        tp_txt,
        Point::new(237, ly + 15),
        MonoTextStyle::new(&FONT_6X10, tp_fg),
        Alignment::Center,
    )
    .draw(target);

    // CAPS chip: crisp inverted pure white when active, dim outline when off.
    let (caps_fill, caps_border, caps_fg) = if state.caps_lock {
        (C_WHITE, C_WHITE, C_BG)
    } else {
        (C_SURFACE, C_HAIR, C_DIM)
    };
    draw_pill(target, 264, ly, 40, lh, 6, caps_fill, caps_border);
    let _ = Text::with_alignment(
        "CAPS",
        Point::new(284, ly + 15),
        MonoTextStyle::new(&FONT_6X10, caps_fg),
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
        let mut btn_hold_ticks: u16 = 0;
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
                    // Onboard BOOT button (GPIO0, active low):
                    //   - Short press (< 2 s on release): flip landscape 180°.
                    //   - Long press (>= 4 s): clear peer bonds and reboot.
                    let is_low = self.boot_btn.is_low();
                    if is_low {
                        btn_hold_ticks = btn_hold_ticks.saturating_add(1);
                        if btn_hold_ticks >= 33 {
                            ::rmk::event::publish_event_async(::rmk::event::ClearPeerEvent).await;
                            Timer::after(Duration::from_millis(500)).await;
                            ::esp_hal::system::software_reset();
                        }
                    } else if btn_was_low {
                        if btn_hold_ticks > 0 && btn_hold_ticks < 17 {
                            self.state.flipped = !self.state.flipped;
                            self.set_orientation(self.state.flipped);
                            dirty = true;
                        }
                        btn_hold_ticks = 0;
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
