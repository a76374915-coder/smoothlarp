# smoothlarp changelog (larp — Fixed by Zyanth)

My fixes on top of upstream larp (LarpCity, github.com/larpcity/larp; before v1.2.0 github.com/gamingwithhomie/larp).
Each release is the upstream tag of the same number plus the changes below. Newest first.

## v1.2.4.1-zyanth (2026-12-08)

Base: LarpCity v1.2.4, as v1.2.4-zyanth (not LarpCity's v1.2.5 pre-release). Everything in v1.2.4-zyanth, plus:

Fixes:
- **DLSS: no NaN or infinity reaches NGX or NIS** (Zeref's larpcity 3c88d89 + 1fd05bb, ported): jitter, motion
  vector scale, pre-exposure and frame time are made finite first. Against pink/white blobs and purple outlines.
- **Lighting and lamp shadows:** whole-wave rules for the deferred lighting pass and the ray-traced local shadows
  trace pass (larp-dilih bf03889, from a community patch), against flat 8x4 blocks on NVIDIA's 32-lane waves.
- **HDR10:** the PQ format handled through frame generation and the overlays (Zeref, 1da1d57); F10/F3 panels at
  paper white and HDR10 metadata at the display's peak (larp-dilih 451cf6b); the overlay's PQ/sRGB encoding cached,
  against 60-110 ms spikes (Ethan Jones, 5dae9a1).

New, on by default:
- Streamline frame generation also gets the picture without the interface (DLSS-G HUD-less colour);
  `LARP_FG_HUDLESS=0` = off.

New, off by default (switches; none raised the frame rate in my runs):
- Thread set from larp-dilih 1.2.3 / GIMZZY v3.0.0: render and recording threads at the job pools' priority
  (`LARP_RECORD_SIDE=1`), the game's thread priority boost kept (`LARP_PRIORITY_BOOST=keep`), denormal floats
  flushed as on the console (`LARP_DENORMALS=flush`). With them on, the CPU spent 0.5-1 ms more per frame.
- Memory (GIMZZY v3.0.0): freed write-combined pages kept committed (`LARP_WC_KEEP=1`), idle PC-memory copies let
  go sooner (`LARP_MEMORY_SAVER=1`).
- `LARP_MESH_EXACT=1`: mesh programs hand the card their own vertex and primitive counts. Slower on the test PC.

Also: `v_interp_p2_f16` translated with its full VOP3 form (op_sel, clamp, omod); no change for GTA VI's shaders.

Shader cache: rebuilt once on the first start (about 7 minutes), because of the lighting rules.

Known issue: Streamline frame generation (`frame_gen = streamline`) showed flickering black spots and lights on
textures on the test PC, in v1.2.4-zyanth too. smoothlarp's own frame generation (the default,
`frame_gen = larp`) does not.

## v1.2.4-zyanth (2026-12-07)

Base: LarpCity v1.2.4 (the project's new home; 371 upstream commits since v1.1.12).

New:
- **Streamline frame generation, as an option** (`frame_gen = streamline` in `options.ini`; default stays `larp`).
  DLSS frame generation then goes through NVIDIA Streamline 2.14.16 (shipped in `bin\streamline`), whose swap chain
  shows and paces every frame at the driver's pace. This is how DropItLikeItsHot's "Skodar" removed the "visually
  stuttery" 3x. larp's own pacer and my fixes to it stay the default.
- **Ultrawide fix** (21:9, 32:9; `ultrawide = on` in `options.ini`): larp loads `bin\ultrawide\VI-Ultrawide.dll`,
  VI-Ultrawide v0.1.8 by outcome (github.com/outcome/VI-Ultrawide), included in the release package. Off by
  default, so 16:9 is untouched.
- With Streamline, the window title's FG number counts the frames DLSS-G shows, and the log gets a Streamline frame
  generation line every 5 s.

Carried over from v1.1.12-zyanth (unchanged in behaviour):
- Swap chain sized to the window (no frames dropped by Windows scaling them); `LARP_SWAP_WINDOW=0` = off.
- Frame generation shown from a high-priority present queue (no clumped frames); `LARP_PRESENT_QUEUE=0` = off.
- Frame generation pacer for games below their cap (`LARP_FG_PACE_SHORT=0` = old behaviour).
- HDR on the monitor Windows has in HDR mode, on any output.
- Short key taps and clicks kept (melee combos), F1 performance panel, `fps | FG | ms` in the window title,
  frame generation counters in the log, `frame_rate = uncapped`, windowed by default.

Changed against v1.1.12-zyanth:
- Window title now `<game> | LarpCity v1.2.4-zyanth | fps N | FG N | ms/frame` (upstream names the build there).
- F1 cycles upstream's new panel sizes (small, medium, off) instead of on/off.

From upstream v1.2.0–v1.2.4 (highlights): blocky/square sun shadows and dark patches after a restart fixed (v1.2.2),
square reflections on NVIDIA fixed (v1.2.1), no multi-second freezes when fades first appear (v1.2.1), 58 fixes in
v1.2.3 (crashes, races, launcher paths), Italian and Russian, more than one key per movement direction, saves listed
once after an interrupted migration, first-frame hang with a full atom table fixed, `settings.ini` no longer wiped
when not UTF-8 (v1.2.4). Upstream removed `LARP_KEEP_GAME_TAA`: the game's own TAA now stays on with DLSS.

Shader cache: v1.2.4 rebuilds the whole cache once (several minutes on the first start).

## v1.1.12-zyanth (2026-12-06)

Ported to upstream v1.1.12. New: frame generation 3x/4x pacer for a game below its cap (its own frame was shown
late; `LARP_FG_PACE_SHORT=0` = old), HDR on any output. The HDR scene/HUD order is upstream's own from v1.1.12.

## v1.1.11-zyanth (2026-12-06)

Ported to upstream v1.1.11 (drawn pipelines kept from the second launch).

## v1.1.10-zyanth (2026-12-06)

Ported to upstream v1.1.10 (RTX 50 crash fix, CPU and memory work, direct mouse camera by default).

## v1.0.11-zyanth (2026-12-06)

First release on larp v1.0.11: window-sized swap chain, present queue for frame generation, the device-removed fix
that came with it, key tap latch, uncapped option, fps/FG in the window title, F1 panel, VIctory-style keys.
