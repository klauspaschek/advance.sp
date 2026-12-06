# XIAO nRF52840 Sense as advance.sp's motion sensor (CircuitPython 10).
#
# Sends the motion sensor's raw values as USB HID reports (see boot.py) for
# advance.sp, about 125 times a second.
#
# Also streams every on-board sensor over the USB serial port, one text line
# per sample, for the XIAO Sense Monitor on a computer:
#
#   D <ms> <gx> <gy> <gz> <ax> <ay> <az> <imu_temp> <mic_rms> <mic_peak>
#       gyro in degrees/second, acceleration in g, temperature in degrees C,
#       microphone RMS and peak as fractions of full scale (0..1)
#   S <cpu_temp> <vbatt> <charging>
#       once a second: chip temperature in degrees C, battery voltage, 1/0
#
#   A rec <rate> <samples> <chunk>  a recording starts (after "REC <seconds>");
#                            it is made of back-to-back pieces of <chunk> samples
#   A data <base64>          recorded samples: unsigned 16-bit, little-endian
#   A end <samples>          the recording is complete
#
# Lines starting with "#" are comments (start-up information).
# Commands from the PC, one per line:  REC <seconds>
import array
import binascii
import gc
import struct
import sys
import time

import supervisor
import usb_hid

import analogio
import audiobusio
import board
import busio
import digitalio
import microcontroller

IMU_ADDR = 0x6A
GYRO_DPS_PER_LSB = 17.5 / 1000      # +-500 dps range
ACCEL_G_PER_LSB = 0.061 / 1000      # +-2 g range
MIC_SAMPLES = 128                   # 8 ms at 16 kHz
REC_CHUNK = 32000                   # 2 s, see record()

print("# xiao-sense-stream 3")

# Motion sensor (LSM6DS3TR-C): power, bus, configuration.
imu_power = digitalio.DigitalInOut(board.IMU_PWR)
imu_power.switch_to_output(value=True)
time.sleep(0.1)
i2c = busio.I2C(board.IMU_SCL, board.IMU_SDA, frequency=400_000)
while not i2c.try_lock():
    pass
who = bytearray(1)
i2c.writeto_then_readfrom(IMU_ADDR, b"\x0f", who)
print("# imu who_am_i 0x%02x" % who[0])
i2c.writeto(IMU_ADDR, bytes([0x12, 0x44]))  # CTRL3_C: block data update, auto-increment
i2c.writeto(IMU_ADDR, bytes([0x10, 0x50]))  # CTRL1_XL: 208 Hz, +-2 g
i2c.writeto(IMU_ADDR, bytes([0x11, 0x54]))  # CTRL2_G: 208 Hz, 500 dps
time.sleep(0.05)
imu_raw = bytearray(14)

# The motion report for advance.sp (boot.py makes the HID device). A host
# only collects reports while a program has the device open; until then
# send_report() waits up to 2 s and fails, so stop trying for a while.
motion = None
for device in usb_hid.devices:
    if device.usage_page == 0x01 and device.usage == 0x04:
        motion = device
print("# motion hid", "on" if motion else "off (copy boot.py and reset)")
report = bytearray(12)
hid_retry_ms = 0
HID_BACKOFF_MS = 5000

# Microphone (PDM).
mic_power = digitalio.DigitalInOut(board.MIC_PWR)
mic_power.switch_to_output(value=True)
time.sleep(0.1)
mic = audiobusio.PDMIn(board.PDM_CLK, board.PDM_DATA, sample_rate=16000, bit_depth=16)
mic_buf = array.array("H", [0] * MIC_SAMPLES)
mic.record(mic_buf, MIC_SAMPLES)  # let the filter settle

# Battery: the divider is switched on by driving READ_BATT_ENABLE low,
# which is also its safe state.
batt_enable = digitalio.DigitalInOut(board.READ_BATT_ENABLE)
batt_enable.switch_to_output(value=False)
vbatt = analogio.AnalogIn(board.VBATT)
charge = digitalio.DigitalInOut(board.CHARGE_STATUS)
charge.switch_to_input(pull=digitalio.Pull.UP)

