# g502hub

G502 LIGHTSPEED 的轻量管理工具,替代臃肿的 Logitech G HUB。

**Rust 实现**:单二进制 1.1MB,菜单栏常驻 ~47MB(Python/PyObjC 原型 109MB,G HUB 300MB+;Python 原型已删除)。

## 功能

| 功能 | 说明 | 权限 |
|---|---|---|
| 电量/充电状态 | 原生 macOS 单色圆环按周长表示百分比；放电时圆心留空，充电时显示闪电，离线时显示斜杠 | 无需 |
| DPI 设置 | 菜单快切 / CLI 设置(100–25600,步进 50),睡眠唤醒后自动恢复 | 无需 |
| RGB 灯效 | 主要/标志分区独立设置:固定色/呼吸(10 预设色 + 系统取色器任选)/循环/关闭,支持速率与亮度;重连自动恢复 | 无需 |
| 配置档 Profile | 多组 DPI+灯效一键切换(默认无配置档,可在 config.json 自行添加) | 无需 |
| 侧键宏 | 控制中心提供可悬停/点击的原生矢量 G502 按键图；配置 G4–G11 的快捷键、按键序列与 Unicode 文字。G9 默认是机身电量灯设备动作 | 需辅助功能(授权列表里显示为 g502hub) |

优先使用 G502 LIGHTSPEED 有线接口（0xC08D），无线接收器按设备型号识别槽位。IOKit USB 插拔和 macOS 唤醒通知可提前触发检查。默认每 5 秒刷新电量，收到 0x1001 电池事件后按事件刷新并保留 5–60 秒的定时检查。

## macOS 控制中心

点击菜单栏圆环打开控制中心，选择 G502 LIGHTSPEED 设备卡片进入「按键」。切换顶部或侧面视角，点击鼠标上的按键或标签，在右侧编辑动作。左上角返回设备列表。详情页顶部显示连接状态、电量、报告率和 DPI。

