/** The D of Depesche, folded from a strip of paper. The app's icon in apps/desktop/icons shows the same shape. */
export function Logo({ size = 22 }: { size?: number }) {
  return (
    <svg viewBox="22 18 59 64" width={size} height={size} aria-hidden className="shrink-0">
      <path fillRule="evenodd" d="M25 21h30l23 23v12L55 79H25zM43 39v22h5l12-11-12-11z" fill="currentColor" />
      <path d="M55 21l23 23v6H60L48 39V21z" fill="var(--fold)" />
    </svg>
  );
}
