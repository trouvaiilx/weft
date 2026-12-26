/** Weft's mark, in the colours of the theme. Drawn in design/brand/symbol.svg. */
export function WeftMark({ size }: { size: number }) {
  return (
    <svg className="weft-mark" viewBox="0 0 256 256" width={size} height={size} aria-hidden="true">
      <path
        fill="var(--ink-primary)"
        d="M16 42 L16 168 A47 47 0 0 0 101.88 194.41 L161.91 106.04 A41 41 0 1 0 94.09 106.04 L105.63 123.04 L122.56 98.13 L117.25 90.31 A13 13 0 1 1 138.75 90.31 L78.72 178.68 A19 19 0 0 1 44 168 L44 42 Z"
      />
      <path
        fill="var(--accent)"
        d="M133.44 163.97 L154.12 194.41 A47 47 0 0 0 240 168 L240 42 L212 42 L212 168 A19 19 0 0 1 177.28 178.68 L150.37 139.05 Z"
      />
    </svg>
  );
}
