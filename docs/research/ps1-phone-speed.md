# PlayStation speed on a phone

Recorded 2026-12-28. Method and the 10 ms rule: `docs/research/ps1-3d-design.md`, sections 5.2 to 5.5.

## Question

Does a heavy 3D scene (processor, 3D unit and software picture together) take 10 ms or less a frame on an ordinary phone? If not, a faster way of running code has to be planned before discs (stage 5).

## Answer in one paragraph

**No. On Louis's Samsung Galaxy S24 Ultra in Brave the slow frame is 15.50 ms by the design's rule, over the 10 ms limit.** The translation card was therefore created: "PlayStation code translated to WebAssembly" (F-377), linked to the PlayStation goal and added to what the discs card (F-355) waits for. This is one phone and one scene, not all phones.

## Findings

1. **The record**, run three times by Louis on 2026-12-28 (the dates in the reports are in UTC). Source: Louis's answer to the question on the stage 3 card.

| | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Slow frame (the run's figure) | 15.30 ms | 15.80 ms | 15.50 ms |
| Flat out: median / slow / worst / mean | 6.10 / 6.30 / 6.50 / 6.15 ms | 6.20 / 6.40 / 6.50 / 6.21 ms | 6.30 / 6.40 / 6.60 / 6.26 ms |
| Paced (59.83 a second): median / slow / worst / mean | 13.00 / 15.30 / 18.00 / 13.02 ms | 13.20 / 15.80 / 19.30 / 13.04 ms | 12.90 / 15.50 / 19.40 / 12.82 ms |
| Split of flat-out mean: software picture | 2.02 ms | 2.02 ms | 2.04 ms |
| Split of flat-out mean: processor, 3D unit and the rest | 4.13 ms | 4.19 ms | 4.22 ms |
| Date as reported | 2026-12-29T03:44:15.609Z | 2026-12-29T03:49:06.090Z | 2026-12-29T03:49:47.118Z |

Common to all three, as reported:

- Phone: Samsung Galaxy S24 Ultra (named by Louis).
- Browser: Brave (named by Louis). The browser identifies itself as `Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Mobile Safari/537.36`; processor cores 6; screen 384 x 832, 2.8125 pixels per point.
- Scene: Pipit heavy scene, version 1. In a frame: 312,270 instructions, 4,452 3D commands, 747 triangles, 153,767 pixels (28,220 blended).
- Pipit: `0.1.0+20261228100727.c3afbc3-dirty` (the build of the stage 3 work before review).
- 600 frames each way after 120 to warm up; clock step 0.100 ms. No run was marked as not counting.
- Battery saver and temperature: asked for (off, not hot), not reported back.

2. **The rule applied.** Each run's figure is the larger of its two slow frames (paced in all three): 15.30, 15.80, 15.50. The middle one is **15.50 ms**, over 10.0 ms. <!-- checked: c3afbc3 | web/src/features/speed.ts -->

3. **Only the paced way is over the limit.** Flat out the slow frame is 6.30 to 6.40 ms; paced it is 15.30 to 15.80 ms, about twice as slow for the same work. The design takes the larger one because real play is paced.

## Uncertainties

- **The phone is not an ordinary one.** The S24 Ultra is a top model. Inference: a mid-range phone would likely be slower, so the verdict would not change, but no figure for one exists.
- **Why paced is slower** was not measured. Inference: the phone lowers its processor clock, or moves the work to a slower core, when it rests between frames.
- **Other browsers** were not tried. Brave may differ from Chrome on the same phone.
- **The `Android 10; K` text** is what the browser chose to report and is not taken as the phone's Android version.
- **Real play** also shows the picture on the screen, which the check leaves out. The worst paced frames (18.00 to 19.40 ms) are longer than one console frame (16.7 ms), so this scene may drop an occasional frame on this phone today.

## Recommendations

1. F-377: before designing the translation, measure where a paced frame goes on this phone. Inference from the flat-out split: processor, 3D unit and the rest are about two thirds of a frame; if paced slows everything alike, that whole share would have to run at least 2.1 times faster to bring 15.5 ms to 10 ms. Translation speeds up only part of the share, so it may not be enough alone.
2. F-377: finish with the same check, same scene and same phone, and record it here.
3. Documentation of stage 3: give the figure with phone, browser and scene, say that it is over the limit, and say it is one phone only.
