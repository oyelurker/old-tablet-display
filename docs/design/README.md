# Phase 4B design review

Open [index.html](index.html) locally in a browser. No install or server is required. The preview uses sample device data. It never starts the host, changes the display topology or sends input. The title bar is decorative.

Switch designs while keeping the same screen open. Try Mirror, change the quality, then start and stop the simulated session. Check all four setup steps. Under Tablet, open the full-size view to review the waiting screen at 1920 × 1200.

| Direction | Windows controls and setup | Tablet | Trade-off |
| --- | --- | --- | --- |
| Frosted Graphite | Cyan action, tinted panels and a paired-display illustration | Static indigo wash and matching icon | Strongest visual identity. Test contrast on bright backgrounds before trying Mica. |
| Native Fluent | Neutral surfaces, compact corners and separated Windows-style rows | Flat charcoal background | Familiar controls with less distinction between products. |
| Minimal OLED | Black background, thin dividers and mint action | Black canvas with no decorative gradient | Fewer visual layers. On LCD tablets black pixels still require a backlight. |

**Preferred direction.** Frosted Graphite is the working design. Use Finish to compare Liquid Glass and Opaque. The glass preview uses a single blurred window, reflected edges and layered gradients. The tablet uses static highlights without backdrop blur. High contrast and reduced transparency use opaque surfaces. Keep the native default opaque until performance is measured. The finish and icon still need approval.

## Shared rules

- Use Segoe UI on Windows and system Roboto on Android. Set body text to 14 logical pixels on Windows and 16 sp on Android. Use 20 for section titles and 28 for the page heading. Allow text scaling and wrapping.
- Work on a 4-unit grid. Use 8–12 units inside groups, 16–24 between groups and 32 for the desktop content margin. Target about 760 × 540 logical pixels and allow scrolling on smaller work areas.
- Start with graphite #101218, raised panels #171A23, primary text #F3F6FF, secondary text #B7C0CE, cyan #58D8FA, indigo #8B93FF and mint #52DEAA. Pair mint with explicit state text. For light mode use #F6F8FC, #121521, #445163, #005E82 and #086744 respectively for background, text, secondary text, action and success.
- Preserve visible keyboard focus with a 3-unit outline and 3-unit offset. Use system colors in forced-colors mode. Underline selected segments and label status in words. Keep Android touch targets at least 48 dp.
- Limit hover feedback to 180 ms. Respect reduced motion and avoid decorative animation during streaming. Keep the Android waiting layout static and hide it on first decoded frame.
- On Windows, native Mica remains optional. Use opaque surfaces with high contrast, transparency disabled, unsupported hardware or a failed performance check. The browser backdrop filter illustrates the intended appearance. Mica requires a native Windows prototype.
- Keep display switching opt-in. Show the PC-screen-only consequence before starting. Disable mode and quality changes during a session. Keep Stop available through startup and reconnect. The real app must use engine state and measured rates.

## Review status

Chrome simulations covered all three screens at 100%, 125%, 150% and 200% device scale. For Frosted Graphite, keyboard checks covered mode selection, the four setup steps, focus returning to Start Display and opening help at 1920 × 1200. Dark, light and high contrast passed those checks. Reduced motion removed button transitions. Reduced transparency and forced colors removed the window blur.

Before closing 4B, review the finish and small icon sizes, export the Windows and Android icon variants, prototype native Mica and Android XML styling, then verify actual Windows scaling and tablet readability. Check text and focus contrast on light and dark backgrounds. Compare opaque and glass overhead against the [roadmap targets](../roadmap.md#performance) before enabling native glass by default.