界面沿用 G502Hub 的 AppKit 和设备后端，移植自 [OpenLogi 的桌面界面](https://github.com/AprilNEA/OpenLogi/tree/main/crates/openlogi-desktop)，使用其 [主题文件](rust/assets/openlogi/openlogi.json) 和布局尺寸。[MIT 许可](rust/assets/openlogi/LICENSE-MIT) © 2026 AprilNEA。默认在启动时匹配 macOS 外观，也可以设置环境变量 `G502HUB_THEME=light` 或 `G502HUB_THEME=dark`。

| 页面 | 可执行的操作 |
|---|---|
| 指针 | 选择 DPI、调整滑块、查看和切换支持的报告率 |
| 灯光 | 选择灯区、颜色、亮度和周期 |
| 宏与文字 | 录制快捷键、序列或文字，恢复 G9 电量动作 |
| 按键 | 设置单击、临时 DPI、G-Shift、按住快捷键和长按阈值 |
| 应用配置 | 关联应用、覆盖 DPI 和报告率、为当前按键保存专属快捷键 |
| 板载内存 | 读取目录、切换模式、选择已启用的槽位 |

**临时降低 DPI**：在「按键」中启用宏引擎和原生重映射，选中 G6，选择「DPI」（DPI Shift），填入 800，点击「保存动作」。启用高级动作需要主机模式和辅助功能权限。

**设置第二层按键**：先把 G7 设为 G-Shift 并保存，再选 G4，填写普通单击和 G-Shift 层的快捷键（如 `cmd+c` 和 `cmd+v`），保存后按住 G7 测试。按键名称沿用配置格式，方括号使用 `bracket_left` / `bracket_right`。

**应用配置**：先切换到目标应用，再返回「应用配置」点「最近应用」，或输入 Bundle ID。填写配置名称，选择要覆盖的按键并保存。每次保存一个按键，切换按键前请先保存。移除关联保留原配置，可输入原名称重新关联。最近应用 ID 仅在本次运行中保留。

## 使用

```bash
# Rust CLI(首选)
rust/target/release/g502hub status                 # 设备/电量/DPI 总览
rust/target/release/g502hub battery [--json]
rust/target/release/g502hub dpi get|list
rust/target/release/g502hub dpi set 1600 [--save]
rust/target/release/g502hub led get                            # 两分区当前配置
rust/target/release/g502hub led set --zone primary --effect solid --color FF8800 --brightness 80
rust/target/release/g502hub led set --zone logo --effect breathing --color 00C8FF --rate fast
rust/target/release/g502hub led set --zone all --effect cycle --rate slow
rust/target/release/g502hub led set --off                      # 关闭两分区
rust/target/release/g502hub profile list|apply 名称
rust/target/release/g502hub macro list|test mouse3
rust/target/release/g502hub macro set-text "g4 常用文字"
rust/target/release/g502hub macro set-battery g9
rust/target/release/g502hub macro clear g9
rust/target/release/g502hub monitor --interval 120
rust/target/release/g502hub probe all              # 只读协议探测

# 菜单栏(常驻)
rust/target/release/g502hub menubar
```

## 配置

`~/Library/Application Support/g502hub/config.json`:

```json
{
  "desired_mode": "host",
  "desired_dpi": 3200,
  "dpi_levels": [400, 800, 1600, 3200],
  "led_zones": {
    "primary": {"effect": "breathing", "rgb": [255, 0, 0], "brightness": 100, "rate": "medium"},
    "logo": {"effect": "solid", "rgb": [255, 255, 255], "brightness": 100, "rate": "fast"}
  },
  "macros": {
    "mouse3": {
      "name": "复制",
      "enabled": true,
      "actions": [{"keys": "cmd+c"}, {"delay_ms": 100}, {"text": "hello"}]
    }
  },
  "battery_poll_seconds": 60,
  "low_battery_threshold": 15
}
```

### 菜单栏 RGB 灯效

`RGB 灯效 → 主要 / 标志` 各自独立设置:

- **关闭 / 循环**:直接点击;
- **固定色 / 呼吸**:颜色子菜单含 10 个预设色,底部 `自定义颜色…` 调起 macOS 系统取色器,任选颜色后立即生效并写入配置;
- **速率**:1000 / 2000 / 3000 / 5000 / 8000 / 10000 / 15000 / 20000ms 八档预设(呼吸与循环的节奏,官方范围 1000–20000ms,越界会被拒绝);CLI `--rate` 支持范围内任意毫秒;
- **亮度**:25% / 50% / 75% / 100%(软件缩放 RGB,对固定色/呼吸生效;循环无颜色概念,亮度不适用)。

所选灯效持久化在 `led_zones`,重连或唤醒后自动恢复。

### 控制中心侧键宏

「宏与文字」页在 G502 图片上叠加可交互的按键区域。

- 顶部/侧面视角分别标出 G7–G11 与 G4–G6；每个按键有常显标签和引导线；
- 悬停会高亮热区，点击按键会自动定位并聚焦对应配置行；
- 蓝色键名表示已有绑定；文字宏、快捷键/序列和设备动作使用不同摘要，不再把 G9 电量动作显示成文字 placeholder；
- G9 默认绑定 `DeviceAction::BatteryLevel`。按下时读取电量并联动 0x1300 + 0x8070 临时点亮机身三格指示灯：≤30% 亮 1 格（<16% 为 1 格红色呼吸，16–30% 为 1 格橙色常亮），31–50% 亮 2 格绿色常亮，51–100% 亮 3 格绿色常亮，约 2.2 秒后自动恢复原主要灯效（3 格）；不会弹出电量文字通知；
- `清空` 会真正解绑并让事件透传；`恢复电量` 才会重新设置 G9 默认设备动作。

### 菜单栏宏录制

不需要预先知道侧键编号：

1. 点击 `录制快捷键宏…` 或 `录制按键序列宏…`；
2. 直接按鼠标上的目标侧键，应用会识别实际的 `mouseN`；
3. 快捷键模式下按一次组合键，完全松开后自动保存；
4. 序列模式下连续操作键盘，然后从菜单点击 `结束并保存序列`；
5. 录制期间可随时从菜单点击 `取消录制`。

快捷键录制支持 Cmd/Ctrl/Option/Shift 与普通键组合。序列录制保存每个 key down/up、修饰状态和事件间隔，可回放按住、释放及连续组合。录制期间键盘事件会被拦截，不会真的触发当前前台应用；应用自身生成的回放事件带来源标记，不会被再次录入。

### 原生重映射（实验性，默认关闭）

在主机模式下启用宏引擎，绑定 G4–G11 中的按键，然后从菜单栏选择「启用原生重映射（实验性）」。也可设置配置文件中的 `"hardware_capture": true`。在线轮询约每 5 秒同步一次。关闭 G HUB 和 OpenLogi，避免多个进程同时改动设备。

- 仅对已识别的 G502 LIGHTSPEED（型号 ID 407F/C08D、11 个槽位、有效设备 ID）尝试写入。G1–G3 保持原样。
- 使用 HID++ 0x8110 监听按键，临时将已启用且有动作的绑定槽位置零。已接管键直接处理按下边沿，跳过系统事件通道和 40 ms 去重。其他键沿用现有监听方式。
- 写入前在配置目录保存 `spy-<设备ID>.json`，写入后读回校验。解绑、关闭接管、切回板载模式或正常从菜单退出时尝试恢复。异常退出后请保留该文件。
- 恢复时请先退出菜单栏应用和其他鼠标管理工具，在鼠标在线且处于主机模式时运行 `g502hub onboard restore`。该命令关闭接管设置并尝试恢复当前设备的备份。设备 ID、槽位或映射不匹配时不会强行覆盖。若仍有按键失效，请关闭再打开鼠标电源。
- 真机验收建议先只绑定 G4，检查单击仅触发一次、快速双击触发两次、G5 保持前进功能。再检查 G10/G11 方向、断线重连、关闭接管和退出后的原生功能。

首次安装后必须在 **系统设置 → 隐私与安全性 → 辅助功能** 中允许最终签名的 `g502hub.app`;旧的 zcode/裸二进制授权不再使用。安装脚本使用稳定的 designated requirement，后续重建不会因 ad-hoc `cdhash` 变化反复丢失授权。

### 高级按键和按应用切换

控制中心的报告率分段按钮会显示设备读回值。在主机模式下可选择设备支持的 125、250、500、1000 Hz，未读到状态时按钮不可用。更改会保存到 `rate_hz`。板载模式只能读取报告率。

以下是一个完整的最小配置示例。已有配置请合并相应字段，保留自己的灯效、宏和 DPI。编辑前退出菜单栏应用，保存后重新启动。首次启用时先确认普通按键映射和恢复正常。

```json
{
  "desired_mode": "host",
  "desired_dpi": 1600,
  "rate_hz": 500,
  "macro_engine_enabled": true,
  "hardware_capture": true,
  "macros": {
    "mouse3": {"actions": [{"keys": "cmd+bracket_left"}]},
    "mouse4": {"actions": [{"keys": "cmd+bracket_right"}]},
    "mouse8": {"actions": [{"device_action": "battery_level"}]}
  },
  "buttons": {
    "mouse3": {"shifted": [{"keys": "cmd+c"}]},
    "mouse4": {"shifted": [{"keys": "cmd+v"}]},
    "mouse5": {"dpi_shift": 800},
    "mouse6": {"g_shift": true},
    "mouse7": {"hold_keys": "space"},
    "mouse8": {"long_ms": 600, "long_press": [{"keys": "cmd+shift+4"}]}
  },
  "applications": {"com.googlecode.iterm2": "terminal"},
  "profiles": {
    "terminal": {
      "active_dpi": 1200,
      "rate_hz": 250,
      "macros": {
        "mouse3": {"actions": [{"keys": "cmd+shift+bracket_left"}]},
        "mouse4": {"actions": [{"keys": "cmd+shift+bracket_right"}]}
      }
    }
  }
}
```

- G4–G11 分别对应 `mouse3`–`mouse10`。高级规则需要主机模式、宏引擎、辅助功能权限和原生重映射生效。
- 示例中 G6 按住降至 800 DPI，松开恢复。按住 G7 时，G4/G5 执行复制和粘贴。G8 按住空格，G9 短按显示电量，长按截图。长按动作达到阈值即执行，松开不会再触发短按。
- 同一键的 `dpi_shift`、`g_shift`、`hold_keys`、`long_press` 四选一。使用 `shifted` 的键还要有基础绑定。长按阈值默认 600 ms，范围 150–5000 ms。一次只保持一个临时 DPI 和一个按住型快捷键。
- 应用按 macOS Bundle ID 匹配。配置档可以覆盖 `macros`、`active_dpi`、`rate_hz` 和主灯区 `led`。离开应用后恢复默认配置。控制中心可修改常用规则。多步动作与配置档的灯效仍可在 JSON 中编辑。

### 报告率、板载槽位和离线回放

以下命令使用编译后的 `rust/target/release/g502hub`。操作设备时请退出常驻程序以避免竞争。

```bash
g502hub rate                # 查看当前报告率和可写档位
g502hub rate 500            # 仅主机模式，设置并读回
g502hub slots               # 查看板载目录，星号表示当前槽位
g502hub onboard onboard     # 切换到板载模式
g502hub slots 2             # 只允许选择已启用的槽位，不写配置扇区
g502hub onboard host        # 返回主机模式
g502hub record sample.json  # 只读采集，不覆盖已有文件
g502hub replay sample.json  # 离线回放，不打开 HID 设备
g502hub replay rust/src/synthetic.json
```

记录包含模式、DPI、报告周期、按键数量和映射的六条响应。样本不采集设备序列号、实际按键输入或宏内容。`synthetic.json` 是合成样本，不代表真机测试。回放只检查读取和解析，无法验证写入、物理按键触发或休眠恢复。

### 真机验收

1. 先保持接管关闭，分别用接收器和 USB 测试设备识别，确认键盘和其他鼠标不会被选中。
2. 启用接管后分别检查短按、长按、快速连击、组合按键和左右倾斜。按住 G6 时切换应用、断开连接或退出，检查没有遗留临时 DPI 或按键。
3. 在主机模式验证报告率读回，再切回板载模式检查原始按键和配置档。不要同时运行其他鼠标管理工具。
4. 测试系统睡眠、唤醒和插拔。只有收到电池电压事件后才延长轮询间隔。用活动监视器分别记录空闲与连续操作时的 CPU 和内存。

## 安装为开机自启

```bash
./scripts/install.sh      # 构建 Rust → 复制原生 Mach-O 到 .app → 生成 AppIcon → 签名 → LaunchAgent
launchctl bootout gui/$(id -u) ~/Library/LaunchAgents/com.g502hub.menubar.plist   # 卸载
```

## 重新构建

```bash
cd rust && cargo build --release
```

## 与 G HUB 的关系

- 两者**不能同时控制设备**:G HUB 的后台进程(lghub_agent)运行时会干扰 HID++ 通道。
- 工具检测到 G HUB 运行时会在菜单提示"退出它"(走 osascript 正常退出)。
- 不需要卸载 G HUB,退出它的后台即可;彻底卸载更干净。

## 协议实现(工程细节)

- 传输:`hidapi` 打开 vendor collection (usage_page 0xFF00),短报文 0x10/长报文 0x11
- Feature 发现:Root(0x0000) GetFeature;电池 0x1001(电压→百分比曲线);DPI 0x2201
  (f1 列表含 0b111 前缀的范围压缩条目);灯效 0x8070;板载模式 0x8100 f2
- 未匹配的响应/异步包在 `hidpp.rs` 的 `wait_response` 中过滤
- 灯效 0x8070 真机校准:呼吸/循环的速率官方范围为 1000–20000ms;越界周期(如 500ms)
  会被固件接受但卡死效果引擎,只能靠 G HUB 重建配置或重启设备恢复——代码已强制校验。
  两个分区各固定 4 个效果槽位(f2 按槽位枚举):
  0=off、1=solid、2=cycle(0x0003)、3=breathing(0x000A)。f3 SetZoneEffect
  的 16 字节 payload 按槽位解释——solid 为 `[zone,1,R,G,B,亮度]`(正序 RGB,
  不能带效果 id 字节);cycle/breathing 的参数区以 2 字节效果 id 开头,
  周期为毫秒大端。f14 读回恒为 0,不可用作写入确认。
- 物理三格指示灯 (Feature 0x1300 `LedSoftwareControl` 与 0x8070 协同)：G502 侧边指示灯物理上由 3 颗独立 LED 组成。0x8070 负责光导管 RGB 调色（zone 0），无逐格寻址；0x1300 f3 `SetSWControl` 接管软件控制，f5 `SetLEDState` 控制点亮格数（mode 0x0002 ON 时 value 1..=3 分别点亮 1/2/3 格，mode 0x0001 OFF 关闭）。普通主要灯效下发时激活全部 3 格；临时电量指示按电量格数（≤30% 亮 1 格，31–50% 亮 2 格，51–100% 亮 3 格）与颜色联动；切换板载模式或退出应用时主动调用 `SetSWControl(false)` 归还固件控制。
- 协议探测:`g502hub probe all`(只读,不发送 SET)

## 已知限制

- G HUB 的“板载内存”配置（按键绑定/多 profile 存进鼠标）仍未实现直写（feature 0x8100）。硬件接管仅修改主机模式的临时映射，不能将宏保存到鼠标板载内存。
- 宏回放对安全敏感场景(登录界面、需二次确认的系统弹窗)同样生效,请自行斟酌绑定内容。
