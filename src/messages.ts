// The app's own strings. The kit registers its own (common.*).
import { registerMessages } from "@blueprint/shared/i18n";

registerMessages("ar", {
  "capture.copy": "نسخ (Enter)",
  "capture.save": "حفظ PNG (Ctrl+S)",
  "capture.cancel": "إلغاء (Esc)",
  "capture.copyFailed": "تعذّر النسخ: {e}",
  "capture.saveFailed": "تعذّر الحفظ: {e}",

  "hotkey.title": "اختصار الالتقاط",
  "hotkey.body": "يعمل Uni Snap من شريط النظام بجانب الساعة. اضغط الاختصار في أي وقت لالتقاط جزء من الشاشة.",
  "hotkey.change": "تغيير",
  "hotkey.press": "اضغط المفاتيح الجديدة…",
  "hotkey.pressHint": "Esc للإلغاء",
  "hotkey.taken": "الاختصار {k} محجوز لبرنامج آخر. اختر اختصاراً مختلفاً.",
  "hotkey.invalid": "استخدم Ctrl أو Alt مع حرف أو رقم، أو مفتاحاً مثل F9 أو Print Screen.",
  "hotkey.failed": "تعذّر حفظ الاختصار: {e}",
  "hotkey.ready": "جاهز",
  "hotkey.off": "غير مفعّل",
});

registerMessages("en", {
  "capture.copy": "Copy (Enter)",
  "capture.save": "Save PNG (Ctrl+S)",
  "capture.cancel": "Cancel (Esc)",
  "capture.copyFailed": "Could not copy: {e}",
  "capture.saveFailed": "Could not save: {e}",

  "hotkey.title": "Capture shortcut",
  "hotkey.body": "Uni Snap runs in the system tray, next to the clock. Press the shortcut at any time to capture part of the screen.",
  "hotkey.change": "Change",
  "hotkey.press": "Press the new keys…",
  "hotkey.pressHint": "Esc to cancel",
  "hotkey.taken": "{k} is used by another program. Choose a different shortcut.",
  "hotkey.invalid": "Use Ctrl or Alt with a letter or number, or a key such as F9 or Print Screen.",
  "hotkey.failed": "Could not save the shortcut: {e}",
  "hotkey.ready": "Ready",
  "hotkey.off": "Not active",
});
