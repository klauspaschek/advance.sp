# Tilt and gyro games

Some cartridges had a motion sensor built in. advance.sp plays them with a small motion sensor board plugged into the RG SP's USB-C port:

| Game | Sensor | Platform |
| :--- | :--- | :--- |
| Yoshi's Universal Gravitation / Yoshi Topsy-Turvy | tilt | GBA |
| Koro Koro Puzzle Happy Panechu! | tilt | GBA |
| WarioWare: Twisted! | rotation (gyro) | GBA |
| Kirby Tilt 'n' Tumble | tilt | GBC |

Status: ✅ Yoshi's Universal Gravitation plays on the RG SP with the board on a U-shaped adapter (tested 2026-12-06). The other games use the same path in mGBA but have not been tried yet.

## What you need

- A **Seeed Studio XIAO nRF52840 Sense**. It must be the *Sense* version: the plain XIAO nRF52840 has no motion sensor.
- A way to plug it into the RG SP's USB-C port: a short USB-C cable, or a U-shaped USB-C adapter that tucks the board under the handheld.

## Prepare the board (once, on a computer)

1. Install **CircuitPython 10** on the board: double-press its reset button, a drive called `XIAO-SENSE` appears; copy the CircuitPython `.uf2` file for the *Seeed XIAO nRF52840 Sense* from [circuitpython.org](https://circuitpython.org/board/Seeed_XIAO_nRF52840_Sense/) onto it. The board restarts as a drive called `CIRCUITPY`.
2. Copy **`boot.py`** and **`code.py`** from [`accessories/xiao-motion`](accessories/xiao-motion) onto `CIRCUITPY`, replacing what is there.
3. Press the board's reset button once (`boot.py` only takes effect after a reset).

The board now reports its motion as a USB device without buttons. Nothing else is needed on the RG SP: its system already reads such devices.

## Set it up on the RG SP (once)

1. Plug the board in. It can go in any way round: the next step measures how it sits.
2. Open **Settings → Gameplay → Tilt sensor**. The row says **Set up**. (The row only appears while the board is plugged in, or while a tilt game runs without it.)
3. Press **A**. The row says **Hold still**: hold the handheld the way you play, still, for a second.
4. The row says **Tilt right**: tilt the handheld to the right, like turning a steering wheel clockwise, by about 30–45°, and hold it there for a moment.
5. The row says **Ready**. The result is kept in `Config/motion.txt` and used from then on.

How you hold the handheld during the set-up does not matter: with the board lying parallel to the base (as on a U-shaped adapter), advance.sp takes "up" from the board itself and the hinge from the way you tilted, so a slightly crooked hold builds in no lean. (A board at some other angle, such as on a cable, takes the still pose as straight instead: then keep the screen level left to right during **Hold still**.)

If a step takes longer than 45 seconds, the row says **Try again** and the earlier setting stays. Press A again to start over; pressing A while it is waiting cancels. Set it up again whenever you mount the board differently.

## Playing

Start the game with the board plugged in (it can also be plugged in while the game runs). Games with a tilt sensor calibrate it themselves:

- **Yoshi's Universal Gravitation** starts by calibrating: tilt right until Yoshi stands straight and press A, then the same to the left, and it checks the result with a rolling ball. Hold the handheld the way you will play, then tilt it like a steering wheel. To calibrate again later: Main Menu → Options → Tilt Sensor Calibration. The game reads only left/right tilt, so the angle you hold the base at does not matter.

Tilt is read about 125 times a second. If the board is unplugged during a game, the game sees a level, still handheld until it is plugged in again.

## Good to know

- **The Tilt sensor row says Not found**: the board is not seen. Check that it is the Sense version, that `boot.py` is on it and that it was reset after copying it, and try another cable or adapter. On a computer, the board should show up as **Seeed XIAO Motion Sensor**.
- The board's `CIRCUITPY` drive and serial console stay on, so it can still be updated from a computer. The serial console also streams every sensor of the board as text, for a monitor program on a computer.
- How strongly tilt reaches a game is chosen to feel like the original cartridge (about 0xE4 steps of the GBA cartridge's sensor for a full 90°, 0x70 for the Game Boy's MBC7).

## How it works

- **The board** (`accessories/xiao-motion`) is a USB HID joystick with six axes and no buttons: the raw accelerometer (±2 g) and gyroscope (±500 °/s) of its LSM6DS3TR-C, sent as twelve bytes. The RG SP's kernel has USB HID built in but no USB serial driver, so HID is what works without changing the system.
- **advance.sp** finds the board's input node by its name or Seeed's vendor ID with exactly those six axes and no keys, so it is never taken for a gamepad. It switches off the kernel's joystick smoothing (which would hold back changes below about half a degree), learns the gyro's resting offset whenever the handheld rests, and turns the board's axes into the handheld's with the measured mounting.
- **The handheld's axes** are those of a GBA SP whose cartridge carries the sensor: X along the hinge, Y across the base towards the hinge, Z out of the button face. Rotation for WarioWare is taken around the line you steer around (level and across the hinge), whatever angle you hold the base at.
- **mGBA** receives the values through libretro's sensor interface, which advance.sp did not offer before.
