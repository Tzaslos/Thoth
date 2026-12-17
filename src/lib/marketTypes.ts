export type Setting = { key: string; value: string };

export type League = {
  id: string;
  name: string;
  active: boolean;
};

export type MarketCategory = {
  id: string;
  displayName: string;
  apiCategory: string;
  collectionType: "exchange" | "stash";
  enabled: boolean;
};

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
