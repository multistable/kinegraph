// SPDX-License-Identifier: Apache-2.0
// The Design System artifact's cover, `components/Cover/preview.html`: the card above the system.
//
// One layout of 960 × 288: three blocks of the system's colours, one pattern, and the name with the
// line that says what the system is. Each `var()` that it reads is a design token of `tokens.css`,
// and each fill, stroke and radius of its drawing a class bound to one, or none; its sizes and
// places are its own, and the theme is the artifact's page's.

/** The cover's height, which its first line tells the artifact's page. */
export const COVER_HEIGHT = 288;

/** Returns the cover, with the system's name and its one line under it. */
export function cover(name: string, tagline: string): string {
  const lamps = [56, 88, 120].flatMap((y) =>
    [640, 672, 704, 736, 768, 800, 832, 864].map(
      (x) => `<rect class="lamp" x="${x}" y="${y}" width="16" height="16"/>`,
    ),
  );
  return `<!-- @dsCard height=${COVER_HEIGHT} -->
<div class="cover">
  <svg viewBox="0 0 960 ${COVER_HEIGHT}" width="960" height="${COVER_HEIGHT}" aria-hidden="true">
    <!--
      blocks: --ink 400x200, --frame 288x64, --signal 48x48 edged in --on-signal
      arrangement: the ink plate flush with the top and the right edges, the frame band with the bottom edge under it, both with rounded corners; the signal small at the band's end
      pattern: 24 square lamps, unlit, on the plate, from "square lamps, and one amber that means a person is needed. Only the abnormal is lit."
      scales: lamps 16 wide at --space-32; --space-24 between blocks; --radius-panel on the plate and the band, --radius-plate on a lamp, --radius-control on the signal
    -->
    <rect class="plate" x="560" y="0" width="400" height="200"/>
    <rect class="band" x="560" y="224" width="288" height="64"/>
    <rect class="signal" x="872" y="232" width="48" height="48"/>
    ${lamps.join("\n    ")}
  </svg>
  <div class="words">
    <h1>${name}</h1>
    <p>${tagline}</p>
  </div>
</div>
<style>
  body { margin: 0; background: var(--ground); }
  .cover { position: relative; width: 960px; height: ${COVER_HEIGHT}px; overflow: hidden; background: var(--ground); }
  .cover svg { position: absolute; inset: 0; }
  .plate { fill: var(--ink); rx: var(--radius-panel); }
  .band { fill: var(--frame); rx: var(--radius-panel); }
  .signal { fill: var(--signal); stroke: var(--on-signal); stroke-width: var(--line-regular); rx: var(--radius-control); }
  .lamp { fill: none; stroke: var(--frame); stroke-width: var(--line-quiet); rx: var(--radius-plate); }
  .words { position: absolute; left: 40px; bottom: 32px; max-width: 400px; }
  .words h1 { margin: 0; font: 800 72px/0.92 var(--font-display); color: var(--ink); }
  .words p { margin: var(--space-12) 0 0; font: 400 13px/1.45 var(--font-text); color: var(--ink-muted); }
</style>
`;
}
