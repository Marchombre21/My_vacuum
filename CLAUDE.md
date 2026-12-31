# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Rules

Don't modify anything in my code without my permission.
Remember that I've never studied math beyond fractions, so feel free to explain things to me if you need to talk about advanced concepts.

Keep this file short: what the code doesn't show, pitfalls, real measurements, open items. No history (git has it). Learning explanations go in `ros2_ws/src/notes.md` (French), hardware and mechanical details in `docs/materiel.md` (French).

## Project overview

Aspi is a home-built robot vacuum:
- **ESP32** (Rust, `no_std`): real-time sensors and actuators (IMU, wheel encoders, later motors). Sends its data to the Pi over UART.
- **Raspberry Pi 5** (4 GB, Ubuntu Server 26.04, headless): ROS 2 `lyrical`, SLAM and path planning.
- **Lidar** Slamtec RPLIDAR **C1M1**, plugged directly into the Pi over USB.
- Suction is on hold (the motor's order was lost, reordering undecided): don't make next steps depend on it.

Development machines: home PC (WSL2, `uname -r` contains `microsoft`) and school PC (Ubuntu 26.04 VirtualBox VM, no USB-serial device visible). Both use zsh; the Pi uses bash.

Read `docs/materiel.md` before working on wiring, power, motors, CAD or the robot's dimensions.

## Data flow

```
ESP32 --UART 25-byte packets, 100 Hz--> imu_bridge --/imu/data_raw--> (robot_localization, later)
                                                   --/joint_states--> odom_maker --/odom + TF odom→base_link--> slam_toolbox
lidar --USB--> rplidar_node --/scan--> slam_toolbox --/map + TF map→odom
URDF --> robot_state_publisher --TF base_link→laser, imu_link, wheels
```

## UART packet (25 bytes, big-endian)

Keep the firmware, `imubridge.py` and `tools/fake_esp32.py` in sync.

| Bytes | Content |
|---|---|
| 0–1 | header `0xAA 0x55` |
| 2–15 | 7 × `i16`: accel X/Y/Z, temp, gyro X/Y/Z (raw IMU registers from 0x3B) |
| 16–23 | 2 × `i32`: left, right encoder totals since startup (a lost packet loses no count) |
| 24 | checksum: sum of bytes 2–23 modulo 256 |

Python format `'>7h2i'`. 115200 baud. Conversion to ROS units is done on the Pi, not on the ESP32.

## Layout

### `esp32/` — firmware (`src/bin/main.rs`)
- esp-hal 1.1 + esp-rtos/embassy async. Use esp-hal's `*_async` methods (those without the suffix block). The FPU only handles `f32`: avoid `f64`.
- Pins: I2C SCL=18, SDA=23; UART2 TX=17, RX=16; left encoder A/B = 25/26, right = 32/33. L298N: left ENA/IN1/IN2 = 27/22/21 (tested), right ENB/IN3/IN4 = 13/19/4 (planned, not wired). Avoid strapping pins 0/2/5/12/15, flash 6–11, and 34–39 (no internal pull-up). UART0 is the USB port (flash and logs).
- IMU: MPU-6500 (per its label) at 0x68. Accel and gyro scales are the same as the 6050's, the temperature formula differs.
- Encoders: PCNT, ×4 quadrature. The hardware counter is `i16`, never cleared; the loop accumulates wrapping differences into an `i32`.
- `src/bin/motor_test.rs`: bench test of the left wheel (LEDC PWM, 1 kHz, 40 %), runs once, EN restarts it. It replaces the normal firmware on the ESP32.
- Logs: `println!` on the USB port. `defmt` is not set up (`info!` is compiled out). An IMU read error is retried, not fatal.

### `ros2_ws/src/` — colcon workspace (never nest packages)
- **`aspi_imu_bridge`** (Python, node `imu_bridge`, class in `imubridge.py`): only one process can read the serial port, so this node publishes everything coming from the ESP32, and will later send it the motor commands.
  - Parameters: `port`, `frame_id`, `ticks_per_rev` (1980 = 44 × 45, gear ratio confirmed on the bench).
  - The first 200 packets (~2 s) are used for gyro calibration and not published. **The IMU must stay still**; a high `angular_velocity_covariance` means a bad calibration: restart the bridge.
  - The right wheel's count is negated (mirrored motor).
- **`aspi_odometry`** (Python, node `odom_maker`, class in `aspiodom.py`): parameters `radius` (0.0335 m), `wheels_distance` (0.2 m), `publish_tf` (set to false once `robot_localization` publishes `odom → base_link`). Covariances are starting values to tune. The math is explained in `notes.md`.
  - `yaw_to_quaternion` must return a real `Quaternion`: a tuple is accepted by the assignment, then kills the process at publish time.
- **`aspi_description`**: `urdf/aspi.urdf.xacro`. `base_link` is on the ground under the axle center. The lidar's frame is `laser`. Dimensions are duplicated: keep `radius`/`wheels_distance` (odometry) and `BODY_H` etc. (`cad/aspi_layout.py`) in sync with it.
  - Check: `xacro <file> > /tmp/aspi.urdf && check_urdf /tmp/aspi.urdf`.
- **`aspi_bringup`**: launch files and configs.
  - `robot.launch.py`: everything that runs on the Pi. Arguments `esp_port`, `lidar_port`, `use_sim_time`.
  - `description.launch.py`: `robot_state_publisher` alone (included by the previous one).
  - `visu.launch.py`: RViz, on the PC only. Keep RViz and `joint_state_publisher_gui` out of the Pi's dependencies.
  - `config/slam_toolbox.yaml`: slam_toolbox's `mapper_params_online_async.yaml` with only `base_frame: base_link` and `max_laser_range: 12.0` changed. To tune later: `minimum_travel_distance`/`minimum_travel_heading` (0.5, maybe 0.1–0.2 indoors), `map_update_interval`.
- **`rplidar`** (package `rplidar_ros`): Slamtec's driver, tracked directly in this repo, with a local change in its `CMakeLists.txt`.
- `slam_toolbox` and Nav2 are installed with `apt`, not from source.

### Others
- `tools/`: `fake_esp32.sh` / `fake_esp32.py` simulate the ESP32 on a virtual serial port.
- `cad/aspi_layout.py`: FreeCAD layout macro.

## Commands

From `ros2_ws/`, after sourcing `/opt/ros/lyrical/setup.zsh` and `install/setup.zsh` (`.bash` on the Pi):

```bash
make build
make test PKG=aspi_odometry     # without PKG: whole workspace
make run-fake-esp               # terminal 1, start it first
make run-launch USB=/tmp/esp_bridge   # terminal 2; USB = esp_port
ros2 launch aspi_bringup visu.launch.py
```

- Expected with the fake ESP32: after ~2 s, `/imu/data_raw` with `linear_acceleration.z` ≈ 9.81, `/joint_states` at ~99 Hz, `/odom` with `linear.x` ≈ 0.053 m/s. Without a lidar, `rplidar_node` dies at once (code 80008004) and there is no `/map`: normal.
- `ros2 topic echo <topic> <type> --once`: giving the type lets it wait for a publisher. Add `--full-length` for long strings.
- URDF alone: `description.launch.py` + `ros2 run joint_state_publisher_gui joint_state_publisher_gui` (never with the bridge, both publish `/joint_states`) + `rviz2`.
- Firmware, from `esp32/`: `source ~/export-esp.sh`, then `cargo build --release` or `cargo run --release --bin aspi_esp32` (flash + monitor; `--bin` is required since there are two programs, `motor_test` is the other). On WSL2, first pass the USB device through with `usbipd` from Windows. Toolchain install: `cargo install espup --locked && espup install`, `cargo install espflash --locked` (not Espressif's EIM / ESP-IDF installer).

## Raspberry Pi

- SSH with password: host `aspi`, user `*****`. The IP can change and `aspi.lan` can be outdated: check the box's page.
- The repo is in `~/Aspi`, read only (HTTPS): push from the PC, then `git pull` + `make build` on the Pi. New dependencies: `rosdep install --from-paths src --ignore-src -r -y`.
- Long commands: `tmux new -A -s install`. Shut down with `sudo poweroff`. After a boot-file update it boots twice (~5 min).
- **ESP32 port: `/dev/ttyAMA0`** (GPIO14/15). It is the default `esp_port` (`/dev/serial0` does not exist on the Pi 5). `serial-getty@ttyAMA0` is masked, otherwise it locks the port (`Permission denied`).
- `ttyUSB` numbers of the lidar and the ESP32 can swap: use `/dev/serial/by-id/`.

```bash
ros2 launch aspi_bringup robot.launch.py
```

## Pitfalls

- Motor bench tests, wheels in the air: ESP32 USB first, then the battery; to stop, battery first, then USB. Without a running program the L298N inputs float and a motor may start.
- L298N: the regulator jumper must be on (the +5V terminal is then an output, connect nothing to it). On ENA/ENB, use the pin at the board's edge: the inner one is 5 V.
- **Unknown names are silently ignored**: node parameters (dict or yaml) must use the names the node declares, `launch_arguments` those the included launch declares. Check with `ros2 param get` and `ros2 launch <pkg> <file> --show-args`.
- slam_toolbox is a lifecycle node: start it by including its own launch file, which activates it. That launch defaults `use_sim_time` to `true`, so pass it explicitly.
- `aspi_bringup`'s and `aspi_description`'s files are copied into `install/`, not symlinked: `make build` after each edit. Re-source after the first build of a new package.
- `use_sim_time` must be `true` on every node when replaying a rosbag (`ros2 bag play --clock`), `false` otherwise.
- `ament_target_dependencies` is deprecated in lyrical: use `target_link_libraries` (`rclcpp::rclcpp`, `${<msg_pkg>_TARGETS}`).
- Tests: pytest file names must be valid module names (a dot in the name breaks the whole package's tests). flake8 also checks import order and the final newline. `colcon test` exits 0 even when tests fail, `colcon test-result` doesn't.
- WSL2, RViz: `export QT_QPA_PLATFORM=xcb`; if the 3D view stays black, `export LIBGL_ALWAYS_SOFTWARE=1`.
- WSL2, network with the Pi: relies on `networkingMode=mirrored` in `C:\Users\User\.wslconfig` and a Hyper-V firewall rule `ROS2` (inbound UDP 7400–7650 from 192.168.1.0/24). `ros2 topic list` freezes if the ROS daemon isn't running: run `ros-daemon` first (function in `~/.zshrc`) or use `--no-daemon`.

## Measured on the real hardware

- ESP32 → Pi link and IMU (2026-12-28), at rest: gyro within ±0.003 rad/s (variances 3.5–6.4e-06), accel variances 0.4–1.2e-03, accel z ≈ 10.36 lying flat (sensor offset of about 5 %, not corrected).
- Lidar alone: `/scan` at 10.0 Hz, 720 points per turn, `range_max` 16 m.
- Wheels: Ø 67 mm with the tire (sold as 65). Encoders tested by hand on 2026-12-29: 1:45 ratio, signs of both wheels and `i16` wrap-around OK.
- Left motor through the L298N (2026-12-31), no load, 40 % PWM: ≈ 1715 counts/s (0.87 turn/s, ≈ 0.18 m/s), about 0.5 s to reach speed, ≈ 186 counts of coasting after the cut, 2 % difference between directions.
- Pi: about 52 °C idle, without a cooler.

## Next steps

1. **Motor control**:
   - Left motor: IN1 makes the count go down (= backward). Swap its red/white wires on OUT1/OUT2 so that IN1 = forward.
   - Wire the right motor (OUT3/OUT4) and extend `motor_test.rs` to both wheels. Going forward, the right raw count must go down (the bridge negates it).
   - Then commands from the Pi (`imu_bridge` → ESP32), motors cut if no command arrives for a fraction of a second, and speed regulation with the encoders.
   - Current bench state: the ESP32 runs `motor_test` and its TX/GND wires to the Pi are unplugged. Reflash `aspi_esp32` and rewire (Pi off) before using the bridge.
2. **Nav2** (`robot_radius: 0.125`).

Before wiring the Pi's TX pin: check that `/proc/cmdline` has no `console=ttyAMA0`, otherwise the kernel may write to the ESP32.

To check once the robot is assembled:
- Pushed forward, both wheel positions must grow (else fix the signs in the bridge).
- IMU axes aligned with the robot's (else an `rpy` on `imu_joint`).
- Real wheel separation → `wheels_distance` and the URDF's `wheel_y`.
- `linear.x` jitter at constant speed (messages are stamped when the Pi reads them). If it is a problem: 1 ms bridge timer, then averaging, then an ESP32 timestamp in the packet.

Small open items:
- The L298N's GND terminal holds both the battery wire and the ESP32's GND, barely: use a lever connector (Wago) on the robot.
- ESP32 sometimes silent after the Pi powers on, until EN is pressed (2026-12-30). Cause unknown: replugging its USB with the Pi running works, and the last 4 power-ons were fine. If it comes back, don't press EN: first listen to its USB port, then try a reset through DTR/RTS (`dtr=False`, `rts` True then False).
- `slam_toolbox` is not installed on the home PC (only needed to run `robot.launch.py` there).
- Pass `use_sim_time` to `odom_maker` in `robot.launch.py`, needed to replay a rosbag (`/scan /joint_states /imu/data_raw`) at school without hardware (the bridge is not started then).
- Bridge unit tests: extract the decoding from `read_serial` into a pure function, then test a valid packet, a bad checksum, junk before the header, a split packet, and the conversions.
- The bridge's temperature formula is the MPU-6050's; for a 6500: `/333.87 + 21` (value unused). Reading `WHO_AM_I` (0x75) would confirm the chip: `0x70` = 6500, `0x68` = 6050.
- `respawn=True` on the bridge and lidar nodes for the real robot.
- `cmake_minimum_required` 3.5 → 3.20 in `aspi_bringup` (harmless warning).
