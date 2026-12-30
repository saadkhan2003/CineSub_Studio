mod cache;
mod config;
mod entity_scout;
mod pipeline;
#[cfg(test)]
mod tests;
mod transport;

pub use cache::{
    AiTokenEstimate, TmEntry, TranslationMemory, estimate_ai_job_tokens, estimate_bpe_tokens,
    normalize_urdu_subtitle, split_into_scene_batches,
};
pub use config::{
    GenreTone, ProofreadScope, ProviderPreset, SourceLanguage, TargetLanguage, TranslateConfig,
    detect_agent_protocol, discover_provider_models, is_codex_cli_endpoint,
    resolve_antigravity_binary, resolve_codex_binary, resolve_opencode_binary,
};
pub use entity_scout::{resolve_entities_with_ai, resolve_entities_with_grounding};
pub use pipeline::{
    clean_single_cue_ai_output, fix_single_cue_with_ai, polish_translated_segments,
    polish_translated_segments_with_status, proofread_and_translate_segments,
    proofread_original_segments, proofread_original_segments_with_status, translate_segments,
    translate_segments_cancellable, translate_segments_with_status,
};
