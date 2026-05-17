import { ReactNode } from "react";

export function Tabs<T extends string>({
  tabs,
  value,
  onChange,
  className = "",
}: {
  tabs: { value: T; label: string }[];
  value: T;
  onChange: (next: T) => void;
  className?: string;
}) {
  return (
    <div className={`flex gap-1 border-b border-border ${className}`}>
      {tabs.map((t) => (
        <button
          key={t.value}
          className={`px-3 py-1.5 text-sm rounded-t ${value === t.value ? "bg-muted text-foreground" : "text-muted-foreground hover:text-foreground"}`}
          onClick={() => onChange(t.value)}
        >
          {t.label}
        </button>
      ))}
    </div>
  );
}

export function TabPanel({ children }: { children: ReactNode }) {
  return <div className="pt-4">{children}</div>;
}
