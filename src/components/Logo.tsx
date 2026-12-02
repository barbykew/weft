/** A plain-weave mark: three linen warp ends crossed by three madder picks, over-under. */
export function Logo(props: { size?: number }) {
  const s = props.size ?? 18;
  const p = [4.5, 10.25, 16];
  return (
    <svg width={s} height={s} viewBox="0 0 24 24" aria-hidden="true">
      {p.map((y) => (
        <rect x="2.5" y={y} width="19" height="3.5" fill="#d4573b" />
      ))}
      {p.map((x) => (
        <rect x={x} y="2.5" width="3.5" height="19" fill="#e8dfcb" />
      ))}
      {p.flatMap((x, i) => p.map((y, j) => ((i + j) % 2 === 0 ? <rect x={x} y={y} width="3.5" height="3.5" fill="#d4573b" /> : null)))}
    </svg>
  );
}
