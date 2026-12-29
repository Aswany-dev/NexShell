pub mod adaptive;
pub mod assistant;
pub mod command_db;
pub mod incidents;
pub mod loader;
pub mod missions;
pub mod progress;
pub mod retention;
pub mod schema;
pub mod script_studio;
pub mod skill_tree;
pub mod verifier;

pub use adaptive::{
    build_adaptive_profile, classify_mistake, AdaptiveProfile, AdaptiveRecommendation,
    AdaptiveTier, MistakeRecord, StruggleSpot, MAX_RECENT_MISTAKES,
};
pub use assistant::{
    analyze_input, analyze_with_context, diagnose_error, AnalysisContext, AssistantMode,
    CompletionItem, ContextualHint, ErrorDiagnosis, ErrorMode, HighlightedToken, InputAnalysis,
    LearningResource, TerminalMode, TokenBreakdown,
};
pub use command_db::{
    all_commands, all_commands_ref, find_command, find_command_ref, CommandDoc, FlagDoc,
};
pub use incidents::{
    find_incident, incident_cards, incident_catalog, IncidentScenarioCard, IncidentScenarioDef,
};
pub use loader::LessonCatalog;
pub use missions::{
    daily_mission_catalog, daily_missions_for_date, find_daily_mission, DailyMissionCard,
    DailyMissionCompletion, DailyMissionDef, DailyMissionState, DailyMissionsSnapshot,
};
pub use progress::{
    achievement_catalog, AchievementDef, ChallengeAttempt, CommandStats, LearningRecommendation,
    MasteryTier, ProgressSummary, SkillLevel, UnlockedAchievement, UserProgress, UserTitleInfo,
};
pub use retention::{
    concept_catalog, deserialize_retention_graceful, find_concept, find_concept_by_command,
    find_question, question_bank, ActiveReviewPrompt, ConceptDashboardRow, ConceptDef,
    ConceptMastery, ConceptProgress, ConceptReviewEntry, GlobalReviewRecord, RetentionDashboard,
    RetentionQuestion, RetentionState, ReviewConfidence, ReviewOutcome, ReviewQuestionType,
    DEFAULT_SCHEDULE_DAYS,
};
pub use schema::{
    validate_custom_challenge, AssessmentQuestion, Challenge, ChallengeScenario, CheckRule,
    CommonMistake, CustomChallengeExport, Exercise, LearningTrackIndex, Lesson, LessonExample,
    LessonSummary, LevelIndex, LevelPack, TroubleshootingScenario, TroubleshootingScenarioCard,
    VfsSetupAction, CUSTOM_CHALLENGE_FORMAT_VERSION,
};
pub use script_studio::{
    find_script_studio_exercise, script_studio_cards, script_studio_catalog,
    ScriptStudioExerciseCard, ScriptStudioExerciseDef,
};
pub use skill_tree::{
    evaluate_skill_tree, skill_tree_catalog, SkillActionItem, SkillCommandEvidence, SkillEdge,
    SkillNodeDef, SkillNodeView, SkillStatus, SkillTier, SkillTierSummary, SkillTreeSnapshot,
};
pub use verifier::{
    apply_setup, strip_ansi, verify_checks, verify_checks_with_history, CheckResult,
    VerificationReport,
};
