const formatAverageRating = (average: number | null): string | null =>
  average === null ? null : (Math.round(average * 10) / 10).toFixed(1)

export { formatAverageRating }
