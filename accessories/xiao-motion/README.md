# XIAO nRF52840 Sense motion sensor firmware

CircuitPython 10 program that turns a Seeed Studio XIAO nRF52840 **Sense** into advance.sp's tilt and gyro sensor. See [TILT.md](../../TILT.md) for installing it and setting it up on the RG SP.

- `boot.py` makes the board a USB HID joystick named **XIAO Motion Sensor** with six 16-bit axes and no buttons: accelerometer X, Y, Z (±2 g, 0.061 mg per count) and gyroscope Rx, Ry, Rz (±500 °/s, 17.5 m°/s per count), in the sensor's own axes (+Z out of the component side). It only takes effect after a reset.
- `code.py` reads the LSM6DS3TR-C at 208 Hz and sends a report whenever the host collects one (about 125 a second). While a computer reads the serial console, it also prints every sensor as text, one line per sample, and can record from the microphone:

      D <ms> <gx> <gy> <gz> <ax> <ay> <az> <imu_temp> <mic_rms> <mic_peak>
      S <cpu_temp> <vbatt> <charging>          (once a second)
      A rec <rate> <samples> <chunk> / A data <base64> / A end <samples>   (after "REC <seconds>")

A host only collects HID reports while a program has the device open. Until then each report waits up to two seconds and fails, so the program stops sending for five seconds after a failure.
