# XIAO nRF52840 Sense as advance.sp's motion sensor: USB set-up (CircuitPython 10).
#
# Runs once after a reset, before code.py. It makes the board a USB HID
# "joystick" with six axes and no buttons, which every Linux kernel with
# USB HID reads without extra drivers (the RG SP's kernel has no USB serial
# driver). The serial console and the CIRCUITPY drive stay on, so the board
# can still be updated and watched from a computer.
#
# Report (12 bytes, little-endian signed 16-bit, no report ID), raw sensor
# values of the board's LSM6DS3TR-C:
#   X, Y, Z     accelerometer, +-2 g full scale (0.061 mg per count)
#   Rx, Ry, Rz  gyroscope, +-500 degrees/second (17.5 mdps per count)
# Axes are the sensor's own: +Z points out of the component side.
import supervisor
import usb_hid

supervisor.set_usb_identification(manufacturer="Seeed", product="XIAO Motion Sensor")

MOTION = usb_hid.Device(
    report_descriptor=bytes((
        0x05, 0x01,              # Usage Page (Generic Desktop)
        0x09, 0x04,              # Usage (Joystick)
        0xA1, 0x01,              # Collection (Application)
        0x09, 0x30, 0x09, 0x31, 0x09, 0x32,   # Usage (X), (Y), (Z)
        0x09, 0x33, 0x09, 0x34, 0x09, 0x35,   # Usage (Rx), (Ry), (Rz)
        0x16, 0x00, 0x80,        #   Logical Minimum (-32768)
        0x26, 0xFF, 0x7F,        #   Logical Maximum (32767)
        0x75, 0x10,              #   Report Size (16)
        0x95, 0x06,              #   Report Count (6)
        0x81, 0x02,              #   Input (Data, Variable, Absolute)
        0xC0,                    # End Collection
    )),
    usage_page=0x01,
    usage=0x04,
    report_ids=(0,),
    in_report_lengths=(12,),
    out_report_lengths=(0,),
)

usb_hid.enable((MOTION,))
