# MIX RMK Firmware — ESP32-S3-LCD-1.47B Dongle + Cirque Trackpad Edition (RMK main / cc8451e)

![Keyboard](https://img.shields.io/badge/Keyboard-MIX-black)
![Firmware](https://img.shields.io/badge/Firmware-RMK%20main%20(cc8451e)-orange)
![Dongle](https://img.shields.io/badge/Dongle-ESP32--S3--LCD--1.47B-D8A56C)
![Peripherals](https://img.shields.io/badge/Halves-nRF52840%20nice!nano%20v2-green)
![Trackpad](https://img.shields.io/badge/Trackpad-Cirque%20Pinnacle%20SPI-blue)

**跨芯片彩屏接收器主机版（ESP32-S3 Central Dongle + Cirque Trackpad）**：使用 **微雪 ESP32-S3-LCD-1.47B** 作为分体主机接收器（Central），通过标准 BLE GATT（2M PHY）直接连接两块 **nRF52840（nice!nano v2）** 左右手从机（含右手 **Cirque Pinnacle SPI** 触控板），并在 1.47" ST7789 彩屏上实时显示极简黑白金仪表盘。

**Cross-chip LCD Central Dongle edition**: A **Waveshare ESP32-S3-LCD-1.47B** acts as the 0-key split BLE central (with native USB HID, Vial, and a 320×172 ST7789 status dashboard), connecting directly over BLE 2M PHY to both **nRF52840 (`nice!nano v2`)** halves, including the right-half **Cirque Pinnacle SPI** trackpad.

---

## 分支对比 / Branch Comparison

| 分支 Branch | RMK 版本 | 拓扑 Topology | 适用场景 Best For |
| --- | --- | --- | --- |
| [`master`](https://github.com/felixm12138/rmk_mix/tree/master) | 0.9.0 | 左手主机 + 右手从机 / Left Central + Right Peripheral | 不插接收器，纯蓝牙直连 5 台设备 / No dongle, direct BLE to 5 hosts |
| [`dongle`](https://github.com/felixm12138/rmk_mix/tree/dongle) | main (`cc8451e`) | nRF52840 接收器主机 + 左右双从机 / nRF52840 Central Dongle + Left & Right Peripherals | 极致省电 + 单跳低延迟，使用 Holyiot-22046-USB 接收器 / Max battery life + single-hop latency with Holyiot-22046-USB |
| [`dongle-trimode`](https://github.com/felixm12138/rmk_mix/tree/dongle-trimode) | main (0.10-dev) | 左手主机 + 右手从机 + 三模中继接收器 / Left Central + Right Peripheral + Tri-mode Relay Dongle | 真三模多设备切换 + 接收器无线 Vial 改键 / True tri-mode with 5 BLE profiles + dongle slot |
| [`dongle-trackpad`](https://github.com/felixm12138/rmk_mix/tree/dongle-trackpad) | main (`cc8451e`) | nRF52840 接收器主机 + 左右双从机 + Cirque 触控板 / nRF52840 Dongle + Halves + Cirque | 在 `dongle` 基础上增加右手 Cirque Pinnacle SPI 触控板 / `dongle` + right-half Cirque Pinnacle SPI trackpad |
| [`dongle-esp32s3`](https://github.com/felixm12138/rmk_mix/tree/dongle-esp32s3) (当前 / current) | main (`cc8451e`) | **ESP32-S3 彩屏接收器主机** + nRF52840 左右双从机 + Cirque 触控板 / **ESP32-S3 LCD Central Dongle** + nRF52840 Halves + Cirque | **彩屏状态监控 + 单跳低延迟 + USB/BLE 双输出**：无需改动左右手固件架构，直连现有 nRF52840 左右手 / **Live color status screen + single-hop latency + USB/BLE host switching** |

---

## 本分支特性 / Features

* **跨芯片 BLE Split 直连 / Cross-chip BLE Split**：ESP32-S3 作为 0 键主机，通过标准 `trouble-host` GATT Split 服务（2M PHY）同时直连左手（Peripheral 0）和右手（Peripheral 1），左右手依旧是纯从机低功耗架构；若左右手已刷入 `dongle-trackpad` 固件，可直接使用。 / ESP32-S3 acts as the 0-key central connecting directly to both nRF52840 halves over standard `trouble-host` GATT (2M PHY); existing `dongle-trackpad` halves are directly compatible.
* **Cube_Studio 极简彩屏仪表盘 / Minimalist 320×172 ST7789 Dashboard**（`dongle-esp32s3/src/display.rs`）：
  * **官网风格配色**：纯黑底 `#030303`、哑光碳灰 `#111113`、极细描边 `#242428`、纯白 `#FFFFFF`，仅以香槟金 `#D8A56C` 作为唯一强调色（无杂色）。 / Monochrome `#030303` / `#111113` / `#FFFFFF` with restrained `#D8A56C` champagne-gold accents.
  * **原版品牌元素**：内嵌 [cubekb.com](https://cubekb.com) 原版 `CUBE` Logo（64×13 抗锯齿蒙版）与 32px 粗体抗锯齿大数字电量读数。 / Official `CUBE` wordmark alpha mask and smooth 32px anti-aliased battery digits.
  * **实时状态**：顶部主机通道（`USB` / `BLE 1`–`5` / `IDLE`）与 `WPM`；中部对称 `LEFT` / `RIGHT` 连接点、电量百分比、充电标识（`CHG`）与进度条；底部 `0 · Base` / `1 · FN` / `2 · Sym` / `3 · BT` 层标签、触控板模式（`CUR` / `SCR`）与 `CAPS` 反白徽章。
  * **一键翻转**：默认横屏（Type-C 口在左侧），短按板载 **`BOOT`** 键（`GPIO0`）即可 180° 翻转显示方向。 / Landscape with Type-C on the left; short-press **`BOOT`** (`GPIO0`) to flip 180°.
* **右手 Cirque Pinnacle SPI 触控板 / Right-half Cirque Pinnacle SPI Trackpad**：
  * 光标模式（默认）：`5/2` 速度、Y 轴反转，支持轻触点击（`MouseBtn1/2/3`）与硬件休眠。 / Relative cursor mode (`5/2`, Y-inverted) with hardware tap-to-click and sleep.
  * 滚轮模式（Layer 1 & Layer 2 自动切换）：`1/30` 速度、X 轴反转，屏幕底栏同步亮起香槟金 **`SCR`**。 / Automatic scroll mode (`1/30`, X-inverted) on Layers 1 and 2; screen highlights **`SCR`**.
* **USB + BLE 双输出与 Vial 改键 / Dual Host Output & Live Vial**：插电脑默认走原生 USB HID（`VID_FEED&PID_CAD3`，支持 [Vial](https://get.vial.today) / [vial.rocks](https://vial.rocks)，解锁键 **Esc + 1**）；接入电池后可通过 Layer 3 + `6` 切换到接收器对外 BLE 主机输出（通道 `1`–`5`）。
* **关键稳定性修复 / Stability Fixes**：
  * **无源扩展坞兼容**：CI 补丁将 USB `max_power` 从 `450 mA` 降至 **`100 mA`**、`poll_ms` 设为 **`4`**，兼容 `FE1.1s` 等单 TT USB Hub。
  * **快速重连**：跳过从机 10 s `Adv::Directed` 广播盲区，扫描前执行 `PERIPHERAL_FOUND.reset()`。
  * **nRF52840 冷启动防卡死**：启动时清理 `P0/P1 PIN_CNF.SENSE`、`LATCH` 与 `GPIOTE` 残留状态（`rmk#1555`）。
  * **ESP32-S3 工具链与堆修复**：
    * 固定 ESP Rust 工具链为 **`1.97.0.0`**，规避 `rustc 1.99+` 与 `esp-hal 1.2.3` 的 `global_asm!` 排序 Bug（[`esp-rs/esp-hal#7144`](https://github.com/esp-rs/esp-hal/issues/7144)）。
    * 将 `esp-alloc` 堆从 `72 KB` 扩至 **`144 KB`**（满足 5 槽位 BLE Split Central 缓冲需求）。
    * 移除 `FlashStorage::multicore_auto_park()`，避免双核 ESP32-S3 写入 Flash 时静默死锁。
    * `esp-println` 使用 `jtag-serial` 且 `ESP_LOG = "off"`，避免运行时堵住 USB 同时保留早期 panic 输出能力。

---

## 硬件引脚 / Hardware Pinout

### Waveshare ESP32-S3-LCD-1.47B（Central Dongle）

| 功能 Function | 引脚 Pin | 说明 Notes |
| --- | --- | --- |
| USB OTG | `GPIO19` (D−) / `GPIO20` (D+) | 原生 USB HID 键盘/鼠标/Vial |
| LCD `SCLK` | `GPIO40` | ST7789 172×320 IPS，`SPI2` 40 MHz |
| LCD `MOSI` | `GPIO45` | ST7789 数据线（列偏移 `34`） |
| LCD `CS` | `GPIO42` | 片选 |
| LCD `DC` | `GPIO41` | 数据 / 命令 |
| LCD `RST` | `GPIO39` | 复位 |
| LCD `BL` | `GPIO46` | 背光（高电平点亮） |
| `BOOT` 按键 | `GPIO0` | 运行时短按 180° 翻转屏幕；按住再按 `RESET` 进入下载模式 |

### 右手 Cirque Pinnacle SPI（`nice!nano v2`, nRF52840）

| 功能 Function | 引脚 Pin | 说明 Notes |
| --- | --- | --- |
| `SCK` | `P1_00` | `SPIM2`, SPI Mode 1 |
| `MOSI` | `P0_11` | — |
| `MISO` | `P0_22` | — |
| `CS` | `P0_24` | 片选 |
| `DR` | `P1_04` | Data Ready 中断/轮询引脚 |

---

## 下载固件 / Getting Firmware

1. 打开仓库 **Actions** 页面，进入 `dongle-esp32s3` 分支最新一次成功的 **Build RMK ESP32-S3 Dongle & nRF52840 Halves** 构建。
2. 在页面底部 **Artifacts** 下载：
   * `Mix-esp32s3-dongle_bin` → 内含：
     * `mix-dongle-esp32s3-merged.bin`（**16 MB 整片合并镜像，烧录地址 `0x0`**）
     * `mix-dongle-esp32s3.elf`（供 `espflash` / 调试器使用）
   * `Mix-halves-firmware_uf2` → 内含 `mix-left-peripheral.uf2`（**左手**）和 `mix-right-peripheral.uf2`（**右手，含触控板**）

---

## 刷机步骤 / Flashing

### 1. 刷入 ESP32-S3-LCD-1.47B 接收器 / Flash the ESP32-S3 Dongle

> **提示**：板子运行本固件后会从 `USB-Serial-JTAG`（COM 口）切换到原生 USB HID（`Mix S3 Dongle`）。若需要重新刷机，请**按住板载 `BOOT` 键不放，短按一下 `RESET` 键后松开 `BOOT`**，板子会重新进入下载模式并出现串口。

* **方式 A（网页版，推荐）**：用 Chrome 打开 [ESP Web Tool / ESPTool](https://espressif.github.io/esptool-js/)，连接串口，选择 `mix-dongle-esp32s3-merged.bin`，烧录地址填写 **`0x0`**，点击 **Program**。完成后断电重插或按 `RESET` 键。
* **方式 B（命令行 `esptool`）**：

```powershell
esptool --chip esp32s3 --port COM25 --baud 921600 write-flash 0x0 "mix-dongle-esp32s3-merged.bin"
```

* **方式 C（命令行 `espflash`）**：

```powershell
espflash write-bin 0x0 "mix-dongle-esp32s3-merged.bin"
```

### 2. 刷入左右手（nice!nano v2） / Flash Left & Right Halves

* 若左右手已刷过 `dongle-trackpad` 分支，**无需重刷**。
* 否则快速双击每边复位键进入 UF2 U 盘，**左手**拖入 `mix-left-peripheral.uf2`，**右手**拖入 `mix-right-peripheral.uf2`。

> **从旧 nRF52840 Dongle 切换过来后无法配对？ / Re-pairing**
> 按住 **右 Ctrl 左侧空格（`LT(3, Space)`）+ `Tab` 键 5 秒**清除存储的分体绑定，随后重启左右手即可自动连上新的 ESP32-S3 Dongle。

---

## 按键与层 / Keymap

默认键位与 `master` / `dongle-trackpad` 及 [zmk-mix](https://github.com/felixm12138/zmk-mix) 一致（含左右双滚轮）：

| 层 Layer | 名称 Name | 进入方式 Access | 说明 Notes |
| --- | --- | --- | --- |
| 0 | `Default` | — | 数字行 + QWERTY；触控板为**光标模式（`CUR`）** |
| 1 | `layer_1` | 按住左手 `MO 1` | F1–F12、`- = [ ]`；触控板切换为**滚轮模式（`SCR`）** |
| 2 | `layer_2` | 按住右手 `MO 2` | 上档符号 `! @ # … { } < > ?`；触控板切换为**滚轮模式（`SCR`）** |
| 3 | `BT` | 按住 RCtrl 左侧的 Space（单击为空格） | 无线与分体管理 / Wireless & split management |
| 4–5 | — | Vial | 空层 / Spare layers |

**Layer 3 无线/分体管理键位：**

* `Tab`（**长按 5 秒**）：清除分体左右手配对记录，用于重新绑定左右手（`User9`）
* `6`：切换接收器的 USB / BLE 输出（插电脑默认走 USB，`User8`）
* `1`–`5`：BLE 主机通道 1–5（接收器切到 BLE 输出时使用，`User0`–`User4`）
* `Esc`：清除当前 BLE 主机通道配对（`User7`）

---

## 目录结构 / Project Layout

```text
.
├── .github/workflows/build.yml     # 并行云端构建：nRF52840 左右手 UF2 + ESP32-S3 合并 BIN
├── dongle-esp32s3/                 # 独立 ESP32-S3 工作区（避免与 ARM Embassy 版本冲突）
│   ├── .cargo/config.toml          # xtensa-esp32s3-none-elf + build-std + ESP_LOG=off
│   ├── Cargo.toml                  # RMK esp32s3_ble + split + embedded-graphics + Embassy pin
│   ├── build.rs                    # Vial 配置压缩 + linkall.x
│   ├── keyboard.toml               # 0x0 主机 + BLE/USB + 事件通道容量
│   ├── vial.json                   # 10x6 Vial 布局定义
│   └── src/
│       ├── main.rs                 # 入口、PointingProcessor 与 LayerScrollSwitcher
│       ├── display.rs              # ST7789 320x172 分带渲染仪表盘（黑白金 + BOOT 翻转）
│       ├── cube_logo.rs            # 官网原版 cube-logo.png 64x13 抗锯齿蒙版
│       └── big_digits.rs           # 32px 粗体抗锯齿数字字模
├── Cargo.toml                      # 根目录 nRF52840 左右手工程（peripheral / peripheral2）
├── keyboard.toml                   # 左右手矩阵、编码器与引脚配置
└── src/
    ├── cirque.rs                   # Cirque Pinnacle SPI 驱动
    ├── peripheral.rs               # 左手从机 (id = 0)
    └── peripheral2.rs              # 右手从机 (id = 1, 挂载 Cirque 触控板)
```

修改 `keyboard.toml` 或 `dongle-esp32s3/` 并推送即可自动云端重新编译。 / Edit `keyboard.toml` or `dongle-esp32s3/` and push to trigger an automatic cloud build.
