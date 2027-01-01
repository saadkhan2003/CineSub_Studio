use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UiLocale {
    #[default]
    English,
    Urdu,
    Arabic,
    Spanish,
    Turkish,
    French,
}

impl UiLocale {
    pub const ALL: &'static [Self] = &[
        Self::English,
        Self::Urdu,
        Self::Arabic,
        Self::Spanish,
        Self::Turkish,
        Self::French,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Urdu => "اردو (Urdu)",
            Self::Arabic => "العربية (Arabic)",
            Self::Spanish => "Español",
            Self::Turkish => "Türkçe",
            Self::French => "Français",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::English => "EN",
            Self::Urdu => "UR",
            Self::Arabic => "AR",
            Self::Spanish => "ES",
            Self::Turkish => "TR",
            Self::French => "FR",
        }
    }
}

pub fn t(locale: UiLocale, key: &'static str) -> &'static str {
    match (locale, key) {
        // Sidebar group labels
        (UiLocale::Urdu, "grp.workspace") => "ورک اسپیس",
        (UiLocale::Arabic, "grp.workspace") => "مساحة العمل",
        (UiLocale::Spanish, "grp.workspace") => "ESPACIO",
        (UiLocale::Turkish, "grp.workspace") => "ÇALIŞMA ALANI",
        (UiLocale::French, "grp.workspace") => "ESPACE",
        (_, "grp.workspace") => "WORKSPACE",

        (UiLocale::Urdu, "grp.design") => "ڈیزائن اور رینڈر",
        (UiLocale::Arabic, "grp.design") => "التصميم والتصدير",
        (UiLocale::Spanish, "grp.design") => "DISEÑO Y RENDER",
        (UiLocale::Turkish, "grp.design") => "TASARIM & RENDER",
        (UiLocale::French, "grp.design") => "DESIGN & RENDU",
        (_, "grp.design") => "DESIGN & RENDER",

        (UiLocale::Urdu, "grp.tools") => "سب ٹائٹل ٹولز",
        (UiLocale::Arabic, "grp.tools") => "أدوات الترجمة",
        (UiLocale::Spanish, "grp.tools") => "HERRAMIENTAS",
        (UiLocale::Turkish, "grp.tools") => "ALTYAZI ARAÇLARI",
        (UiLocale::French, "grp.tools") => "OUTILS SOUS-TITRES",
        (_, "grp.tools") => "SUBTITLE TOOLS",

        (UiLocale::Urdu, "grp.system") => "سسٹم",
        (UiLocale::Arabic, "grp.system") => "النظام",
        (UiLocale::Spanish, "grp.system") => "SISTEMA",
        (UiLocale::Turkish, "grp.system") => "SİSTEM",
        (UiLocale::French, "grp.system") => "SYSTÈME",
        (_, "grp.system") => "SYSTEM",

        // Navigation items
        (UiLocale::Urdu, "nav.dashboard") => "پروجیکٹس",
        (UiLocale::Arabic, "nav.dashboard") => "المشاريع",
        (UiLocale::Spanish, "nav.dashboard") => "Proyectos",
        (UiLocale::Turkish, "nav.dashboard") => "Projeler",
        (UiLocale::French, "nav.dashboard") => "Projets",
        (_, "nav.dashboard") => "Projects",

        (UiLocale::Urdu, "nav.studio") => "اسٹوڈیو",
        (UiLocale::Arabic, "nav.studio") => "الاستوديو",
        (UiLocale::Spanish, "nav.studio") => "Estudio",
        (UiLocale::Turkish, "nav.studio") => "Stüdyo",
        (UiLocale::French, "nav.studio") => "Studio",
        (_, "nav.studio") => "Studio",

        (UiLocale::Urdu, "nav.batch") => "بیچ قطار",
        (UiLocale::Arabic, "nav.batch") => "قائمة الدفعات",
        (UiLocale::Spanish, "nav.batch") => "Cola por Lotes",
        (UiLocale::Turkish, "nav.batch") => "Toplu Kuyruk",
        (UiLocale::French, "nav.batch") => "File par Lots",
        (_, "nav.batch") => "Batch Queue",

        (UiLocale::Urdu, "nav.assa") => "ASSA ڈیزائنر",
        (UiLocale::Arabic, "nav.assa") => "مصمم ASSA",
        (UiLocale::Spanish, "nav.assa") => "Diseñador ASSA",
        (UiLocale::Turkish, "nav.assa") => "ASSA Tasarımcı",
        (UiLocale::French, "nav.assa") => "Designer ASSA",
        (_, "nav.assa") => "ASSA Designer",

        (UiLocale::Urdu, "nav.logo") => "لوگو اور موزیک",
        (UiLocale::Arabic, "nav.logo") => "الشعار والتمويه",
        (UiLocale::Spanish, "nav.logo") => "Logo y Mosaico",
        (UiLocale::Turkish, "nav.logo") => "Logo & Mozaik",
        (UiLocale::French, "nav.logo") => "Logo & Mosaïque",
        (_, "nav.logo") => "Logo & Mosaic",

        (UiLocale::Urdu, "nav.export") => "ایکسپورٹ اور برن",
        (UiLocale::Arabic, "nav.export") => "التصدير والدمج",
        (UiLocale::Spanish, "nav.export") => "Exportar y Quemar",
        (UiLocale::Turkish, "nav.export") => "Dışa Aktar & Göm",
        (UiLocale::French, "nav.export") => "Export & Gravure",
        (_, "nav.export") => "Export & Burn",

        (UiLocale::Urdu, "nav.sync") => "سنک اور ٹائمنگ",
        (UiLocale::Arabic, "nav.sync") => "المزامنة والتوقيت",
        (UiLocale::Spanish, "nav.sync") => "Sincronización",
        (UiLocale::Turkish, "nav.sync") => "Senkronizasyon",
        (UiLocale::French, "nav.sync") => "Synchro & Timing",
        (_, "nav.sync") => "Sync & Timing",

        (UiLocale::Urdu, "nav.qc") => "ایڈٹ اور QC",
        (UiLocale::Arabic, "nav.qc") => "التحرير والجودة",
        (UiLocale::Spanish, "nav.qc") => "Edición y QC",
        (UiLocale::Turkish, "nav.qc") => "Düzenle & QC",
        (UiLocale::French, "nav.qc") => "Édition & QC",
        (_, "nav.qc") => "Edit & QC",

        (UiLocale::Urdu, "nav.compare") => "موازنہ اور ضم",
        (UiLocale::Arabic, "nav.compare") => "مقارنة ودمج",
        (UiLocale::Spanish, "nav.compare") => "Comparar y Unir",
        (UiLocale::Turkish, "nav.compare") => "Karşılaştır",
        (UiLocale::French, "nav.compare") => "Comparer & Fusionner",
        (_, "nav.compare") => "Compare & Merge",

        (UiLocale::Urdu, "nav.translator") => "AI ترجمہ اور اصلاح",
        (UiLocale::Arabic, "nav.translator") => "ترجمة وإصلاح AI",
        (UiLocale::Spanish, "nav.translator") => "IA Traducir y Corregir",
        (UiLocale::Turkish, "nav.translator") => "AI Çeviri & Düzeltme",
        (UiLocale::French, "nav.translator") => "IA Traduction",
        (_, "nav.translator") => "AI Fix & Translate",

        (UiLocale::Urdu, "nav.glossaries") => "لغات اور کردار",
        (UiLocale::Arabic, "nav.glossaries") => "المعاجم والشخصيات",
        (UiLocale::Spanish, "nav.glossaries") => "Glosarios",
        (UiLocale::Turkish, "nav.glossaries") => "Sözlükler",
        (UiLocale::French, "nav.glossaries") => "Glossaires",
        (_, "nav.glossaries") => "Glossaries",

        (UiLocale::Urdu, "nav.downloads") => "ماڈلز اور سیٹ اپ",
        (UiLocale::Arabic, "nav.downloads") => "التنزيلات والإعداد",
        (UiLocale::Spanish, "nav.downloads") => "Descargas y Setup",
        (UiLocale::Turkish, "nav.downloads") => "İndirmeler & Kurulum",
        (UiLocale::French, "nav.downloads") => "Téléchargements",
        (_, "nav.downloads") => "Downloads & Setup",

        (UiLocale::Urdu, "nav.settings") => "سیٹنگز",
        (UiLocale::Arabic, "nav.settings") => "الإعدادات",
        (UiLocale::Spanish, "nav.settings") => "Ajustes",
        (UiLocale::Turkish, "nav.settings") => "Ayarlar",
        (UiLocale::French, "nav.settings") => "Paramètres",
        (_, "nav.settings") => "Settings",

        // Header actions
        (UiLocale::Urdu, "btn.transcribe") => "ٹرانسکرائب",
        (UiLocale::Arabic, "btn.transcribe") => "تفريغ صوتي",
        (UiLocale::Spanish, "btn.transcribe") => "Transcribir",
        (UiLocale::Turkish, "btn.transcribe") => "Deşifre Et",
        (UiLocale::French, "btn.transcribe") => "Transcrire",
        (_, "btn.transcribe") => "Transcribe",

        (UiLocale::Urdu, "btn.save") => "محفوظ کریں",
        (UiLocale::Arabic, "btn.save") => "حفظ",
        (UiLocale::Spanish, "btn.save") => "Guardar",
        (UiLocale::Turkish, "btn.save") => "Kaydet",
        (UiLocale::French, "btn.save") => "Enregistrer",
        (_, "btn.save") => "Save",

        (UiLocale::Urdu, "btn.save_changes") => "تبدیلیاں محفوظ کریں",
        (UiLocale::Arabic, "btn.save_changes") => "حفظ التغييرات",
        (UiLocale::Spanish, "btn.save_changes") => "Guardar cambios",
        (UiLocale::Turkish, "btn.save_changes") => "Değişiklikleri Kaydet",
        (UiLocale::French, "btn.save_changes") => "Enregistrer",
        (_, "btn.save_changes") => "Save Changes",

        (UiLocale::Urdu, "btn.discard") => "منسوخ کریں",
        (UiLocale::Arabic, "btn.discard") => "تجاهل",
        (UiLocale::Spanish, "btn.discard") => "Descartar",
        (UiLocale::Turkish, "btn.discard") => "Vazgeç",
        (UiLocale::French, "btn.discard") => "Ignorer",
        (_, "btn.discard") => "Discard",

        (UiLocale::Urdu, "btn.cancel") => "منسوخ",
        (UiLocale::Arabic, "btn.cancel") => "إلغاء",
        (UiLocale::Spanish, "btn.cancel") => "Cancelar",
        (UiLocale::Turkish, "btn.cancel") => "İptal",
        (UiLocale::French, "btn.cancel") => "Annuler",
        (_, "btn.cancel") => "Cancel",

        (UiLocale::Urdu, "btn.save_close") => "محفوظ کر کے بند کریں",
        (UiLocale::Arabic, "btn.save_close") => "حفظ وإغلاق",
        (UiLocale::Spanish, "btn.save_close") => "Guardar y cerrar",
        (UiLocale::Turkish, "btn.save_close") => "Kaydet ve Kapat",
        (UiLocale::French, "btn.save_close") => "Enregistrer et quitter",
        (_, "btn.save_close") => "Save & Close",

        (UiLocale::Urdu, "btn.discard_close") => "بغیر محفوظ بند کریں",
        (UiLocale::Arabic, "btn.discard_close") => "تجاهل وإغلاق",
        (UiLocale::Spanish, "btn.discard_close") => "Descartar y cerrar",
        (UiLocale::Turkish, "btn.discard_close") => "Kaydetmeden Kapat",
        (UiLocale::French, "btn.discard_close") => "Quitter sans enregistrer",
        (_, "btn.discard_close") => "Discard & Close",

        (UiLocale::Urdu, "btn.media") => "میڈیا",
        (UiLocale::Arabic, "btn.media") => "وسائط",
        (UiLocale::Spanish, "btn.media") => "Medios",
        (UiLocale::Turkish, "btn.media") => "Medya",
        (UiLocale::French, "btn.media") => "Média",
        (_, "btn.media") => "Media",

        (UiLocale::Urdu, "btn.add_video") => "ویڈیو شامل کریں",
        (UiLocale::Arabic, "btn.add_video") => "إضافة فيديو",
        (UiLocale::Spanish, "btn.add_video") => "Añadir vídeo",
        (UiLocale::Turkish, "btn.add_video") => "Video ekle",
        (UiLocale::French, "btn.add_video") => "Ajouter une vidéo",
        (_, "btn.add_video") => "Add Video",

        (UiLocale::Urdu, "btn.open_folder") => "فولڈر کھولیں",
        (UiLocale::Arabic, "btn.open_folder") => "فتح مجلد",
        (UiLocale::Spanish, "btn.open_folder") => "Abrir carpeta",
        (UiLocale::Turkish, "btn.open_folder") => "Klasör aç",
        (UiLocale::French, "btn.open_folder") => "Ouvrir un dossier",
        (_, "btn.open_folder") => "Open Folder",

        (UiLocale::Urdu, "btn.subs") => "سب ٹائٹلز",
        (UiLocale::Arabic, "btn.subs") => "ترجمات",
        (UiLocale::Spanish, "btn.subs") => "Subtítulos",
        (UiLocale::Turkish, "btn.subs") => "Altyazı",
        (UiLocale::French, "btn.subs") => "Sous-titres",
        (_, "btn.subs") => "Subs",

        (UiLocale::Urdu, "badge.unsaved") => "غیر محفوظ",
        (UiLocale::Arabic, "badge.unsaved") => "غير محفوظ",
        (UiLocale::Spanish, "badge.unsaved") => "Sin guardar",
        (UiLocale::Turkish, "badge.unsaved") => "Kaydedilmedi",
        (UiLocale::French, "badge.unsaved") => "Non enregistré",
        (_, "badge.unsaved") => "Unsaved",

        (UiLocale::Urdu, "dlg.unsaved.title") => "غیر محفوظ تبدیلیاں",
        (UiLocale::Arabic, "dlg.unsaved.title") => "تغييرات غير محفوظة",
        (UiLocale::Spanish, "dlg.unsaved.title") => "Cambios sin guardar",
        (UiLocale::Turkish, "dlg.unsaved.title") => "Kaydedilmemiş Değişiklikler",
        (UiLocale::French, "dlg.unsaved.title") => "Modifications non enregistrées",
        (_, "dlg.unsaved.title") => "Unsaved Changes",

        (UiLocale::Urdu, "status.shortcuts") => "شارٹ کٹس",
        (UiLocale::Arabic, "status.shortcuts") => "الاختصارات",
        (UiLocale::Spanish, "status.shortcuts") => "Atajos",
        (UiLocale::Turkish, "status.shortcuts") => "Kısayollar",
        (UiLocale::French, "status.shortcuts") => "Raccourcis",
        (_, "status.shortcuts") => "Shortcuts",

        (UiLocale::Urdu, "status.tour") => "رہنمائی",
        (UiLocale::Arabic, "status.tour") => "جولة",
        (UiLocale::Spanish, "status.tour") => "Guía",
        (UiLocale::Turkish, "status.tour") => "Tur",
        (UiLocale::French, "status.tour") => "Visite",
        (_, "status.tour") => "Tour",

        (UiLocale::Urdu, "hdr.settings") => "اسٹوڈیو سیٹنگز",
        (UiLocale::Arabic, "hdr.settings") => "إعدادات الاستوديو",
        (UiLocale::Spanish, "hdr.settings") => "Ajustes de Studio",
        (UiLocale::Turkish, "hdr.settings") => "Stüdyo Ayarları",
        (UiLocale::French, "hdr.settings") => "Paramètres du Studio",
        (_, "hdr.settings") => "Studio Settings",

        _ => key,
    }
}

pub fn page_title(locale: UiLocale, page: crate::state::NavPage) -> &'static str {
    use crate::state::NavPage;
    match page {
        NavPage::Dashboard => t(locale, "nav.dashboard"),
        NavPage::Studio => t(locale, "nav.studio"),
        NavPage::BatchQueue => t(locale, "nav.batch"),
        NavPage::AssaDesigner => t(locale, "nav.assa"),
        NavPage::ExportBurn => t(locale, "nav.export"),
        NavPage::SyncTiming => t(locale, "nav.sync"),
        NavPage::EditQc => t(locale, "nav.qc"),
        NavPage::CompareMerge => t(locale, "nav.compare"),
        NavPage::Translator => t(locale, "nav.translator"),
        NavPage::Glossaries => t(locale, "nav.glossaries"),
        NavPage::Downloads => t(locale, "nav.downloads"),
        NavPage::Settings => t(locale, "nav.settings"),
    }
}
