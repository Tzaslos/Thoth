export type Setting = { key: string; value: string };

export type League = { id: string; name: string; active: boolean };
export type MarketCategory = { id: string; displayName: string; apiCategory: string; collectionType: "exchange" | "stash"; enabled: boolean };
export type AnalyticsItemCandidate = { itemId: string; itemName: string; categoryId: string; primaryValue: number; referenceCurrency: string | null; listingCount: number | null; observedAt: string };
export type AnalyticsCurrencyCandidate = { currencyId: string; currencyName: string; categoryId: string; exchangeRate: number | null; primaryValue: number; referenceCurrency: string; observedAt: string };
export type AnalyticsStatus = "available" | "stale" | "insufficientObservations" | "unavailableSourceData";
export type PricePoint = { observedAt: number; value: number; average7Day: number | null; average30Day: number | null };
export type PriceWindowMetric = { windowDays: number; baselineValue: number | null; absoluteChange: number | null; percentageChange: number | null; baselineObservedAt: number | null; status: AnalyticsStatus };
export type AverageMetric = { value: number | null; observationCount: number; windowDays: number; label: string; status: AnalyticsStatus };
export type VolatilityMetric = { value: number | null; observationCount: number; returnCount: number; windowDays: number; label: string; annualized: boolean; status: AnalyticsStatus };
export type DataQuality = { sourceId: string | null; leagueId: string; categoryId: string | null; latestObservationAt: number | null; observationCount: number; measurementWindowStart: number | null; measurementWindowEnd: number | null; status: AnalyticsStatus };
export type ItemAnalytics = { itemId: string; itemName: string; latestValue: number | null; previousValue: number | null; absoluteChange: number | null; percentageChange: number | null; sevenDay: PriceWindowMetric; thirtyDay: PriceWindowMetric; dailyAverage: AverageMetric; sevenDayAverage: AverageMetric; thirtyDayAverage: AverageMetric; configurableAverage: AverageMetric; volatility: VolatilityMetric; dataQuality: DataQuality; currentListingCount: number | null; referenceCurrency: string | null; history: PricePoint[] };
export type CurrencyAnalytics = { currencyId: string; currencyName: string; latestExchangeRate: number | null; latestPrimaryValue: number | null; latestVolumePrimaryValue: number | null; latestMaxVolumeCurrency: string | null; latestMaxVolumeRate: number | null; absoluteChange: number | null; percentageChange: number | null; sevenDay: PriceWindowMetric; thirtyDay: PriceWindowMetric; rollingAverage: AverageMetric; volatility: VolatilityMetric; dataQuality: DataQuality; history: PricePoint[] };
export type RetentionPreview = { policy: { unit: string; amount: number }; cutoffAt: number | null; priceSnapshotsToDelete: number; currencySnapshotsToDelete: number; totalSnapshotsToDelete: number; lastCleanupAt: string | null; lastCleanupMessage: string | null };
export type RetentionResult = { deletedPriceSnapshots: number; deletedCurrencySnapshots: number; totalDeleted: number; cutoffAt: number; completedAt: string };

export type CollectionStatus = {
  source: {
    sourceId: string;
    name: string;
    enabled: boolean;
    healthStatus: string;
    lastSuccessfulCollection: string | null;
    lastAttemptedCollection: string | null;
    healthMessage: string | null;
  };
  jobs: Array<{
    jobId: number;
    leagueId: string | null;
    startedAt: string;
    completedAt: string | null;
    status: string;
    recordsRetrieved: number;
    recordsStored: number;
    failureInformation: string | null;
  }>;
  recentLogs: Array<{
    logId: number;
    loggedAt: string;
    categoryId: string | null;
    eventType: string;
    status: string;
    diagnosticMessage: string | null;
  }>;
};
