# MIX RMK Firmware — Split Central Dongle Edition (RMK main / cc8451e)

![Keyboard](https://img.shields.io/badge/Keyboard-MIX-black)
![Firmware](https://img.shields.io/badge/Firmware-RMK%20main%20(cc8451e)-orange)
![Topology](https://img.shields.io/badge/Topology-Central%20Dongle-blue)
![Controller](https://img.shields.io/badge/Controller-nRF52840-green)

**省电型接收器主机版（Split Central Dongle）**：将 USB 接收器（已适配 **Holyiot-22046-USB / nRF52840 Open DFU Bootloader**）作为分体主机（Central），左手和右手都作为纯从机（Peripheral 0 / Peripheral 1）各自直接连接接收器。

**Power-saving Split Central Dongle edition**: The USB dongle (tuned for **Holyiot-22046-USB / nRF52840 Open DFU Bootloader**) acts as the split central, while both the left and right halves run as pure BLE peripherals connecting directly to the dongle.

---

## 分支对比 / Branch Comparison

| 分支 Branch | RMK 版本 | 拓扑 Topology | 适用场景 Best For |
| --- | --- | --- | --- |
| [`master`](https://github.com/felixm12138/rmk_mix/tree/master) | 0.9.0 | 左手主机 + 右手从机 / Left Central + Right Peripheral | 不插接收器，纯蓝牙直连 5 台设备 / No dongle, direct BLE to 5 hosts |
| [`dongle`](https://github.com/felixm12138/rmk_mix/tree/dongle) (当前 / current) | main (`cc8451e`) | **接收器主机** + 左右双从机 / **Central Dongle** + Left & Right Peripherals | **极致省电 + 单跳低延迟**：左手不再承担主机与广播功耗，左右续航均拉满，插入接收器即可用 Vial 改键 / **Max battery life + single-hop latency**: both halves run as peripherals; Vial works over the dongle USB |
| [`dongle-trimode`](https://github.com/felixm12138/rmk_mix/tree/dongle-trimode) | main (0.10-dev) | 左手主机 + 右手从机 + **三模中继接收器** / Left Central + Right Peripheral + **Tri-mode Relay Dongle** | **真三模多设备切换**：保留 5 个蓝牙直连通道 + 独立接收器通道（`SwitchToDongle` 一键切），接收器支持无线 Vial 改键 / **True tri-mode**: 5 BLE profiles + dedicated dongle slot + wireless Vial relay |

---

## 本分支特性 / Features

* **极致续航 / Maximum battery life**：左手与右手均为纯从机（Peripheral），平时通过 `async_matrix` 中断休眠省电、按任意键秒醒；接收器本身设置 `split_central_sleep_timeout_seconds = 0`，避免 5 分钟后无蓝牙主机导致接收器休眠断扫。 / Both halves act as pure BLE peripherals with low-power `async_matrix` idle; the 0-key USB dongle keeps `split_central_sleep_timeout_seconds = 0` so it never sleeps and stops scanning.
* **双从机稳定连接 / Reliable dual-peripheral linking**：基于 RMK `main` (`cc8451e`)，包含双从机事件订阅修复（PR #1139 / #1243）、BLE 栈内存与启动 PHY 延迟修复，彻底解决只能连上单边的问题。 / Built on RMK `main` (`cc8451e`) with dual-peripheral event subscriber fixes (PR #1139 / #1243) and BLE startup fixes.
* **满功率射频 / Max +8 dBm TX power**：三端均开启 `default_tx_power = 8`（nRF52840 最大发射功率，双向链路余量提升 +16 dB），大幅改善连接距离与远距离延迟。 / All three nodes run at `+8 dBm` TX power for stronger range and lower lag.
* **无源扩展坞兼容 / Unpowered USB hub compatible**：CI 自动将 RMK 默认 USB 申报电流从 `450 mA` 降至 **`100 mA`**，直插桌面无源扩展坞即可识别（不再报 Code 10 / `0xC000009A`）。 / CI patches USB `max_power` from `450 mA` to `100 mA` so unpowered desktop hubs enumerate cleanly.
* **单跳低延迟 / Single-hop latency**：左右手按键与滚轮各自直接发往接收器，不再经左手转发。 / Both halves report directly to the USB dongle without left-half relay overhead.
* **即插即用 Vial / Live Vial over Dongle USB**：接收器插在电脑上即可直接打开 [Vial](https://get.vial.today) 或 [vial.rocks](https://vial.rocks) 改键，解锁组合键 **Esc + 1**。 / Open Vial while the dongle is plugged in over USB; unlock combo is **Esc + 1**.
* **专为 Holyiot-22046-USB 优化 / Tuned for Holyiot-22046-USB**：
  * Flash 起始地址 `0x1000`，存储区 `0xA0000`–`0xBFFFF`（安全避开 `0xE0000` Open DFU Bootloader）。
  * 内置 32 kHz RC 晶振（500 ppm），显式关闭外部 DC/DC（`dcdc_reg0 = false`, `dcdc_reg1 = false`），无外置电感/晶振也可稳定启动。
  * GitHub Actions 自动调用 `scripts/hex2dfu.py` 打包标准 Nordic SDFU `.zip`。

---

## 下载固件 / Getting Firmware

1. 打开仓库 **Actions** 页面，进入 `dongle` 分支最新一次成功的 **Build RMK Dongle Firmware (Central Dongle)** 构建。
2. 在页面底部 **Artifacts** 下载：
   * `Mix-dongle-dfu_zip` → 内含 `mix-dongle-central-dfu.zip`（**刷入接收器** / for the USB dongle）
   * `Mix-halves-firmware_uf2` → 内含 `mix-left-peripheral.uf2`（**左手** / left half）和 `mix-right-peripheral.uf2`（**右手** / right half）
   * `Mix-dongle-firmware_hex` → 原始 `.hex` 文件（供进阶用户或调试器使用 / raw `.hex` images）

---

## 刷机步骤 / Flashing

### 1. 刷入接收器（Holyiot-22046-USB） / Flash the Dongle

> **注意**：nRF Connect Programmer v4.8.1 界面对 `Open DFU Bootloader` 导入 `.zip` 会将 Write 按钮置灰，导入裸 `.hex` 会触发 `InitCommandInvalid` Bug。请使用 nRF Connect 自带的命令行工具 **`nrfutil-device.exe`** 直接写入 `.zip`。

1. 先关闭 nRF Connect Programmer（避免占用串口）。
2. 插入接收器，**按一下接收器尾部的复位键**进入 `Open DFU Bootloader`。
3. 查看设备序列号并写入解压得到的 **`mix-dongle-central-dfu.zip`**：

```powershell
# 示例（Windows，路径替换为 nRF Connect 自带的实际路径）
$nrfutil = Get-ChildItem "$env:APPDATA\nrfconnect\nrfutil-sandboxes" -Recurse -Filter "nrfutil-device.exe" | Select-Object -First 1 -ExpandProperty FullName
& $nrfutil list
& $nrfutil program --firmware "mix-dongle-central-dfu.zip" --serial-number <设备序列号>
```

完成后接收器会自动重启并枚举为 USB 键盘 `Mix Dongle`（仅申告 `100 mA`，桌面无源扩展坞也可直接识别）。

### 2. 刷入左右手（nice!nano v2） / Flash Left & Right Halves

1. 快速双击控制器的复位键，电脑会出现 U 盘。 / Double-tap the reset button on each half to mount the UF2 drive.
2. **左手**拖入 `mix-left-peripheral.uf2`，**右手**拖入 `mix-right-peripheral.uf2`。 / Copy `mix-left-peripheral.uf2` to the **left** half and `mix-right-peripheral.uf2` to the **right** half.
3. 接收器插在电脑上时，左右手开机后会自动搜索并绑定接收器，几秒内即可正常输入。

> **如果左右手此前刷过其他分体固件导致无法配对 / Re-pairing after switching firmware**：
> * 方案 A（按键清除）：若至少有一边已连上，按住 `LT(3, Space)`（右 Ctrl 左侧空格）并**长按 `Tab` 键 5 秒**清除接收器保存的分体绑定，随后重启左右手。
> * 方案 B（彻底清空存储）：对接收器或左右手刷一次清空/重置固件后再重刷本次固件。

---

## 按键与层 / Keymap

默认键位与 `master` 和 [zmk-mix](https://github.com/felixm12138/zmk-mix) 完全一致（包含右 Win = `RGui`、左右双滚轮）：

| 层 Layer | 名称 Name | 进入方式 Access | 说明 Notes |
| --- | --- | --- | --- |
| 0 | `Default` | — | 数字行 + QWERTY / Number row + QWERTY |
| 1 | `layer_1` | 按住左手 `MO 1` | F1–F12、`- = [ ]` |
| 2 | `layer_2` | 按住右手 `MO 2` | 上档符号 / Shifted symbols `! @ # … { } < > ?` |
| 3 | `BT` | 按住 RCtrl 左侧的 Space（单击为空格） | 无线与分体管理 / Wireless & split management |
| 4–5 | — | Vial | 空层 / Spare layers |

**Layer 3 无线/分体管理键位：**

* `Tab`（**长按 5 秒**）：清除分体左右手配对记录，用于重新绑定左右手 / Hold 5 s to clear stored split peer bonds (`User9`)
* `6`：切换接收器的 USB / BLE 输出（插电脑默认走 USB）/ Toggle USB vs BLE output (`User8`)
* `1`–`5`：BLE 通道 1–5（仅当接收器切到 BLE 输出时使用）/ BLE profiles 1–5 (`User0`–`User4`)
* `Esc`：清除当前 BLE 主机通道配对 / Clear current BLE host bond (`User7`)

---

## 目录结构 / Project Layout

```text
.
├── .cargo/config.toml              # thumbv7em-none-eabihf + flip-link + KEYBOARD_TOML_PATH
├── .github/workflows/build.yml     # Cloud build: central DFU .zip + left/right .uf2
├── Cargo.toml                      # RMK main (cc8451e) deps (central, peripheral, peripheral2)
├── build.rs                        # memory.x + Vial layout compression
├── keyboard.toml                   # 0x0 central dongle + left (id=0) & right (id=1) peripherals
├── memory.x                        # 0x1000 start (Open DFU & Adafruit UF2 compatible)
├── rust-toolchain.toml             # Rust stable
├── scripts/hex2dfu.py              # Zero-dependency Nordic SDFU .zip packager
├── src/
│   ├── central.rs                  # Dongle central (skips 0x0 matrix task)
│   ├── peripheral.rs               # Left half (id = 0)
│   └── peripheral2.rs              # Right half (id = 1)
└── vial.json                       # 10x6 Vial layout definition
```

修改 `keyboard.toml` 并推送即可自动云端重新编译。 / Edit `keyboard.toml` and push to trigger an automatic cloud build.
