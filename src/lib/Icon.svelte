<script lang="ts" module>
  // ReviewGlass's own line icons, 16 by 16, drawn in the text's colour: one stroke and
  // one size everywhere, where the font's symbols and emoji each had their own. An icon
  // is never the only name of a control: the button carries the label and the tooltip.
  const PATHS = {
    move: "M8 1.8v12.4M1.8 8h12.4M6 3.8l2-2 2 2M6 12.2l2 2 2-2M3.8 6l-2 2 2 2M12.2 6l2 2-2 2",
    lock: "M3.5 7.2h9v6.3h-9zM5.3 7.2V5a2.7 2.7 0 0 1 5.4 0v2.2",
    unlock: "M3.5 7.2h9v6.3h-9zM5.3 7.2V4.6a2.7 2.7 0 0 1 5.2-1",
    minus: "M3.5 8h9",
    plus: "M3.5 8h9M8 3.5v9",
    smaller: "M2 3.5h12v9H2zM5.5 8h5",
    larger: "M2 3.5h12v9H2zM5.5 8h5M8 5.5v5",
    halo: "M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0zM9.6 8a1.6 1.6 0 1 1-3.2 0 1.6 1.6 0 0 1 3.2 0z",
    diff: "M2 2.5h8.5V11H2zM5.5 11v2.5H14V5h-3.5M4.5 6.7h3.6M6.3 4.9v3.6",
    drawer: "M2 2.5h12v11H2zM2 6h12M4.5 8.7h7M4.5 11h7",
    up: "M3.5 10 8 5.5l4.5 4.5",
    down: "M3.5 6 8 10.5 12.5 6",
    left: "M10 3.5 5.5 8l4.5 4.5",
    right: "M6 3.5 10.5 8 6 12.5",
    hide: "M3.5 12.5h9",
    close: "M3.8 3.8l8.4 8.4M12.2 3.8l-8.4 8.4",
    camera: "M1.8 5h2.9l1.2-1.8h4.2L11.3 5h2.9v8H1.8zM10.3 8.8a2.3 2.3 0 1 1-4.6 0 2.3 2.3 0 0 1 4.6 0z",
    warn: "M8 2.2 14.5 13.5h-13zM8 6.3v3.6M8 11.4v.6",
    check: "M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0zM5.2 8.3l2 2 3.6-4.2",
    off: "M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0zM5.5 8h5",
    pane: "M2 2.5h12v11H2zM5 5.5h6v5H5z",
    release: "M2 2.5h12v11H2zM6 6l4 4M10 6l-4 4",
    grip: "M13.5 5.5l-8 8M13.5 10l-3.5 3.5",
    "see-through": "M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0zM8 2v12",
    "side-left": "M2 2.5h12v11H2zM7 2.5v11",
    "side-right": "M2 2.5h12v11H2zM9 2.5v11",
    "side-above": "M2 2.5h12v11H2zM2 7h12",
    "side-below": "M2 2.5h12v11H2zM2 9h12",
  } as const;
  /** The part of an icon that is filled: which half, which side. */
  const FILLS: Partial<Record<keyof typeof PATHS, string>> = {
    "see-through": "M8 2a6 6 0 0 1 0 12z",
    "side-left": "M2 2.5h5v11H2z",
    "side-right": "M9 2.5h5v11H9z",
    "side-above": "M2 2.5h12V7H2z",
    "side-below": "M2 9h12v4.5H2z",
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
  {#if FILLS[name]}<path class="fill" d={FILLS[name]} />{/if}
  <path d={PATHS[name]} />
</svg>

<style>
  svg {
    display: block;
    flex: none;
    width: 1.25em;
    height: 1.25em;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .fill {
    fill: currentColor;
    stroke: none;
  }
</style>
