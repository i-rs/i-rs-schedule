import { useEffect, useSyncExternalStore } from "react";

export type Theme = "light" | "dark";

let listeners: Array<() => void> = [];
let cached: Theme | null = null;

function detect(): Theme {
  if (typeof window === "undefined") return "light";
  const stored = localStorage.getItem("theme");
  if (stored === "dark" || stored === "light") return stored;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function current(): Theme {
  if (cached === null) cached = detect();
  return cached;
}

function apply(theme: Theme) {
  const root = document.documentElement;
  root.classList.remove("light", "dark");
  root.classList.add(theme);
  localStorage.setItem("theme", theme);
}

function emit() {
  for (const listener of listeners) listener();
}

export function setTheme(theme: Theme) {
  cached = theme;
  apply(theme);
  emit();
}

export function subscribe(listener: () => void) {
  listeners.push(listener);
  return () => {
    listeners = listeners.filter((l) => l !== listener);
  };
}

export function useTheme() {
  const theme = useSyncExternalStore(subscribe, current, current);
  useEffect(() => {
    apply(theme);
  }, [theme]);
  return {
    theme,
    toggle: () => setTheme(current() === "dark" ? "light" : "dark"),
    setTheme,
  };
}
