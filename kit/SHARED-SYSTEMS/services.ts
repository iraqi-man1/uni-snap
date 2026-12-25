/**
 * App-wide services, all as small zustand stores with imperative helpers:
 * toasts, a confirm dialog, a context menu, background jobs and overlay flags.
 */
import { create } from "zustand";
import type { ReactNode } from "react";
import { uid } from "./utils";

/* ───────── Toasts ───────── */
export type ToastTone = "success" | "error" | "info";
export interface Toast {
  id: string;
  tone: ToastTone;
  text: string;
  action?: { label: string; run: () => void };
  leaving?: boolean;
}

interface ToastState {
  toasts: Toast[];
  push: (t: Omit<Toast, "id">) => string;
  dismiss: (id: string) => void;
}

export const useToasts = create<ToastState>((set, get) => ({
  toasts: [],
  push: (t) => {
    const id = uid();
    set((s) => ({ toasts: [...s.toasts, { ...t, id }].slice(-5) }));
    const ms = t.tone === "error" ? 7000 : t.action ? 6000 : 3500;
    window.setTimeout(() => get().dismiss(id), ms);
    return id;
  },
  dismiss: (id) => {
    if (!get().toasts.some((x) => x.id === id && !x.leaving)) return;
    set((s) => ({ toasts: s.toasts.map((x) => (x.id === id ? { ...x, leaving: true } : x)) }));
    window.setTimeout(() => set((s) => ({ toasts: s.toasts.filter((x) => x.id !== id) })), 200);
  },
}));

export const toast = {
  success: (text: string, action?: Toast["action"]) => useToasts.getState().push({ tone: "success", text, action }),
  error: (text: string, action?: Toast["action"]) => useToasts.getState().push({ tone: "error", text, action }),
  info: (text: string, action?: Toast["action"]) => useToasts.getState().push({ tone: "info", text, action }),
};

/* ───────── Confirm dialog (replaces window.confirm) ───────── */
export interface ConfirmReq {
  title: string;
  body?: ReactNode;
  confirmLabel: string;
  danger?: boolean;
  /** If set, the user must type this text to enable the confirm button. */
  typeToConfirm?: string;
  resolve: (ok: boolean) => void;
}

interface ConfirmState {
  req: ConfirmReq | null;
  open: (r: Omit<ConfirmReq, "resolve">) => Promise<boolean>;
  close: (ok: boolean) => void;
}

export const useConfirm = create<ConfirmState>((set, get) => ({
  req: null,
  open: (r) => new Promise<boolean>((resolve) => set({ req: { ...r, resolve } })),
  close: (ok) => {
    get().req?.resolve(ok);
    set({ req: null });
  },
}));

export const confirmDialog = (r: Omit<ConfirmReq, "resolve">) => useConfirm.getState().open(r);

/* ───────── Context menu ───────── */
export interface MenuItem {
  label: string;
  icon?: ReactNode;
  shortcut?: string;
  danger?: boolean;
  disabled?: boolean;
  run: () => void;
}
export type MenuEntry = MenuItem | "sep";

interface MenuState {
  x: number;
  y: number;
  items: MenuEntry[] | null;
  open: (x: number, y: number, items: MenuEntry[]) => void;
  close: () => void;
}

export const useMenu = create<MenuState>((set) => ({
  x: 0,
  y: 0,
  items: null,
  open: (x, y, items) => set({ x, y, items }),
  close: () => set({ items: null }),
}));

/** Use in onContextMenu handlers. Inputs keep the native menu (copy and paste). */
export function openMenu(e: { clientX: number; clientY: number; preventDefault: () => void; stopPropagation: () => void }, items: MenuEntry[]) {
  e.preventDefault();
  e.stopPropagation();
  useMenu.getState().open(e.clientX, e.clientY, items);
}

/* ───────── Background jobs (job bar) ───────── */
export interface Job {
  id: string;
  label: string;
  done: number;
  total: number;
  startedAt: number;
  cancelled: boolean;
}

interface JobState {
  jobs: Job[];
  start: (label: string, total: number) => Job;
  progress: (id: string, done: number) => void;
  finish: (id: string) => void;
  cancel: (id: string) => void;
}

export const useJobs = create<JobState>((set) => ({
  jobs: [],
  start: (label, total) => {
    const j: Job = { id: uid(), label, done: 0, total, startedAt: Date.now(), cancelled: false };
    set((s) => ({ jobs: [...s.jobs, j] }));
    return j;
  },
  progress: (id, done) => set((s) => ({ jobs: s.jobs.map((j) => (j.id === id ? { ...j, done } : j)) })),
  finish: (id) => set((s) => ({ jobs: s.jobs.filter((j) => j.id !== id) })),
  cancel: (id) => set((s) => ({ jobs: s.jobs.map((j) => (j.id === id ? { ...j, cancelled: true } : j)) })),
}));

/** A long task checks this between steps and stops when its job was cancelled. */
export const isCancelled = (id: string) => useJobs.getState().jobs.find((j) => j.id === id)?.cancelled ?? true;

/* ───────── Overlays: palette, shortcut sheet, celebration ───────── */
export interface CelebrateReq {
  title: string;
  body: string;
  stats?: { label: string; value: string }[];
}

interface OverlayState {
  palette: boolean;
  shortcuts: boolean;
  celebrate: CelebrateReq | null;
  /** Navigation arrange mode (drag to reorder, hide with ×). Set by a long press. */
  arrange: boolean;
  set: (p: Partial<Omit<OverlayState, "set">>) => void;
}

export const useOverlay = create<OverlayState>((set) => ({
  palette: false,
  shortcuts: false,
  celebrate: null,
  arrange: false,
  set: (p) => set(p),
}));
