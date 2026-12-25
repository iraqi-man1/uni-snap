import "./app.config";
// Renders the navigation shell with the same pages, icons and labels in both apps.
// The position and size come from the URL (?pos=top&size=full) and are written to the app's own storage key.
import { createRoot } from "react-dom/client";
import "./index.css";
import { NavShell } from "@blueprint/nav/shell";
import { LayoutDashboard, Building2, Network, FolderTree, Archive, Inbox, Send, AlarmClock, BarChart3, Settings, RefreshCw, Trash2 } from "lucide-react";

const q = new URLSearchParams(location.search);
const pos = q.get("pos") ?? "top", size = q.get("size") ?? "full";
const base = { position: pos, size, width: 240, order: [], hidden: [], pinLast: true, hintSeen: true, layout: 2 };
localStorage.setItem("myapp.nav", JSON.stringify(base));

const P = [
  ["dashboard", "لوحة التحكم", LayoutDashboard], ["profile", "ملف الجامعة", Building2], ["departments", "الأقسام", Network], ["categories", "التصنيفات", FolderTree],
  ["documents", "كل الوثائق", Archive], ["incoming", "الوارد", Inbox], ["outgoing", "الصادر", Send], ["followup", "المتابعة", AlarmClock], ["reports", "التقارير", BarChart3],
  ["settings", "الإعدادات", Settings], ["updates", "التحديثات", RefreshCw], ["trash", "المحذوفات", Trash2],
] as const;
const item = (id: string) => { const [, label, Icon] = P.find((p) => p[0] === id)!; return { id, label, icon: <Icon />, pinned: id === "dashboard" || id === "settings" }; };
const groups = [
  { id: "setup", title: "الإعداد", items: ["dashboard", "profile", "departments", "categories"].map(item) },
  { id: "archive", title: "الأرشيف", items: ["documents", "incoming", "outgoing", "followup", "reports"].map(item) },
  { id: "system", title: "النظام", items: ["settings", "updates", "trash"].map(item) },
];

function Page() {
  return <section data-spec="nav" style={{ width: 1440, height: 900, position: "relative", overflow: "hidden" }}>
    <NavShell groups={groups} active="dashboard" onSelect={() => {}} title={{ name: "UniArchive", version: "1.2.0", tagline: "أرشيف الجامعة الإلكتروني" }}>
      <div data-spec-content="1" style={{ padding: 24 }}>محتوى الصفحة</div>
    </NavShell>
  </section>;
}
createRoot(document.getElementById("root")!).render(<Page />);
