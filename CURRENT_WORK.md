# Active work

Active: branch `fix/tv-sound-checkmark` (Sound page marks Internal speaker on a TV), WORKLOG section "Sound page on a TV marks the internal speaker — 2026-12-06". Earlier: `fix/sleep-audio` merged (PR #19, release `build-2026.12.06-fd97b97`), verified by the user (speaker, Bluetooth); WORKLOG section "No sound after waking from deep sleep — 2026-12-06". Earlier: merged to `main` (PR #17 + #18, latest release `build-2026.12.06-b229248` with the roll-independent set-up), first version verified by the user on the RG SP with Yoshi; BaseOS 1.5.4 judged compatible (see WORKLOG); follow-ups go on branch `feature/xiao-tilt`: tilt and gyro for GBA games (Yoshi's Universal Gravitation / Topsy-Turvy, WarioWare: Twisted!, Kirby Tilt 'n' Tumble) from a Seeed XIAO nRF52840 Sense plugged into the RG SP's USB-C OTG port. WORKLOG section "Motion sensor (XIAO nRF52840 Sense) — 2026-12-06".

The user authorised pushing this straight to `main` so the in-app updater can install it (2026-12-06, overnight run without user feedback).

Known local-only test failures (CI does not run them): e2e `the_whole_pass_from_boot_to_resume`, four layout tests, render_link_screen (2), swap (timing), slot-ui letters (1).
