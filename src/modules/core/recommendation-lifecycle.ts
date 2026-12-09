export function ownsRecommendationRequest(
  currentProjectId: string | null,
  currentGeneration: number,
  requestProjectId: string,
  requestGeneration: number,
) {
  return (
    currentProjectId === requestProjectId &&
    currentGeneration === requestGeneration
  );
}
