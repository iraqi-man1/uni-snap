//! Every visible text, in Arabic and English.
use crate::config::Lang;

macro_rules! strings {
    ($($name:ident: $ar:literal, $en:literal;)*) => {
        #[derive(Debug)]
        pub struct Strings { $(pub $name: &'static str,)* }
        pub const AR: Strings = Strings { $($name: $ar,)* };
        pub const EN: Strings = Strings { $($name: $en,)* };
        #[cfg(test)]
        const PAIRS: &[(&str, &str, &str)] = &[$((stringify!($name), $ar, $en),)*];
    };
}

strings! {
    tray_capture: "التقاط الشاشة", "Capture screen";
    tray_again: "إعادة آخر منطقة", "Capture last area again";
    tray_settings: "الإعدادات…", "Settings…";
    tray_update: "يوجد تحديث…", "Update available…";
    tray_quit: "إنهاء", "Quit";
    capture_failed: "تعذّر التقاط الشاشة.", "The screen could not be captured.";
    copy_failed: "تعذّر النسخ.", "Could not copy.";
    save_failed: "تعذّر الحفظ.", "Could not save.";

    select: "تحديد وتحريك (V)", "Select and move (V)";
    arrow: "سهم (A)", "Arrow (A)";
    text: "نص (T)", "Text (T)";
    rect: "مستطيل (R)", "Rectangle (R)";
    highlight: "قلم تمييز (H)", "Highlighter (H)";
    pixelate: "تمويه (P)", "Pixelate (P)";
    cover: "تغطية كاملة (C)", "Cover completely (C)";
    step: "رقم خطوة (N)", "Step number (N)";
    color: "اللون", "Color";
    small: "صغير", "Small";
    medium: "متوسط", "Medium";
    large: "كبير", "Large";
    undo: "تراجع (Ctrl+Z)", "Undo (Ctrl+Z)";
    redo: "إعادة (Ctrl+Y)", "Redo (Ctrl+Y)";
    copy: "نسخ (Enter)", "Copy (Enter)";
    save: "حفظ (Ctrl+S)، حفظ سريع (Ctrl+Shift+S)", "Save (Ctrl+S), quick save (Ctrl+Shift+S)";
    pin: "تثبيت فوق النوافذ (Ctrl+P)", "Pin on top (Ctrl+P)";
    cancel: "إلغاء (Esc)", "Cancel (Esc)";

    hotkey_title: "اختصار الالتقاط", "Capture shortcut";
    hotkey_body: "يعمل Uni Snap من شريط النظام بجانب الساعة. اضغط الاختصار في أي وقت لالتقاط جزء من الشاشة.",
        "Uni Snap runs in the system tray, next to the clock. Press the shortcut at any time to capture part of the screen.";
    hotkey_change: "تغيير", "Change";
    hotkey_stop: "إلغاء", "Cancel";
    hotkey_press: "اضغط المفاتيح الجديدة… (Esc للإلغاء)", "Press the new keys… (Esc to cancel)";
    hotkey_taken: "الاختصار {k} محجوز لبرنامج آخر. اختر اختصاراً مختلفاً.", "{k} is used by another program. Choose a different shortcut.";
    hotkey_invalid: "استخدم Ctrl أو Alt مع حرف أو رقم، أو مفتاحاً مثل F9.", "Use Ctrl or Alt with a letter or number, or a key such as F9.";
    hotkey_ready: "جاهز", "Ready";
    hotkey_off: "غير مفعّل", "Not active";

    general: "عام", "General";
    language: "اللغة", "Language";
    theme: "الوضع", "Theme";
    light: "فاتح", "Light";
    dark: "داكن", "Dark";
    system: "تلقائي", "System";
    autostart: "التشغيل مع ويندوز", "Start with Windows";

    next: "حفظ والتالي", "Save & next";
    guide_add: "احفظ هذه اللقطة وانتقل إلى التالية (G)", "Save this capture and go on to the next (G)";
    strip_count: "لقطات محفوظة: {v}", "Saved captures: {v}";
    strip_open: "إنهاء وتصدير", "Finish & export";
    ask_close: "هل تريد إغلاق هذه اللقطة؟ لن تُحفظ.", "Close this capture? It will not be saved.";
    ask_delete: "هل تريد حذف العنصر المحدد؟", "Delete the selected object?";
    ask_shot: "هل تريد حذف هذه اللقطة من الشرح؟", "Delete this capture from the guide?";
    ask_pin: "هل تريد إغلاق الصورة المثبتة؟", "Close the pinned image?";
    yes_close: "إغلاق", "Close";
    yes_delete: "حذف", "Delete";
    no_back: "رجوع", "Go back";
    confirm: "اسأل قبل الإغلاق والحذف", "Ask before closing and deleting";
    guide_auto_on: "✓ ترقيم تلقائي", "✓ Automatic numbers";
    guide_auto_off: "ترقيم يدوي", "My own numbers";
    guide_number: "الرقم", "Number";
    read: "استخراج النص (O)", "Copy the text in it (O)";
    read_done: "نُسخ النص ({v} حرف).", "Text copied ({v} characters).";
    read_none: "لا يوجد نص واضح في هذه المنطقة.", "No readable text in this area.";
    read_no_arabic: "نُسخ النص. لقراءة العربي، أضف اللغة العربية من إعدادات ويندوز.", "Text copied. To read Arabic, add the Arabic language in Windows settings.";
    read_missing: "لا توجد لغة لقراءة النص. أضف لغة من إعدادات ويندوز.", "Windows has no language installed that can read text. Add one in Windows settings.";
    long: "لقطة طويلة مع التمرير (L)", "Long capture with scrolling (L)";
    long_running: "جارٍ التمرير والالتقاط… اضغط Esc للتوقف.", "Scrolling and capturing… Press Esc to stop.";
    long_done: "نُسخت اللقطة الطويلة ({v}). اضغط هنا لحفظها.", "Long capture copied ({v}). Click to save it.";
    long_still: "لم تتحرك الصفحة، فنُسخت المنطقة كما هي.", "The page did not move, so the area was copied as it is.";
    guide_added: "حُفظت اللقطة {v}. انتقل إلى المكان التالي ثم اضغط {k}", "Capture {v} saved. Go to the next place, then press {k}";
    guide_changed: "تعدّلت اللقطة {v}. اضغط هنا لفتح الشرح.", "Capture {v} was changed. Click to open the guide.";
    tray_guide: "الشرح ({v})…", "Guide ({v})…";
    guide_window: "الشرح", "Guide";
    guide_title: "عنوان الشرح", "Title of the guide";
    guide_empty: "الشرح فارغ. التقط الشاشة، ثم اضغط زر «حفظ والتالي».", "The guide is empty. Capture the screen, then press \"Save & next\".";
    guide_up: "↑ أعلى", "↑ Up";
    guide_down: "↓ أسفل", "↓ Down";
    guide_edit: "تعديل", "Edit";
    guide_delete: "حذف", "Delete";
    guide_step: "عنوان الخطوة", "Step title";
    guide_note: "الوصف", "Note";
    guide_url: "رابط (اختياري)", "Link (optional)";
    guide_bad_url: "رابط: هذا ليس عنوان موقع، ولن يظهر في الملف", "Link: this is not a web address, so it will be left out";
    guide_clear: "شرح جديد", "New guide";
    guide_pdf: "تصدير PDF", "Export PDF";
    guide_html: "تصدير HTML", "Export HTML";
    guide_png: "صورة طويلة", "Long image";
    guide_lost: "يوجد شرح لم يُصدَّر بعد، وسيضيع. هل تريد المتابعة؟", "There is a guide you have not exported. It will be lost. Continue?";
    guide_too_long: "الشرح أطول من أن يكون صورة واحدة. استخدم PDF أو HTML.", "The guide is too long for one image. Use PDF or HTML.";
    guide_no_edit: "لا يمكن تعديل هذه اللقطة لأن حجم الشاشة تغيّر.", "This capture cannot be edited because the screen size has changed.";
    folder: "الحفظ السريع", "Quick save";
    folder_change: "تغيير", "Change";
    folder_default: "الصور ← Uni Snap", "Pictures → Uni Snap";

    updates: "التحديثات", "Updates";
    version: "الإصدار {v}", "Version {v}";
    update_check: "تحقق الآن", "Check now";
    update_checking: "جارٍ التحقق…", "Checking…";
    update_never: "لم يتم التحقق بعد", "Not checked yet";
    update_latest: "أنت تستخدم أحدث إصدار.", "You have the latest version.";
    update_available: "الإصدار {v} متوفر.", "Version {v} is available.";
    update_install: "تنزيل وتثبيت", "Download and install";
    update_downloading: "جارٍ التحميل…", "Downloading…";
    update_failed: "تعذّر الوصول إلى التحديثات. حاول لاحقاً.", "Updates could not be reached. Try again later.";
    update_damaged: "الملف المحمّل تالف ولم يُثبّت. حاول مجدداً.", "The download was damaged and was not installed. Try again.";
    update_auto: "التحقق تلقائياً كل 6 ساعات", "Check automatically every 6 hours";
    privacy: "تبقى لقطاتك على هذا الجهاز. لا يتصل التطبيق بالإنترنت إلا للتحقق من التحديثات عندما تطلب ذلك.",
        "Your screenshots stay on this device. The app uses the internet only to look for updates, and only when you ask it to.";
}

pub fn of(lang: Lang) -> &'static Strings {
    match lang {
        Lang::Ar => &AR,
        Lang::En => &EN,
    }
}

#[test]
fn every_text_exists_in_both_languages() {
    for (name, ar, en) in PAIRS {
        assert!(!ar.is_empty() && !en.is_empty(), "{name}");
        for hole in ["{k}", "{v}"] {
            assert_eq!(ar.contains(hole), en.contains(hole), "{name}");
        }
        assert!(ar.chars().any(|c| ('\u{600}'..'\u{700}').contains(&c)), "{name} is not Arabic");
    }
}
