pub mod assistant;
pub mod command_db;
pub mod loader;
pub mod progress;
pub mod schema;
pub mod verifier;

pub use assistant::{
    analyze_input, analyze_with_context, diagnose_error, AnalysisContext, AssistantMode,
    CompletionItem, ContextualHint, ErrorDiagnosis, ErrorMode, HighlightedToken, InputAnalysis,
    LearningResource, TerminalMode, TokenBreakdown,
};
pub use command_db::{
    all_commands, all_commands_ref, find_command, find_command_ref, CommandDoc, FlagDoc,
};
pub use loader::LessonCatalog;
pub use progress::{
    achievement_catalog, AchievementDef, ChallengeAttempt, CommandStats, LearningRecommendation,
    MasteryTier, ProgressSummary, SkillLevel, UnlockedAchievement, UserProgress,
};
pub use schema::{
    AssessmentQuestion, Challenge, ChallengeScenario, CheckRule, CommonMistake, Exercise,
    LearningTrackIndex, Lesson, LessonExample, LessonSummary, LevelIndex, LevelPack,
    VfsSetupAction,
};
pub use verifier::{apply_setup, strip_ansi, verify_checks, CheckResult, VerificationReport};
