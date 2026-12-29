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
        (UiLocale::Urdu, "nav.dashboard") => "ڈیش بورڈ",
        (UiLocale::Arabic, "nav.dashboard") => "لوحة التحكم",
        (UiLocale::Spanish, "nav.dashboard") => "Panel",
        (UiLocale::Turkish, "nav.dashboard") => "Ana Sayfa",
        (UiLocale::French, "nav.dashboard") => "Tableau de bord",
        (_, "nav.dashboard") => "Dashboard",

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

        _ => key,
    }
}
