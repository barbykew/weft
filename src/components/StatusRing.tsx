import { For } from "solid-js";
import type { Status } from "../lib/ipc";

const LABEL: Record<Status, string> = {
  starting: "Starting",
  idle: "Idle",
  busy: "Working",
  waiting: "Needs approval",
  exited: "Exited",
};

export const statusLabel = (s: Status) => LABEL[s];

/** A thread spool in the agent's dye. Busy: it winds. Waiting: it blinks weld-yellow. */
export function Spool(props: { color: string; status: Status }) {
  return (
    <svg class="spool" data-s={props.status} style={{ "--c": props.color }} viewBox="0 0 14 14" aria-label={LABEL[props.status]}>
      <title>{LABEL[props.status]}</title>
      <circle cx="7" cy="7" r="6" fill="none" stroke="currentColor" stroke-width="1.2" stroke-dasharray={props.status === "exited" ? "2 2" : undefined} />
      <g class="spool-wind" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round">
        <path d="M4.2 4.6 L9.8 9.4" opacity={props.status === "exited" ? 0 : 1} />
        <path d="M4.2 9.4 L9.8 4.6" opacity={props.status === "busy" ? 0.5 : 0} />
      </g>
      <circle cx="7" cy="7" r="1.6" fill="currentColor" />
    </svg>
  );
}

/** Context injected into an agent, drawn as a punch-card strip: one hole per 250 tokens. */
export function PunchStrip(props: { tokens: number; slots?: number }) {
  const slots = () => props.slots ?? 10;
  const on = () => Math.min(slots(), Math.ceil(props.tokens / 250));
  return (
    <span class="punch" title={`~${props.tokens.toLocaleString()} tokens of shared context injected`}>
      <For each={Array.from({ length: slots() })}>{(_, i) => <i classList={{ on: i() < on() }} />}</For>
    </span>
  );
}
