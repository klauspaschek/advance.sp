# Active work

Branch `feature/xiao-tilt`: tilt and gyro for GBA games (Yoshi's Universal Gravitation / Topsy-Turvy, WarioWare: Twisted!, Kirby Tilt 'n' Tumble) from a Seeed XIAO nRF52840 Sense plugged into the RG SP's USB-C OTG port. WORKLOG section "Motion sensor (XIAO nRF52840 Sense) — 2026-12-06".

The user authorised pushing this straight to `main` so the in-app updater can install it (2026-12-06, overnight run without user feedback).

Known local-only test failures (CI does not run them): e2e `the_whole_pass_from_boot_to_resume`, four layout tests, render_link_screen (2), swap (timing), slot-ui letters (1).
