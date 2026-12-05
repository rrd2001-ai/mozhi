// Client-generated ids for idempotent writes (attempts, conversation turns).
// Flutter port: `package:uuid` (v4).
export function newId(): string {
  return crypto.randomUUID();
}
