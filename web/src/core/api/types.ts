// Friendly aliases over the generated OpenAPI types (schema.d.ts).
// Regenerate with `npm run gen:api` whenever docs/api/openapi.yaml changes.
// Flutter: the same names come from openapi-generator's Dart models.

import type { components } from "./schema";

type S = components["schemas"];

export type LanguageCode = S["LanguageCode"];
export type Band = S["Band"];
export type Skill = S["Skill"];
export type Direction = S["Direction"];
export type User = S["User"];
export type TokenPair = S["TokenPair"];
export type AuthResponse = S["AuthResponse"];
export type Preferences = S["Preferences"];
export type MeResponse = S["MeResponse"];
export type Language = S["Language"];
export type DirectionInfo = S["DirectionInfo"];
export type LanguagesResponse = S["LanguagesResponse"];
export type LearningPath = S["LearningPath"];
export type NewLearningPath = S["NewLearningPath"];
export type LearningPathUpdate = S["LearningPathUpdate"];
export type CourseMap = S["CourseMap"];
export type LessonNode = S["LessonNode"];
export type LessonView = S["LessonView"];
export type ExerciseView = S["ExerciseView"];
export type ExerciseKind = S["ExerciseKind"];
export type LessonSession = S["LessonSession"];
export type LessonCompletion = S["LessonCompletion"];
export type DayStatus = S["DayStatus"];
export type SubmitAttempt = S["SubmitAttempt"];
export type AttemptResult = S["AttemptResult"];
export type ConversationMode = S["ConversationMode"];
export type StartConversation = S["StartConversation"];
export type ConversationSession = S["ConversationSession"];
export type ScenarioSummary = S["ScenarioSummary"];
export type LearnerContext = S["LearnerContext"];
export type Scenario = S["Scenario"];
export type MessageView = S["MessageView"];
export type ConversationContext = S["ConversationContext"];
export type Correction = S["Correction"];
export type TutorTurn = S["TutorTurn"];
export type TurnScores = S["TurnScores"];
export type EngineInfo = S["EngineInfo"];
export type TurnRequest = S["TurnRequest"];
export type TurnResponse = S["TurnResponse"];
export type SkillMastery = S["SkillMastery"];
export type Recommendation = S["Recommendation"];
export type XpSummary = S["XpSummary"];
export type ProgressResponse = S["ProgressResponse"];
export type ApiErrorBody = S["Error"];
export type ErrorCode = ApiErrorBody["error"]["code"];
