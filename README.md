# MIX RMK Firmware — Tri-mode Relay Dongle Edition (RMK main / v0.10-dev)

![Keyboard](https://img.shields.io/badge/Keyboard-MIX-black)
![Firmware](https://img.shields.io/badge/Firmware-RMK%20main-orange)
![Topology](https://img.shields.io/badge/Topology-Tri--mode%20Relay%20Dongle-purple)
![Controller](https://img.shields.io/badge/Controller-nRF52840-green)

**真三模中继接收器版（Tri-mode Relay Dongle）**：基于 RMK 最新主线原生的 `rmk::dongle` 中继架构。左手仍是分体主机，**完整保留 5 个蓝牙直连通道 + USB 有线模式 + 1 个独立的接收器通道**，可在多台蓝牙设备与 USB 接收器之间一键切换；且接收器支持**无线转发 Vial 改键**（不用拔插数据线即可改键）。接收器已适配 **Holyiot-22046-USB / nRF52840 Open DFU Bootloader**。

**True Tri-mode Relay Dongle edition**: Built on RMK `main`'s native `rmk::dongle` relay architecture. The left half remains the split central, keeping **5 direct BLE host profiles + USB wired mode + 1 dedicated Dongle bond slot** with one-key switching (`SwitchToDongle`), plus **wireless Vial remapping relayed through the dongle**. Tuned for **Holyiot-22046-USB / nRF52840 Open DFU Bootloader**.

---

## 分支对比 / Branch Comparison

| 分支 Branch | RMK 版本 | 拓扑 Topology | 适用场景 Best For |
| --- | --- | --- | --- |
| [`master`](https://github.com/felixm12138/rmk_mix/tree/master) | 0.9.0 | 左手主机 + 右手从机 / Left Central + Right Peripheral | 不插接收器，纯蓝牙直连 5 台设备 / No dongle, direct BLE to 5 hosts |
| [`dongle`](https://github.com/felixm12138/rmk_mix/tree/dongle) | main (`cc8451e`) | **接收器主机** + 左右双从机 / **Central Dongle** + Left & Right Peripherals | **极致省电 + 单跳低延迟**：左右手均为从机，续航最长；但不支持脱离接收器直连手机/平板蓝牙 / **Max battery life + single-hop latency**; requires the dongle |
| [`dongle-trimode`](https://github.com/felixm12138/rmk_mix/tree/dongle-trimode) (当前 / current) | main (`cc8451e`) | 左手主机 + 右手从机 + **三模中继接收器** / Left Central + Right Peripheral + **Tri-mode Relay Dongle** | **真三模多设备切换**：5 个蓝牙直连 + 独立接收器通道，支持 BIOS/无蓝牙台式机 + 无线 Vial 改键 / **True tri-mode**: 5 BLE profiles + dedicated dongle slot + wireless Vial |

> **续航说明 / Battery note**：本分支中左手仍是分体主机，所以左手续航与 `master` 基本一致；如果你不需要多设备蓝牙直连、追求左手极致省电，请选 [`dongle`](https://github.com/felixm12138/rmk_mix/tree/dongle) 分支。

---

## 本分支特性 / Features

* **真三模无缝切换 / True tri-mode**：
  * **接收器模式**：按 `LT(3, Space) + 6` 切入独立接收器通道，支持无蓝牙台式机、BIOS/引导界面、低延迟秒连。
  * **5 通道蓝牙直连**：按 `LT(3, Space) + 1`–`5` 直连手机、平板、笔记本，蓝牙切通道完全不干扰接收器绑定。
  * **USB 有线模式**：数据线插左手自动走有线（或 `LT(3, Space) + 7` 手动切换 USB/无线）。
* **无线 Vial 改键 / Wireless Vial via Dongle**：键盘与接收器两端均开启了 `vial` 协议转发，插着接收器即可直接用 [Vial](https://get.vial.today) 或 [vial.rocks](https://vial.rocks) 无线改键（解锁组合键 **Esc + 1**）。
* **左右手电量上报 / Dual battery reporting**：走蓝牙直连时，左手和右手电量均上报给电脑。
* **满功率射频 / Max +8 dBm TX power**：键盘端与接收器端均开启 `+8 dBm` 最大发射功率（双向链路余量提升 +16 dB），大幅改善连接距离与延迟。 / Both keyboard and dongle run at `+8 dBm` TX power for stronger range and lower lag.
* **无源扩展坞兼容 / Unpowered USB hub compatible**：CI 自动将 RMK 默认 USB 申报电流从 `450 mA` 降至 **`100 mA`**，直插桌面无源扩展坞即可识别（不再报 Code 10 / `0xC000009A`）。 / CI patches USB `max_power` from `450 mA` to `100 mA` so unpowered desktop hubs enumerate cleanly.
* **专为 Holyiot-22046-USB 优化 / Tuned for Holyiot-22046-USB**：
  * Flash 起始地址 `0x1000`，接收器绑定存储区 `0xA0000`–`0xA5FFF`（安全避开 `0xE0000` Open DFU Bootloader）。
  * 内置 32 kHz RC 晶振（500 ppm），显式关闭外部 DC/DC（`dcdc.reg0 = false`, `dcdc.reg1 = false`）。
  * GitHub Actions 自动打包标准 Nordic SDFU `.zip`。

---

## 下载固件 / Getting Firmware

1. 打开仓库 **Actions** 页面，进入 `dongle-trimode` 分支最新一次成功的 **Build RMK Tri-mode Dongle Firmware (RMK main)** 构建。
2. 在页面底部 **Artifacts** 下载：
   * `Mix-trimode-dongle-dfu_zip` → 内含 `mix-trimode-dongle-dfu.zip`（**刷入接收器** / for the USB dongle）
   * `Mix-trimode-halves-firmware_uf2` → 内含 `mix-left-central.uf2`（**左手** / left half）和 `mix-right-peripheral.uf2`（**右手** / right half）
   * `Mix-trimode-firmware_hex` → 原始 `.hex` 文件

---

## 刷机与首次配对 / Flashing & First-time Pairing

### 1. 刷入接收器（Holyiot-22046-USB） / Flash the Dongle

> **注意**：nRF Connect Programmer v4.8.1 界面对 `Open DFU Bootloader` 导入 `.zip` 会将 Write 按钮置灰，导入裸 `.hex` 会触发 `InitCommandInvalid` Bug。请使用 nRF Connect 自带的命令行工具 **`nrfutil-device.exe`** 直接写入 `.zip`。

1. 先关闭 nRF Connect Programmer（避免占用串口）。
2. 插入接收器，**按一下接收器尾部的复位键**进入 `Open DFU Bootloader`。
3. 查看设备序列号并写入 **`mix-trimode-dongle-dfu.zip`**：

```powershell
# 示例（Windows，路径替换为 nRF Connect 自带的实际路径）
$nrfutil = Get-ChildItem "$env:APPDATA\nrfconnect\nrfutil-sandboxes" -Recurse -Filter "nrfutil-device.exe" | Select-Object -First 1 -ExpandProperty FullName
& $nrfutil list
& $nrfutil program --firmware "mix-trimode-dongle-dfu.zip" --serial-number <设备序列号>
```

完成后接收器会自动重启为 `Mix Dongle`（仅申告 `100 mA`，桌面无源扩展坞也可直接识别）。

### 2. 刷入左右手（nice!nano v2） / Flash Left & Right Halves

1. 双击控制器复位键进入 UF2 U 盘模式（左手也可按 **Esc + Backspace + 拇指 Space + Enter** 进入）。
2. **左手**拖入 `mix-left-central.uf2`，**右手**拖入 `mix-right-peripheral.uf2`。

### 3. 首次配对键盘与接收器 / Pair Keyboard with Dongle

1. 将刷好固件的接收器插入电脑 USB 口（未绑定过键盘的接收器会自动持续开启配对窗口）。
2. 在键盘上按住 **`LT(3, Space)`**（右 Ctrl 左侧的空格），单击 **`6`**（`SwitchToDongle` / `User10`）。
3. 键盘切入接收器通道并自动搜索配对，几秒内完成绑定即可打字及打开 Vial 无线改键！

> **更换接收器 / Pairing a different dongle**：
> 1. 重新插拔新的接收器（已绑定过旧键盘的接收器仅在**上电后 30 秒内**开启配对窗口）。
> 2. 按住 `LT(3, Space)` 并**长按 `6` 键 5 秒**，键盘开始搜索新接收器；绑定成功后会自动替换旧接收器记录。

---

## 按键与层 / Keymap

默认键位与 `master` 和 [zmk-mix](https://github.com/felixm12138/zmk-mix) 一致（右 Win = `RGui`，左右双滚轮）：

| 层 Layer | 名称 Name | 进入方式 Access | 说明 Notes |
| --- | --- | --- | --- |
| 0 | `Default` | — | 数字行 + QWERTY / Number row + QWERTY |
| 1 | `layer_1` | 按住左手 `MO 1` | F1–F12、`- = [ ]` |
| 2 | `layer_2` | 按住右手 `MO 2` | 上档符号 / Shifted symbols `! @ # … { } < > ?` |
| 3 | `BT` | 按住 RCtrl 左侧的 Space（单击为空格） | 三模无线切换与配对 / Tri-mode wireless control |
| 4–5 | — | Vial | 空层 / Spare layers |

**Layer 3 三模无线控制键位（`num_ble_profiles = 5`）：**

* **`6`**（`User10` / `SwitchToDongle`）：**单击**切换到接收器通道；**长按 5 秒**配对新接收器 / Tap for Dongle slot; hold 5 s to pair a new dongle
* **`1`–`5`**（`User0`–`User4`）：**单击**切换蓝牙通道 1–5；**长按 5 秒**配对新主机 / Tap for BLE profile 1–5; hold 5 s to pair a new host
* **`Esc`**（`User7`）：清除当前蓝牙通道配对 / Clear current BLE profile bond
* **`7`**（`User8`）：切换默认输出（USB / 无线）/ Toggle USB vs wireless output
* **`Tab`**（`User9`）：**长按 5 秒**清除右手分体配对记录 / Hold 5 s to clear split peer bond

---

## 目录结构 / Project Layout

```text
.
├── .cargo/config.toml              # Keyboard crate config (thumbv7em-none-eabihf + flip-link)
├── .github/workflows/build.yml     # Cloud build: left/right .uf2 + dongle DFU .zip
├── Cargo.toml                      # Keyboard crate (RMK main @ cc8451e, features: dongle+vial+split)
├── build.rs                        # memory.x + Vial layout compression
├── keyboard.toml                   # Split central (left) + peripheral (right) + tri-mode keymap
├── memory.x                        # 0x1000 start (Adafruit UF2 bootloader)
├── rust-toolchain.toml             # Rust stable
├── scripts/hex2dfu.py              # Zero-dependency Nordic SDFU .zip packager
├── src/
│   ├── central.rs                  # Left half (central)
│   └── peripheral.rs               # Right half (peripheral #0)
├── dongle/                         # Standalone relay dongle crate (no feature unification!)
│   ├── .cargo/config.toml
│   ├── Cargo.toml                  # RMK main @ cc8451e, features: dongle+vial+storage+nrf52840_ble
│   ├── build.rs
│   ├── memory.x                    # 0x1000 start (Nordic Open DFU Bootloader)
│   ├── rust-toolchain.toml         # Rust stable
│   └── src/main.rs                 # nRF52840 BLE-to-USB HID + Vial relay (DCDC off, LFRC 500 ppm)
└── vial.json                       # 10x6 Vial layout definition
```

修改 `keyboard.toml` 并推送即可自动云端重新编译（键盘端和接收器端会同步打包）。 / Edit `keyboard.toml` and push to trigger an automatic cloud build.
