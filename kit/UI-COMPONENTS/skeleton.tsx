import { cn } from "@blueprint/shared/utils";

/** A loading placeholder with a moving sheen. */
export function Skeleton({ className }: { className?: string }) {
  return <div className={cn("u-skel h-4", className)} />;
}

export function SkeletonRows({ rows = 6 }: { rows?: number }) {
  return (
    <div className="flex flex-col gap-3 p-5">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="flex items-center gap-4">
          <Skeleton className="h-4 w-20" />
          <Skeleton className="h-4 flex-1" />
          <Skeleton className="h-4 w-28" />
        </div>
      ))}
    </div>
  );
}
