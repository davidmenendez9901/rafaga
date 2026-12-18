import type { SegmentView } from "../api";

/** One bar per byte range: filled part is downloaded. */
export function SegmentMap({ segments, total }: { segments: SegmentView[]; total: number | null }) {
  if (!total || total <= 0) return null;
  return (
    <div className="segment-map" role="img" aria-label="Segment map">
      {segments.map((s, i) => {
        const end = s.end == null ? total - 1 : s.end;
        const left = (s.start / total) * 100;
        const width = ((end - s.start + 1) / total) * 100;
        const done = (s.downloaded / total) * 100;
        return (
          <div key={i} className="segment" style={{ left: `${left}%`, width: `${width}%` }}>
            <div className="segment-done" style={{ width: `${Math.min(100, (done / width) * 100)}%` }} />
          </div>
        );
      })}
    </div>
  );
}
