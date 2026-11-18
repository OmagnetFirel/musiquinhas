/** Theory screen state: the open lesson and the tag filter (kept while navigating). */
class TheoryStore {
  lessonId = $state<string | null>(null);
  tag = $state<string | null>(null);
}

export const theory = new TheoryStore();
