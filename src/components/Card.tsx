import { ReactNode } from "react";

export function Card({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="rounded-lg border border-border bg-background p-4">
      <h2 className="text-sm font-medium text-muted-foreground mb-2">{title}</h2>
      {children}
    </section>
  );
}
