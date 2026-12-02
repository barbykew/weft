import { onCleanup, onMount } from "solid-js";
import { COLORS } from "../lib/store";

/**
 * A 2/2 twill woven pick by pick: linen warp ends, weft picks in natural dyes.
 * One orchestrated motion on load, then it rests. Instant under reduced motion.
 */
export function WeaveBand(props: { picks?: number; cell?: number; class?: string }) {
  let canvas!: HTMLCanvasElement;
  let raf = 0;
  const picks = props.picks ?? 18;
  const cell = props.cell ?? 6;

  // Weft colour per pick: mostly ink-blue ground with dyed stripes.
  const ground = "#2a3350";
  const stripe = (row: number) => {
    const band = row % 9;
    if (band === 3 || band === 4) return COLORS[Math.floor(row / 9) % COLORS.length];
    if (band === 6) return COLORS[(Math.floor(row / 9) + 2) % COLORS.length];
    return ground;
  };

  onMount(() => {
    const dpr = window.devicePixelRatio || 1;
    const w = canvas.clientWidth;
    const h = picks * cell;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const ctx = canvas.getContext("2d")!;
    ctx.scale(dpr, dpr);
    const ends = Math.floor(w / cell);

    const drawWarp = () => {
      ctx.fillStyle = "#0a0d15";
      ctx.fillRect(0, 0, w, h);
      for (let e = 0; e < ends; e++) {
        ctx.fillStyle = "rgba(232,223,203,0.28)";
        ctx.fillRect(e * cell + 1, 0, cell - 2, h);
      }
    };
    const drawPick = (row: number, upTo: number) => {
      const y = h - (row + 1) * cell; // weave grows from the bottom, like cloth on the beam
      for (let e = 0; e < upTo; e++) {
        const over = (e + row) % 4 < 2; // 2/2 twill: diagonal ribs
        if (over) {
          ctx.fillStyle = stripe(row);
          ctx.fillRect(e * cell, y + 1, cell, cell - 2);
        } else {
          ctx.fillStyle = stripe(row);
          ctx.fillRect(e * cell, y + 1, 1, cell - 2);
          ctx.fillStyle = "#cfc5b0";
          ctx.fillRect(e * cell + 1, y, cell - 2, cell);
        }
      }
    };

    drawWarp();
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches || !!(window as { __WEFT_DEMO__?: boolean }).__WEFT_DEMO__;
    if (reduce) {
      for (let r = 0; r < picks; r++) drawPick(r, ends);
      return;
    }
    // The shuttle crosses once per pick.
    let row = 0;
    let col = 0;
    const step = () => {
      col = Math.min(ends, col + Math.ceil(ends / 7));
      drawPick(row, col);
      if (col >= ends) {
        row++;
        col = 0;
      }
      if (row < picks) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
  });
  onCleanup(() => cancelAnimationFrame(raf));

  return <canvas ref={canvas} class={props.class} style={{ width: "100%", height: `${picks * cell}px`, display: "block" }} />;
}