MIC_EVERY = 3   # the microphone maths is slow; measure it on every third sample

print("# ready")
start = time.monotonic_ns()
next_status = 0
count = 0
rms = 0.0
peak = 0.0



def record(seconds):
    """Record gaplessly into memory, then send the samples as base64 lines."""
    gc.collect()
    want = int(max(0.1, min(10.0, seconds)) * 16000)
    fits = max(1600, (gc.mem_free() - 16000) // 2)
    n = min(want, fits)
    buf = None
    while buf is None and n >= 1600:
        try:
            buf = array.array("H", [0]) * n
        except MemoryError:
            n = n * 3 // 4
    if buf is None:
        print("A error out of memory")
        return
    print("A rec 16000 %d %d" % (n, REC_CHUNK))
    view = memoryview(buf)
    t0 = time.monotonic_ns()
    # PDMIn.record() mishandles 32768 samples or more in one call, so record
    # back-to-back pieces into the same buffer.
    for i in range(0, n, REC_CHUNK):
        k = min(REC_CHUNK, n - i)
        mic.record(view[i:i + k], k)
    print("# recorded %d samples in %d ms" % (n, (time.monotonic_ns() - t0) // 1_000_000))
    for i in range(0, n, 1536):
        sys.stdout.write("A data ")
        sys.stdout.write(binascii.b2a_base64(view[i:i + 1536]).decode())
    print("A end %d" % n)
    del view, buf
    gc.collect()


def poll_command():
    if not supervisor.runtime.serial_bytes_available:
        return
    parts = sys.stdin.readline().split()
    if len(parts) == 2 and parts[0] == "REC":
        try:
            record(float(parts[1]))
        except ValueError:
            pass


while True:
    poll_command()
    now_ms = (time.monotonic_ns() - start) // 1_000_000

    i2c.writeto_then_readfrom(IMU_ADDR, b"\x20", imu_raw)
    t, gx, gy, gz, ax, ay, az = struct.unpack("<hhhhhhh", imu_raw)

    # Only a computer's serial monitor reads the text lines and microphone level;
    # without one (on the handheld) skip them and send motion more often.
    watched = supervisor.runtime.serial_connected
    count += 1
    if watched and count % MIC_EVERY == 0:
        mic.record(mic_buf, MIC_SAMPLES)
        lo = min(mic_buf)
        hi = max(mic_buf)
        mean = sum(mic_buf) / MIC_SAMPLES
        acc = 0.0
        for s in mic_buf:
            acc += (s - mean) * (s - mean)
        rms = (acc / MIC_SAMPLES) ** 0.5 / 32768
        peak = max(hi - mean, mean - lo) / 32768

    if motion is not None and now_ms >= hid_retry_ms:
        struct.pack_into("<hhhhhh", report, 0, ax, ay, az, gx, gy, gz)
        try:
            motion.send_report(report)
        except OSError:
            hid_retry_ms = now_ms + HID_BACKOFF_MS

    if not watched:
        continue

    print("D %d %.2f %.2f %.2f %.4f %.4f %.4f %.2f %.5f %.5f" % (
        now_ms,
        gx * GYRO_DPS_PER_LSB, gy * GYRO_DPS_PER_LSB, gz * GYRO_DPS_PER_LSB,
        ax * ACCEL_G_PER_LSB, ay * ACCEL_G_PER_LSB, az * ACCEL_G_PER_LSB,
        25 + t / 256, rms, peak))

    if now_ms >= next_status:
        next_status = now_ms + 1000
        volts = vbatt.value / 65535 * vbatt.reference_voltage * (1510 / 510)
        print("S %.1f %.2f %d" % (microcontroller.cpu.temperature, volts, 0 if charge.value else 1))
