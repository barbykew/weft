import { For, type JSX } from "solid-js";

/**
 * Renders the small markdown subset handoffs use (headings, bullets, quotes,
 * **bold** and `code`) as elements. No HTML is ever injected.
 */
function inline(text: string): JSX.Element[] {
  const out: JSX.Element[] = [];
  const re = /(\*\*[^*]+\*\*|`[^`]+`)/g;
  let last = 0;
  for (const m of text.matchAll(re)) {
    if (m.index! > last) out.push(text.slice(last, m.index));
    const tok = m[0];
    out.push(tok.startsWith("**") ? <strong class="font-medium text-linen">{tok.slice(2, -2)}</strong> : <code class="path text-linen">{tok.slice(1, -1)}</code>);
    last = m.index! + tok.length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

export function Md(props: { text: string }) {
  const lines = () => props.text.split("\n");
  return (
    <div class="grid gap-1">
      <For each={lines()}>
        {(line) => {
          const t = line.trimEnd();
          if (!t.trim()) return <div class="h-1" />;
          if (/^#{1,6}\s/.test(t)) return <div class="font-cond text-[12.5px] font-semibold text-linen">{t.replace(/^#+\s*/, "")}</div>;
          if (/^\s*[-*]\s/.test(t))
            return (
              <div class="flex gap-2 pl-1">
                <span class="mt-[7px] h-[3px] w-[3px] flex-none rounded-full bg-linen-3" />
                <span>{inline(t.replace(/^\s*[-*]\s/, ""))}</span>
              </div>
            );
          if (t.startsWith(">")) return <div class="border-l border-rule-2 pl-2 text-linen-3">{inline(t.replace(/^>\s?/, ""))}</div>;
          return <div>{inline(t)}</div>;
        }}
      </For>
    </div>
  );
}
