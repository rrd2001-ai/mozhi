// One method per endpoint in docs/api/openapi.yaml. No UI logic here.
// Flutter port: `lib/core/api/mozhi_api.dart` (or the generated Dart client).

import type { HttpClient } from "./http";
import type * as T from "./types";

export class MozhiApi {
  constructor(private readonly http: HttpClient) {}

  // auth
  register(body: {
    email: string;
    password: string;
    display_name: string;
    familiar_language?: T.LanguageCode;
    interface_language?: T.LanguageCode;
    timezone?: string;
    device_label?: string;
  }) {
    return this.http.post<T.AuthResponse>("/api/v1/auth/register", body);
  }
  login(body: { email: string; password: string; device_label?: string }) {
    return this.http.post<T.AuthResponse>("/api/v1/auth/login", body);
  }
  logout(refreshToken: string) {
    return this.http.post<void>("/api/v1/auth/logout", { refresh_token: refreshToken });
  }

  // profile
  me() {
    return this.http.get<T.MeResponse>("/api/v1/me");
  }
  deleteAccount() {
    return this.http.delete<void>("/api/v1/me");
  }

  // languages & paths
  languages() {
    return this.http.get<T.LanguagesResponse>("/api/v1/languages");
  }
  learningPaths() {
    return this.http.get<T.LearningPath[]>("/api/v1/learning-paths");
  }
  createLearningPath(body: T.NewLearningPath) {
    return this.http.post<T.LearningPath>("/api/v1/learning-paths", body);
  }
  updateLearningPath(id: string, body: T.LearningPathUpdate) {
    return this.http.patch<T.LearningPath>(`/api/v1/learning-paths/${id}`, body);
  }
  activateLearningPath(id: string) {
    return this.http.post<T.LearningPath>(`/api/v1/learning-paths/${id}/activate`);
  }
  courseMap(pathId: string) {
    return this.http.get<T.CourseMap>(`/api/v1/learning-paths/${pathId}/course`);
  }

  // lessons
  lesson(lessonId: string, pathId: string) {
    return this.http.get<T.LessonView>(`/api/v1/lessons/${lessonId}?learning_path_id=${pathId}`);
  }
  startLessonSession(pathId: string, lessonId: string) {
    return this.http.post<T.LessonSession>("/api/v1/lesson-sessions", {
      learning_path_id: pathId,
      lesson_id: lessonId,
    });
  }
  completeLessonSession(sessionId: string) {
    return this.http.post<T.LessonCompletion>(`/api/v1/lesson-sessions/${sessionId}/complete`);
  }
  submitAttempt(body: T.SubmitAttempt) {
    return this.http.post<T.AttemptResult>("/api/v1/attempts", body);
  }

  // conversations
  scenarios(pathId: string) {
    return this.http.get<T.ScenarioSummary[]>(`/api/v1/scenarios?learning_path_id=${pathId}`);
  }
  startConversation(body: T.StartConversation) {
    return this.http.post<T.ConversationSession>("/api/v1/conversations", body);
  }
  conversation(id: string) {
    return this.http.get<T.ConversationContext>(`/api/v1/conversations/${id}`);
  }
  submitTurn(id: string, body: T.TurnRequest) {
    return this.http.post<T.TurnResponse>(`/api/v1/conversations/${id}/turns`, body);
  }
  endConversation(id: string) {
    return this.http.post<void>(`/api/v1/conversations/${id}/end`);
  }

  // progress
  progress(pathId: string) {
    return this.http.get<T.ProgressResponse>(`/api/v1/progress?learning_path_id=${pathId}`);
  }
  gamification() {
    return this.http.get<T.XpSummary>("/api/v1/gamification");
  }
}
