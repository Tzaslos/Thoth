use serde::Serialize;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    conversion::{ConversionService, ItemValuation},
    db::Database,
    error::AppError,
    market_explorer::MarketItemAttributes,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Watchlist {
    pub watchlist_id: String,
    pub name: String,
    pub description: Option<String>,
    pub preferred_currency_id: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub tracked_items: i64,
    pub active_alerts: i64,
    pub unacknowledged_alerts: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchlistEntry {
    pub entry_id: String,
    pub watchlist_id: String,
    pub item_id: String,
    pub item_name: String,
    pub league_id: String,
    pub category_id: String,
    pub notes: Option<String>,
    pub target_price: Option<f64>,
    pub target_currency_id: Option<String>,
    pub target_percentage: Option<f64>,
    pub added_at: i64,
    pub removed_at: Option<i64>,
    pub enabled: bool,
    pub valuation: Option<ItemValuation>,
    pub attributes: Option<MarketItemAttributes>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedItemMatch {
    pub watchlist_id: String,
    pub watchlist_name: String,
    pub entry_id: String,
    pub item_id: String,
    pub item_name: String,
    pub base_type: Option<String>,
    pub league_id: String,
    pub category_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertEvent {
    pub event_id: String,
    pub rule_id: Option<String>,
    pub entry_id: Option<String>,
    pub watchlist_id: Option<String>,
    pub item_id: String,
    pub league_id: String,
    pub category_id: String,
    pub source_observed_at: i64,
    pub original_value: f64,
    pub reference_currency: Option<String>,
    pub converted_value: Option<f64>,
    pub display_currency_id: Option<String>,
    pub threshold_value: f64,
    pub percentage_change: Option<f64>,
    pub previous_value: Option<f64>,
    pub triggered_at: String,
    pub acknowledged_at: Option<String>,
    pub rule_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertRule {
    pub rule_id: String,
    pub entry_id: String,
    pub watchlist_id: String,
    pub item_id: String,
    pub rule_type: String,
    pub threshold_value: f64,
    pub threshold_currency_id: Option<String>,
    pub comparison_window_days: Option<i64>,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
    pub last_evaluated_at: Option<i64>,
    pub last_triggered_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioSummary {
    pub watchlist_id: String,
    pub display_currency_id: Option<String>,
    pub tracked_items: usize,
    pub valued_items: usize,
    pub stale_items: usize,
    pub unavailable_items: usize,
    pub estimated_total: Option<f64>,
    pub latest_observation_at: Option<i64>,
    pub coverage_percent: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioHistoryPoint {
    pub observed_at: i64,
    pub estimated_total: Option<f64>,
    pub valued_items: usize,
    pub unavailable_items: usize,
    pub display_currency_id: String,
}

#[derive(Clone)]
pub struct WatchlistService {
    database: Database,
    conversion: ConversionService,
}

impl WatchlistService {
    pub fn new(database: Database) -> Self {
        Self {
            conversion: ConversionService::new(database.clone()),
            database,
        }
    }

    pub async fn list(&self, include_archived: bool) -> Result<Vec<Watchlist>, AppError> {
        let rows = sqlx::query("SELECT w.watchlist_id,w.name,w.description,w.preferred_currency_id,w.notes,w.created_at,w.updated_at,w.archived_at,(SELECT count(*) FROM watchlist_entries e WHERE e.watchlist_id=w.watchlist_id AND e.removed_at IS NULL) tracked_items,(SELECT count(*) FROM watchlist_alert_rules r JOIN watchlist_entries e ON e.entry_id=r.entry_id WHERE e.watchlist_id=w.watchlist_id AND e.removed_at IS NULL AND r.enabled=1) active_alerts,(SELECT count(*) FROM watchlist_alert_events a WHERE a.watchlist_id=w.watchlist_id AND a.acknowledged_at IS NULL) unacknowledged_alerts FROM watchlists w WHERE w.deleted_at IS NULL AND (?=1 OR w.archived_at IS NULL) ORDER BY w.archived_at,w.name")
            .bind(include_archived).fetch_all(&self.database.pool).await?;
        rows.iter()
            .map(|r| {
                Ok(Watchlist {
                    watchlist_id: r.try_get("watchlist_id")?,
                    name: r.try_get("name")?,
                    description: r.try_get("description")?,
                    preferred_currency_id: r.try_get("preferred_currency_id")?,
                    notes: r.try_get("notes")?,
                    created_at: r.try_get("created_at")?,
                    updated_at: r.try_get("updated_at")?,
                    archived_at: r.try_get("archived_at")?,
                    tracked_items: r.try_get("tracked_items")?,
                    active_alerts: r.try_get("active_alerts")?,
                    unacknowledged_alerts: r.try_get("unacknowledged_alerts")?,
                })
            })
            .collect()
    }

    pub async fn find_tracked_items(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<TrackedItemMatch>, AppError> {
        let query = query.trim();
        if query.is_empty() || query.len() > 200 {
            return Err(AppError::InvalidSetting(
                "item search must contain 1 to 200 characters".into(),
            ));
        }
        let rows = sqlx::query("SELECT w.watchlist_id,w.name AS watchlist_name,e.entry_id,e.item_id,i.item_name,i.base_type,e.league_id,e.category_id FROM watchlist_entries e JOIN watchlists w ON w.watchlist_id=e.watchlist_id JOIN market_items i ON i.item_id=e.item_id WHERE w.deleted_at IS NULL AND w.archived_at IS NULL AND e.removed_at IS NULL AND (instr(lower(i.item_name),lower(?))>0 OR instr(lower(COALESCE(i.base_type,'')),lower(?))>0 OR instr(lower(e.item_id),lower(?))>0) ORDER BY w.name,i.item_name,e.league_id,e.category_id LIMIT ?")
            .bind(query)
            .bind(query)
            .bind(query)
            .bind(i64::from(limit.clamp(1, 100)))
            .fetch_all(&self.database.pool)
            .await?;
        let mut matches = Vec::with_capacity(rows.len());
        for row in rows {
            let item_id: String = row.try_get("item_id")?;
            matches.push(TrackedItemMatch {
                watchlist_id: row.try_get("watchlist_id")?,
                watchlist_name: row.try_get("watchlist_name")?,
                entry_id: row.try_get("entry_id")?,
                item_id,
                item_name: row.try_get("item_name")?,
                base_type: row.try_get("base_type")?,
                league_id: row.try_get("league_id")?,
                category_id: row.try_get("category_id")?,
            });
        }
        Ok(matches)
    }

    pub async fn entries(
        &self,
        watchlist_id: &str,
        league_id: Option<&str>,
        currency: Option<&str>,
        include_removed: bool,
    ) -> Result<Vec<WatchlistEntry>, AppError> {
        let rows=sqlx::query("SELECT e.entry_id,e.watchlist_id,e.item_id,i.item_name,e.league_id,e.category_id,e.notes,e.target_price,e.target_currency_id,e.target_percentage,e.added_at,e.removed_at,e.enabled FROM watchlist_entries e JOIN market_items i ON i.item_id=e.item_id WHERE e.watchlist_id=? AND (?=1 OR e.removed_at IS NULL) AND (? IS NULL OR e.league_id=?) ORDER BY e.removed_at,e.added_at DESC,i.item_name")
            .bind(watchlist_id).bind(include_removed).bind(league_id).bind(league_id).fetch_all(&self.database.pool).await?;
        let mut output = Vec::with_capacity(rows.len());
        for r in rows {
            let item_id: String = r.try_get("item_id")?;
            let league: String = r.try_get("league_id")?;
            let category: String = r.try_get("category_id")?;
            let valuation = self
                .conversion
                .current_valuation(&item_id, &league, &category, currency)
                .await?;
            let attributes =
                crate::market_explorer::MarketExplorerService::new(self.database.clone())
                    .attributes(&item_id, &league, &category)
                    .await?;
            output.push(WatchlistEntry {
                entry_id: r.try_get("entry_id")?,
                watchlist_id: r.try_get("watchlist_id")?,
                item_id,
                item_name: r.try_get("item_name")?,
                league_id: league,
                category_id: category,
                notes: r.try_get("notes")?,
                target_price: r.try_get("target_price")?,
                target_currency_id: r.try_get("target_currency_id")?,
                target_percentage: r.try_get("target_percentage")?,
                added_at: r.try_get("added_at")?,
                removed_at: r.try_get("removed_at")?,
                enabled: r.try_get("enabled")?,
                valuation,
                attributes,
            });
        }
        Ok(output)
    }

    pub async fn current_analytics(
        &self,
        watchlist_id: &str,
        league_id: Option<&str>,
        currency: Option<&str>,
    ) -> Result<PortfolioSummary, AppError> {
        let entries = self
            .entries(watchlist_id, league_id, currency, false)
            .await?;
        let mut total = 0.0;
        let (mut valued, mut stale, mut unavailable) = (0usize, 0usize, 0usize);
        let mut latest = None;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        for entry in &entries {
            let Some(item) = entry.valuation.as_ref() else {
                unavailable += 1;
                continue;
            };
            latest =
                Some(latest.map_or(item.item_observed_at, |t: i64| t.max(item.item_observed_at)));
            if let Some(target) = currency {
                let Some(c) = item.conversion.as_ref() else {
                    unavailable += 1;
                    continue;
                };
                match c.quality_status {
                    crate::conversion::ConversionQuality::Available => {
                        if let Some(value) = c.converted_value {
                            total += value;
                            valued += 1
                        } else {
                            unavailable += 1
                        }
                    }
                    crate::conversion::ConversionQuality::StaleItemData
                    | crate::conversion::ConversionQuality::StaleExchangeRate => stale += 1,
                    _ => unavailable += 1,
                };
                let _ = target;
            } else if item.item_observed_at < now - 86400 {
                stale += 1
            } else if item.original_reference_currency.is_some() && item.original_value.is_finite()
            {
                valued += 1
            } else {
                unavailable += 1
            }
        }
        let count = entries.len();
        Ok(PortfolioSummary {
            watchlist_id: watchlist_id.into(),
            display_currency_id: currency.map(str::to_owned),
            tracked_items: count,
            valued_items: valued,
            stale_items: stale,
            unavailable_items: unavailable,
            estimated_total: (valued > 0 && currency.is_some()).then_some(total),
            latest_observation_at: latest,
            coverage_percent: if count == 0 {
                0.0
            } else {
                valued as f64 * 100.0 / count as f64
            },
        })
    }

    pub async fn historical_analytics(
        &self,
        watchlist_id: &str,
        league_id: &str,
        currency: &str,
        from: i64,
        to: i64,
        membership_mode: &str,
    ) -> Result<Vec<PortfolioHistoryPoint>, AppError> {
        if from < 0
            || to < from
            || to - from > 366 * 86400
            || !matches!(
                membership_mode,
                "currentMembership" | "historicalMembership"
            )
        {
            return Err(AppError::InvalidSetting("historical portfolio range must be at most 366 days and use a supported membership mode".into()));
        }
        let rows=sqlx::query("SELECT e.entry_id,e.item_id,e.category_id,e.added_at,e.removed_at FROM watchlist_entries e JOIN watchlists w ON w.watchlist_id=e.watchlist_id WHERE e.watchlist_id=? AND e.league_id=? AND w.deleted_at IS NULL AND (?='historicalMembership' OR e.removed_at IS NULL)").bind(watchlist_id).bind(league_id).bind(membership_mode).fetch_all(&self.database.pool).await?;
        let mut samples = std::collections::BTreeMap::<
            i64,
            std::collections::HashMap<String, crate::conversion::HistoricalValuation>,
        >::new();
        for row in rows {
            let item_id: String = row.try_get("item_id")?;
            let category: String = row.try_get("category_id")?;
            let added: i64 = row.try_get("added_at")?;
            let removed: Option<i64> = row.try_get("removed_at")?;
            let history = self
                .conversion
                .historical_valuations(
                    &item_id,
                    league_id,
                    &category,
                    currency,
                    Some(from),
                    Some(to),
                    500,
                    0,
                )
                .await?;
            for point in history {
                if membership_mode == "historicalMembership"
                    && (point.item_observed_at < added
                        || removed.is_some_and(|r| point.item_observed_at >= r))
                {
                    continue;
                }
                let row = samples.entry(point.item_observed_at).or_default();
                row.entry(point.item_id.clone())
                    .and_modify(|old| {
                        let old_valid = old.conversion.as_ref().is_some_and(|c| {
                            c.quality_status == crate::conversion::ConversionQuality::Available
                                && c.converted_value.is_some()
                        });
                        let new_valid = point.conversion.as_ref().is_some_and(|c| {
                            c.quality_status == crate::conversion::ConversionQuality::Available
                                && c.converted_value.is_some()
                        });
                        if new_valid && !old_valid {
                            *old = point.clone();
                        }
                    })
                    .or_insert(point);
            }
        }
        let mut output = Vec::new();
        for (time, items) in samples {
            let mut total = 0.0;
            let mut valued = 0usize;
            let mut unavailable = 0usize;
            for point in items.values() {
                if let Some(conversion) = point.conversion.as_ref() {
                    if conversion.quality_status == crate::conversion::ConversionQuality::Available
                    {
                        if let Some(value) = conversion.converted_value.filter(|v| v.is_finite()) {
                            total += value;
                            valued += 1;
                            continue;
                        }
                    }
                }
                unavailable += 1;
            }
            output.push(PortfolioHistoryPoint {
                observed_at: time,
                estimated_total: (valued > 0).then_some(total),
                valued_items: valued,
                unavailable_items: unavailable,
                display_currency_id: currency.into(),
            });
        }
        Ok(output)
    }

    pub async fn create(
        &self,
        name: &str,
        description: Option<&str>,
        currency: Option<&str>,
        notes: Option<&str>,
        client: Option<&str>,
        transport: &str,
    ) -> Result<String, AppError> {
        let id = Uuid::new_v4().to_string();
        let result=async { validate_name(name)?; sqlx::query("INSERT INTO watchlists(watchlist_id,name,description,preferred_currency_id,notes) VALUES(?,?,?,?,?)").bind(&id).bind(name.trim()).bind(description).bind(currency).bind(notes).execute(&self.database.pool).await?; Ok::<_,AppError>(()) }.await;
        self.audit(
            client,
            transport,
            "watchlist.create",
            Some(&id),
            None,
            None,
            None,
            result.as_ref().err().map(|e| e.to_string()),
        )
        .await?;
        result?;
        Ok(id)
    }

    pub async fn update(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
        currency: Option<&str>,
        notes: Option<&str>,
        archive: Option<bool>,
        delete: bool,
        client: Option<&str>,
        transport: &str,
    ) -> Result<(), AppError> {
        let result=async { if name.is_some_and(|n|validate_name(n).is_err()){return Err(AppError::InvalidSetting("watchlist name must contain 1 to 120 characters".into()));} let exists=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM watchlists WHERE watchlist_id=? AND deleted_at IS NULL").bind(id).fetch_one(&self.database.pool).await?; if exists==0{return Err(AppError::InvalidSetting("unknown watchlist".into()));}
            if delete {sqlx::query("UPDATE watchlists SET deleted_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE watchlist_id=?").bind(id).execute(&self.database.pool).await?;}
            else {sqlx::query("UPDATE watchlists SET name=COALESCE(?,name),description=COALESCE(?,description),preferred_currency_id=COALESCE(?,preferred_currency_id),notes=COALESCE(?,notes),archived_at=CASE WHEN ? IS NULL THEN archived_at WHEN ?=1 THEN COALESCE(archived_at,strftime('%Y-%m-%dT%H:%M:%fZ','now')) ELSE NULL END,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE watchlist_id=?").bind(name.map(str::trim)).bind(description).bind(currency).bind(notes).bind(archive).bind(archive).bind(id).execute(&self.database.pool).await?;}
            Ok::<_,AppError>(()) }.await;
        self.audit(
            client,
            transport,
            if delete {
                "watchlist.delete"
            } else {
                "watchlist.update"
            },
            Some(id),
            None,
            None,
            None,
            result.as_ref().err().map(|e| e.to_string()),
        )
        .await?;
        result
    }

    pub async fn add_entry(
        &self,
        watchlist_id: &str,
        item_id: &str,
        league_id: &str,
        category_id: &str,
        notes: Option<&str>,
        target_price: Option<f64>,
        target_currency: Option<&str>,
        target_percentage: Option<f64>,
        client: Option<&str>,
        transport: &str,
    ) -> Result<String, AppError> {
        let id = Uuid::new_v4().to_string();
        let result=async { if target_price.is_some_and(|x|!x.is_finite()||x<0.0)||target_percentage.is_some_and(|x|!x.is_finite()||x<0.0){return Err(AppError::InvalidSetting("target values must be finite and non-negative".into()));} if target_price.is_some()!=target_currency.is_some(){return Err(AppError::InvalidSetting("target price requires an explicit target currency".into()));}
            let row=sqlx::query("SELECT w.archived_at,w.deleted_at FROM watchlists w WHERE w.watchlist_id=?").bind(watchlist_id).fetch_optional(&self.database.pool).await?.ok_or_else(||AppError::InvalidSetting("unknown watchlist".into()))?; let archived:Option<String>=row.try_get("archived_at")?; let deleted:Option<String>=row.try_get("deleted_at")?; if archived.is_some()||deleted.is_some(){return Err(AppError::InvalidSetting("restore an archived watchlist before adding items".into()));}
            sqlx::query("INSERT INTO watchlist_entries(entry_id,watchlist_id,item_id,league_id,category_id,notes,target_price,target_currency_id,target_percentage) VALUES(?,?,?,?,?,?,?,?,?)").bind(&id).bind(watchlist_id).bind(item_id).bind(league_id).bind(category_id).bind(notes).bind(target_price).bind(target_currency).bind(target_percentage).execute(&self.database.pool).await?; Ok::<_,AppError>(()) }.await;
        self.audit(
            client,
            transport,
            "entry.add",
            Some(watchlist_id),
            Some(&id),
            Some(item_id),
            Some(league_id),
            result.as_ref().err().map(|e| e.to_string()),
        )
        .await?;
        result?;
        Ok(id)
    }

    pub async fn edit_entry(
        &self,
        id: &str,
        notes: Option<&str>,
        target_price: Option<Option<f64>>,
        target_currency: Option<Option<&str>>,
        enabled: Option<bool>,
        remove: bool,
        client: Option<&str>,
        transport: &str,
    ) -> Result<(), AppError> {
        let result=async {
            if target_price.flatten().is_some_and(|x|!x.is_finite()||x<0.0){return Err(AppError::InvalidSetting("target price must be finite and non-negative".into()));}
            let row=sqlx::query("SELECT target_price,target_currency_id FROM watchlist_entries WHERE entry_id=? AND removed_at IS NULL").bind(id).fetch_optional(&self.database.pool).await?.ok_or_else(||AppError::InvalidSetting("unknown active watchlist entry".into()))?;
            if remove {sqlx::query("UPDATE watchlist_entries SET removed_at=unixepoch(),enabled=0 WHERE entry_id=? AND removed_at IS NULL").bind(id).execute(&self.database.pool).await?;}
            else {
                let existing_price:Option<f64>=row.try_get("target_price")?;let existing_currency:Option<String>=row.try_get("target_currency_id")?;
                let next_price=target_price.flatten().or(existing_price);let next_currency=target_currency.flatten().map(str::to_owned).or(existing_currency);
                if next_price.is_some()!=next_currency.is_some(){return Err(AppError::InvalidSetting("target price requires an explicit target currency".into()));}
                sqlx::query("UPDATE watchlist_entries SET notes=COALESCE(?,notes),target_price=COALESCE(?,target_price),target_currency_id=COALESCE(?,target_currency_id),enabled=COALESCE(?,enabled) WHERE entry_id=? AND removed_at IS NULL").bind(notes).bind(target_price.flatten()).bind(target_currency.flatten()).bind(enabled).bind(id).execute(&self.database.pool).await?;
            } Ok::<_,AppError>(()) }.await;
        self.audit(
            client,
            transport,
            if remove {
                "entry.remove"
            } else {
                "entry.update"
            },
            None,
            Some(id),
            None,
            None,
            result.as_ref().err().map(|e| e.to_string()),
        )
        .await?;
        result
    }

    pub async fn transfer_entry(
        &self,
        entry_id: &str,
        target_watchlist_id: &str,
        copy: bool,
        client: Option<&str>,
        transport: &str,
    ) -> Result<String, AppError> {
        let result=async {let mut tx=self.database.pool.begin().await?;let row=sqlx::query("SELECT e.item_id,e.league_id,e.category_id,e.notes,e.target_price,e.target_currency_id,e.target_percentage,w.archived_at,w.deleted_at FROM watchlist_entries e JOIN watchlists w ON w.watchlist_id=e.watchlist_id WHERE e.entry_id=? AND e.removed_at IS NULL").bind(entry_id).fetch_optional(&mut *tx).await?.ok_or_else(||AppError::InvalidSetting("unknown active watchlist entry".into()))?;
            let item:String=row.try_get("item_id")?;let league:String=row.try_get("league_id")?;let category:String=row.try_get("category_id")?;let notes:Option<String>=row.try_get("notes")?;let target:Option<f64>=row.try_get("target_price")?;let currency:Option<String>=row.try_get("target_currency_id")?;let percentage:Option<f64>=row.try_get("target_percentage")?;
            let destination=sqlx::query("SELECT archived_at,deleted_at FROM watchlists WHERE watchlist_id=?").bind(target_watchlist_id).fetch_optional(&mut *tx).await?.ok_or_else(||AppError::InvalidSetting("unknown destination watchlist".into()))?;let archived:Option<String>=destination.try_get("archived_at")?;let deleted:Option<String>=destination.try_get("deleted_at")?;if archived.is_some()||deleted.is_some(){return Err(AppError::InvalidSetting("restore the destination watchlist before transferring items".into()));}
            let new_id=Uuid::new_v4().to_string();sqlx::query("INSERT INTO watchlist_entries(entry_id,watchlist_id,item_id,league_id,category_id,notes,target_price,target_currency_id,target_percentage) VALUES(?,?,?,?,?,?,?,?,?)").bind(&new_id).bind(target_watchlist_id).bind(item).bind(league).bind(category).bind(notes).bind(target).bind(currency).bind(percentage).execute(&mut *tx).await?;
            if !copy{sqlx::query("UPDATE watchlist_entries SET removed_at=unixepoch(),enabled=0 WHERE entry_id=?").bind(entry_id).execute(&mut *tx).await?;}tx.commit().await?;Ok::<_,AppError>(new_id)}.await;
        self.audit(
            client,
            transport,
            if copy { "entry.copy" } else { "entry.move" },
            Some(target_watchlist_id),
            Some(entry_id),
            None,
            None,
            result.as_ref().err().map(|e| e.to_string()),
        )
        .await?;
        result
    }

    pub async fn alert_events(
        &self,
        watchlist_id: Option<&str>,
        unacknowledged_only: bool,
        limit: u32,
    ) -> Result<Vec<AlertEvent>, AppError> {
        let rows=sqlx::query("SELECT a.*,COALESCE(r.rule_type,a.event_rule_type) rule_type FROM watchlist_alert_events a LEFT JOIN watchlist_alert_rules r ON r.rule_id=a.rule_id WHERE (? IS NULL OR a.watchlist_id=?) AND (?=0 OR a.acknowledged_at IS NULL) ORDER BY a.source_observed_at DESC LIMIT ?").bind(watchlist_id).bind(watchlist_id).bind(unacknowledged_only).bind(limit.clamp(1,500)).fetch_all(&self.database.pool).await?;
        rows.iter()
            .map(|r| {
                Ok(AlertEvent {
                    event_id: r.try_get("event_id")?,
                    rule_id: r.try_get("rule_id")?,
                    entry_id: r.try_get("entry_id")?,
                    watchlist_id: r.try_get("watchlist_id")?,
                    item_id: r.try_get("item_id")?,
                    league_id: r.try_get("league_id")?,
                    category_id: r.try_get("category_id")?,
                    source_observed_at: r.try_get("source_observed_at")?,
                    original_value: r.try_get("original_value")?,
                    reference_currency: r.try_get("reference_currency")?,
                    converted_value: r.try_get("converted_value")?,
                    display_currency_id: r.try_get("display_currency_id")?,
                    threshold_value: r.try_get("threshold_value")?,
                    percentage_change: r.try_get("percentage_change")?,
                    previous_value: r.try_get("previous_value")?,
                    triggered_at: r.try_get("triggered_at")?,
                    acknowledged_at: r.try_get("acknowledged_at")?,
                    rule_type: r.try_get("rule_type")?,
                })
            })
            .collect()
    }

    pub async fn alert_rules(
        &self,
        watchlist_id: Option<&str>,
    ) -> Result<Vec<AlertRule>, AppError> {
        let rows=sqlx::query("SELECT r.rule_id,r.entry_id,e.watchlist_id,e.item_id,r.rule_type,r.threshold_value,r.threshold_currency_id,r.comparison_window_days,r.enabled,r.created_at,r.updated_at,r.last_evaluated_at,r.last_triggered_at FROM watchlist_alert_rules r JOIN watchlist_entries e ON e.entry_id=r.entry_id WHERE (? IS NULL OR e.watchlist_id=?) ORDER BY r.created_at DESC").bind(watchlist_id).bind(watchlist_id).fetch_all(&self.database.pool).await?;
        rows.iter()
            .map(|r| {
                Ok(AlertRule {
                    rule_id: r.try_get("rule_id")?,
                    entry_id: r.try_get("entry_id")?,
                    watchlist_id: r.try_get("watchlist_id")?,
                    item_id: r.try_get("item_id")?,
                    rule_type: r.try_get("rule_type")?,
                    threshold_value: r.try_get("threshold_value")?,
                    threshold_currency_id: r.try_get("threshold_currency_id")?,
                    comparison_window_days: r.try_get("comparison_window_days")?,
                    enabled: r.try_get("enabled")?,
                    created_at: r.try_get("created_at")?,
                    updated_at: r.try_get("updated_at")?,
                    last_evaluated_at: r.try_get("last_evaluated_at")?,
                    last_triggered_at: r.try_get("last_triggered_at")?,
                })
            })
            .collect()
    }

    pub async fn acknowledge(
        &self,
        event_ids: &[String],
        client: Option<&str>,
        transport: &str,
    ) -> Result<(), AppError> {
        let mut tx = self.database.pool.begin().await?;
        let mut audit_rows = Vec::new();
        for id in event_ids {
            let row=sqlx::query("SELECT watchlist_id,entry_id,item_id,league_id FROM watchlist_alert_events WHERE event_id=?").bind(id).fetch_optional(&mut *tx).await?;
            if let Some(row) = row {
                audit_rows.push((
                    row.try_get::<Option<String>, _>("watchlist_id")?,
                    row.try_get::<Option<String>, _>("entry_id")?,
                    row.try_get::<String, _>("item_id")?,
                    row.try_get::<String, _>("league_id")?,
                ));
            }
            sqlx::query("UPDATE watchlist_alert_events SET acknowledged_at=COALESCE(acknowledged_at,strftime('%Y-%m-%dT%H:%M:%fZ','now')) WHERE event_id=?").bind(id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        if audit_rows.is_empty() {
            return self
                .audit(
                    client,
                    transport,
                    "alert.acknowledge",
                    None,
                    None,
                    None,
                    None,
                    Some("Invalid setting: no matching alert events".into()),
                )
                .await;
        }
        for (watchlist, entry, item, league) in audit_rows {
            self.audit(
                client,
                transport,
                "alert.acknowledge",
                watchlist.as_deref(),
                entry.as_deref(),
                Some(&item),
                Some(&league),
                None,
            )
            .await?;
        }
        Ok(())
    }

    pub async fn create_rule(
        &self,
        entry_id: &str,
        rule_type: &str,
        threshold: f64,
        currency: Option<&str>,
        days: Option<u32>,
        client: Option<&str>,
        transport: &str,
    ) -> Result<String, AppError> {
        let id = Uuid::new_v4().to_string();
        let result = async {
            if !threshold.is_finite()
                || threshold < 0.0
                || !matches!(rule_type, "priceAbove" | "priceBelow" | "percentageIncrease" | "percentageDecrease" | "targetReached")
            {
                return Err(AppError::InvalidSetting("invalid alert type or threshold".into()));
            }
            if matches!(rule_type, "priceAbove" | "priceBelow" | "targetReached")
                && currency.is_none_or(str::is_empty)
            {
                return Err(AppError::InvalidSetting("price alerts require an explicit threshold currency".into()));
            }
            if matches!(rule_type, "percentageIncrease" | "percentageDecrease")
                && days.is_none_or(|d| d == 0 || d > 365)
            {
                return Err(AppError::InvalidSetting("percentage alerts require a comparison window from 1 to 365 days".into()));
            }
            let eligible=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM watchlist_entries e JOIN watchlists w ON w.watchlist_id=e.watchlist_id WHERE e.entry_id=? AND e.removed_at IS NULL AND e.enabled=1 AND w.archived_at IS NULL AND w.deleted_at IS NULL").bind(entry_id).fetch_one(&self.database.pool).await?;
            if eligible==0{return Err(AppError::InvalidSetting("alert rule requires an enabled item in an active watchlist".into()));}
            sqlx::query("INSERT INTO watchlist_alert_rules(rule_id,entry_id,rule_type,threshold_value,threshold_currency_id,comparison_window_days) VALUES(?,?,?,?,?,?)")
                .bind(&id).bind(entry_id).bind(rule_type).bind(threshold).bind(currency).bind(days.map(i64::from))
                .execute(&self.database.pool).await?;
            Ok::<_, AppError>(())
        }.await;
        let watchlist = sqlx::query_scalar::<_, String>(
            "SELECT watchlist_id FROM watchlist_entries WHERE entry_id=?",
        )
        .bind(entry_id)
        .fetch_optional(&self.database.pool)
        .await?;
        self.audit(
            client,
            transport,
            "alert_rule.create",
            watchlist.as_deref(),
            Some(entry_id),
            None,
            None,
            result.as_ref().err().map(|e| e.to_string()),
        )
        .await?;
        result?;
        Ok(id)
    }

    pub async fn update_rule(
        &self,
        rule_id: &str,
        enabled: Option<bool>,
        delete: bool,
        threshold: Option<f64>,
        currency: Option<&str>,
        days: Option<u32>,
        client: Option<&str>,
        transport: &str,
    ) -> Result<(), AppError> {
        let context=sqlx::query("SELECT e.watchlist_id,r.entry_id,e.item_id,e.league_id FROM watchlist_alert_rules r JOIN watchlist_entries e ON e.entry_id=r.entry_id WHERE r.rule_id=?").bind(rule_id).fetch_optional(&self.database.pool).await?;
        let result=async { if threshold.is_some_and(|v|!v.is_finite()||v<0.0){return Err(AppError::InvalidSetting("alert threshold must be finite and non-negative".into()));}
            if context.is_none(){return Err(AppError::InvalidSetting("unknown alert rule".into()));}
            if delete {sqlx::query("DELETE FROM watchlist_alert_rules WHERE rule_id=?").bind(rule_id).execute(&self.database.pool).await?;}
            else {let changed=sqlx::query("UPDATE watchlist_alert_rules SET enabled=COALESCE(?,enabled),threshold_value=COALESCE(?,threshold_value),threshold_currency_id=COALESCE(?,threshold_currency_id),comparison_window_days=COALESCE(?,comparison_window_days),updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE rule_id=?").bind(enabled).bind(threshold).bind(currency).bind(days.map(i64::from)).bind(rule_id).execute(&self.database.pool).await?;if changed.rows_affected()==0{return Err(AppError::InvalidSetting("unknown alert rule".into()));}}
            Ok::<_,AppError>(())}.await;
        self.audit(
            client,
            transport,
            if delete {
                "alert_rule.delete"
            } else {
                "alert_rule.update"
            },
            context
                .as_ref()
                .and_then(|row| row.try_get::<String, _>("watchlist_id").ok())
                .as_deref(),
            context
                .as_ref()
                .and_then(|row| row.try_get::<String, _>("entry_id").ok())
                .as_deref(),
            context
                .as_ref()
                .and_then(|row| row.try_get::<String, _>("item_id").ok())
                .as_deref(),
            context
                .as_ref()
                .and_then(|row| row.try_get::<String, _>("league_id").ok())
                .as_deref(),
            result.as_ref().err().map(|e| e.to_string()),
        )
        .await?;
        result
    }

    pub async fn evaluate_new_price(
        &self,
        item_id: &str,
        league_id: &str,
        category_id: &str,
        observed_at: i64,
        value: f64,
        reference: Option<&str>,
    ) -> Result<(), AppError> {
        if !value.is_finite() || value < 0.0 {
            return Ok(());
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        if observed_at < now - 24 * 60 * 60 || observed_at > now + 300 {
            return Ok(());
        }
        let rows=sqlx::query("SELECT r.rule_id,r.entry_id,r.rule_type,r.threshold_value,r.threshold_currency_id,r.comparison_window_days,r.previous_trigger_state,e.watchlist_id,e.item_id,e.league_id,e.category_id FROM watchlist_alert_rules r JOIN watchlist_entries e ON e.entry_id=r.entry_id JOIN watchlists w ON w.watchlist_id=e.watchlist_id WHERE e.item_id=? AND e.league_id=? AND e.category_id=? AND e.removed_at IS NULL AND e.enabled=1 AND w.archived_at IS NULL AND w.deleted_at IS NULL AND r.enabled=1").bind(item_id).bind(league_id).bind(category_id).fetch_all(&self.database.pool).await?;
        for row in rows {
            let rule: String = row.try_get("rule_id")?;
            let typ: String = row.try_get("rule_type")?;
            let threshold: f64 = row.try_get("threshold_value")?;
            let currency: Option<String> = row.try_get("threshold_currency_id")?;
            let prev_state: Option<bool> = row.try_get("previous_trigger_state")?;
            let watchlist: String = row.try_get("watchlist_id")?;
            let converted_value;
            let compared_value = if let Some(target) = currency.as_deref() {
                if reference == Some(target) {
                    converted_value = Some(value);
                    value
                } else {
                    let Some(valuation) = self
                        .conversion
                        .current_valuation(item_id, league_id, category_id, Some(target))
                        .await?
                    else {
                        continue;
                    };
                    let Some(conversion) = valuation.conversion else {
                        continue;
                    };
                    if conversion.quality_status != crate::conversion::ConversionQuality::Available
                    {
                        continue;
                    }
                    let Some(amount) = conversion
                        .converted_value
                        .filter(|v| v.is_finite() && *v >= 0.0)
                    else {
                        continue;
                    };
                    converted_value = Some(amount);
                    amount
                }
            } else {
                converted_value = None;
                value
            };
            let condition = match typ.as_str() {
                "priceAbove" => compared_value > threshold,
                "priceBelow" => compared_value < threshold,
                "targetReached" => compared_value >= threshold,
                "percentageIncrease" | "percentageDecrease" => {
                    let days: i64 = row.try_get("comparison_window_days")?;
                    let baseline=sqlx::query_scalar::<_,f64>("SELECT primary_value FROM market_price_snapshots WHERE item_id=? AND league_id=? AND category_id=? AND reference_currency IS ? AND source_observed_at<=? AND source_observed_at>=? ORDER BY source_observed_at ASC LIMIT 1").bind(item_id).bind(league_id).bind(category_id).bind(reference).bind(observed_at-days*86400).bind(observed_at-(days+1)*86400).fetch_optional(&self.database.pool).await?;
                    if let Some(base) = baseline.filter(|x| x.is_finite() && *x > 0.0) {
                        let pct = (value - base) / base * 100.0;
                        if typ == "percentageIncrease" {
                            pct >= threshold
                        } else {
                            pct <= -threshold
                        }
                    } else {
                        continue;
                    }
                }
                _ => false,
            };
            let percentage_rule =
                matches!(typ.as_str(), "percentageIncrease" | "percentageDecrease");
            let triggered = condition
                && (prev_state.is_some_and(|previous| !previous)
                    || (prev_state.is_none() && percentage_rule));
            let mut tx = self.database.pool.begin().await?;
            sqlx::query("UPDATE watchlist_alert_rules SET previous_trigger_state=?,last_evaluated_at=?,last_triggered_at=CASE WHEN ? THEN ? ELSE last_triggered_at END WHERE rule_id=?").bind(condition).bind(observed_at).bind(triggered).bind(observed_at).bind(&rule).execute(&mut *tx).await?;
            if triggered {
                let exists=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM watchlist_alert_events WHERE rule_id=? AND source_observed_at=?").bind(&rule).bind(observed_at).fetch_one(&mut *tx).await?;
                if exists == 0 {
                    let previous = sqlx::query_scalar::<_, f64>("SELECT primary_value FROM market_price_snapshots WHERE item_id=? AND league_id=? AND category_id=? AND reference_currency IS ? AND source_observed_at<? ORDER BY source_observed_at DESC LIMIT 1")
                        .bind(item_id).bind(league_id).bind(category_id).bind(reference).bind(observed_at)
                        .fetch_optional(&mut *tx).await?;
                    let percentage = previous
                        .filter(|old| old.is_finite() && *old > 0.0)
                        .map(|old| (value - old) / old * 100.0);
                    sqlx::query("INSERT INTO watchlist_alert_events(event_id,rule_id,entry_id,watchlist_id,item_id,league_id,category_id,source_observed_at,original_value,reference_currency,converted_value,display_currency_id,threshold_value,event_rule_type,previous_value,percentage_change) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
                        .bind(Uuid::new_v4().to_string()).bind(&rule).bind(row.try_get::<String,_>("entry_id")?).bind(&watchlist).bind(item_id).bind(league_id).bind(category_id).bind(observed_at).bind(value).bind(reference).bind(converted_value).bind(currency).bind(threshold).bind(&typ).bind(previous).bind(percentage)
                        .execute(&mut *tx).await?;
                }
            }
            tx.commit().await?;
        }
        Ok(())
    }

    async fn audit(
        &self,
        client: Option<&str>,
        transport: &str,
        operation: &str,
        watchlist: Option<&str>,
        entry: Option<&str>,
        item: Option<&str>,
        league: Option<&str>,
        failure: Option<String>,
    ) -> Result<(), AppError> {
        let result = match failure.as_deref() {
            Some(message) if message.starts_with("Invalid setting:") => "validation_failure",
            Some(_) => "failure",
            None => "success",
        };
        sqlx::query("INSERT INTO watchlist_audit(client_id,transport,operation,watchlist_id,entry_id,item_id,league_id,result,details) VALUES(?,?,?,?,?,?,?,?,?)").bind(client).bind(transport).bind(operation).bind(watchlist).bind(entry).bind(item).bind(league).bind(result).bind(failure).execute(&self.database.pool).await?;
        Ok(())
    }
}

fn validate_name(name: &str) -> Result<(), AppError> {
    if name.trim().is_empty() || name.trim().len() > 120 {
        Err(AppError::InvalidSetting(
            "watchlist name must contain 1 to 120 characters".into(),
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    async fn fixture(label: &str) -> (Database, WatchlistService, std::path::PathBuf) {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "thoth-watchlists-{}-{stamp}.sqlite3",
            std::process::id()
        ));
        let db = Database::connect(&path).await.unwrap();
        sqlx::query("INSERT INTO leagues(league_id,name) VALUES('Test League','Test League')")
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO market_items(item_id,item_name,category_id) VALUES(?,?,?)")
            .bind(format!("item:{label}"))
            .bind("Test Item")
            .bind("unique_weapons")
            .execute(&db.pool)
            .await
            .unwrap();
        let service = WatchlistService::new(db.clone());
        (db, service, path)
    }

    async fn cleanup(db: Database, path: std::path::PathBuf) {
        drop(db);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[tokio::test]
    async fn watchlist_entries_include_shared_item_attributes_without_affecting_valuation() {
        let (db, svc, path) = fixture("attributes").await;
        sqlx::query("UPDATE market_items SET metadata_json=? WHERE item_id='item:attributes'")
            .bind(r#"{"explicitModifiers":[{"text":"Adds 4 to 9 damage"}],"corrupted":false}"#)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO current_market_prices(item_id,league_id,source_id,category_id,primary_value,reference_currency,listing_count,observed_at) VALUES('item:attributes','Test League','poe_ninja','unique_weapons',12,'divine',4,strftime('%Y-%m-%dT%H:%M:%fZ','now'))")
            .execute(&db.pool)
            .await
            .unwrap();
        let watchlist = svc
            .create("Attributes", None, None, None, None, "desktop")
            .await
            .unwrap();
        svc.add_entry(
            &watchlist,
            "item:attributes",
            "Test League",
            "unique_weapons",
            None,
            None,
            None,
            None,
            None,
            "desktop",
        )
        .await
        .unwrap();
        let entries = svc.entries(&watchlist, None, None, false).await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0]
                .attributes
                .as_ref()
                .unwrap()
                .explicit_modifiers
                .as_ref()
                .unwrap()[0]["text"],
            "Adds 4 to 9 damage"
        );
        assert_eq!(entries[0].valuation.as_ref().unwrap().original_value, 12.0);
        cleanup(db, path).await;
    }

    #[tokio::test]
    async fn watchlists_keep_membership_history_and_reject_duplicates() {
        let (db, svc, path) = fixture("history").await;
        let a = svc
            .create(
                "First",
                Some("description"),
                Some("divine"),
                None,
                None,
                "desktop",
            )
            .await
            .unwrap();
        let b = svc
            .create("Second", None, None, None, None, "desktop")
            .await
            .unwrap();
        let entry = svc
            .add_entry(
                &a,
                "item:history",
                "Test League",
                "unique_weapons",
                Some("note"),
                Some(4.0),
                Some("divine"),
                None,
                None,
                "desktop",
            )
            .await
            .unwrap();
        assert!(svc
            .add_entry(
                &a,
                "item:history",
                "Test League",
                "unique_weapons",
                None,
                None,
                None,
                None,
                None,
                "desktop"
            )
            .await
            .is_err());
        svc.add_entry(
            &b,
            "item:history",
            "Test League",
            "unique_weapons",
            None,
            None,
            None,
            None,
            None,
            "desktop",
        )
        .await
        .unwrap();
        svc.edit_entry(&entry, None, None, None, None, true, None, "desktop")
            .await
            .unwrap();
        let history = svc.entries(&a, None, None, true).await.unwrap();
        assert_eq!(history.len(), 1);
        assert!(history[0].removed_at.is_some());
        assert_eq!(history[0].notes.as_deref(), Some("note"));
        assert_eq!(svc.entries(&b, None, None, false).await.unwrap().len(), 1);
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM watchlist_audit WHERE result='success'"
            )
            .fetch_one(&db.pool)
            .await
            .unwrap(),
            5
        );
        cleanup(db, path).await;
    }

    #[tokio::test]
    async fn current_portfolio_never_aggregates_without_display_currency() {
        let (db, svc, path) = fixture("mixed-currency-total").await;
        let watchlist = svc
            .create("Portfolio", None, None, None, None, "desktop")
            .await
            .unwrap();
        svc.add_entry(
            &watchlist,
            "item:mixed-currency-total",
            "Test League",
            "unique_weapons",
            None,
            None,
            None,
            None,
            None,
            "desktop",
        )
        .await
        .unwrap();
        sqlx::query("INSERT INTO current_market_prices(item_id,league_id,source_id,category_id,primary_value,reference_currency,listing_count,observed_at) VALUES(?,?,?,?,?,?,?,strftime('%Y-%m-%dT%H:%M:%fZ','now'))")
            .bind("item:mixed-currency-total")
            .bind("Test League")
            .bind("poe_ninja")
            .bind("unique_weapons")
            .bind(12.0_f64)
            .bind("divine")
            .bind(1_i64)
            .execute(&db.pool)
            .await
            .unwrap();

        let summary = svc
            .current_analytics(&watchlist, Some("Test League"), None)
            .await
            .unwrap();
        assert_eq!(summary.tracked_items, 1);
        assert_eq!(summary.valued_items, 1);
        assert_eq!(summary.estimated_total, None);

        cleanup(db, path).await;
    }

    #[tokio::test]
    async fn archived_watchlists_block_adds_and_target_requires_currency() {
        let (db, svc, path) = fixture("archive").await;
        let id = svc
            .create("Archive", None, None, None, None, "desktop")
            .await
            .unwrap();
        svc.update(
            &id,
            None,
            None,
            None,
            None,
            Some(true),
            false,
            None,
            "desktop",
        )
        .await
        .unwrap();
        assert!(svc
            .add_entry(
                &id,
                "item:archive",
                "Test League",
                "unique_weapons",
                None,
                None,
                None,
                None,
                None,
                "desktop"
            )
            .await
            .is_err());
        svc.update(
            &id,
            None,
            None,
            None,
            None,
            Some(false),
            false,
            None,
            "desktop",
        )
        .await
        .unwrap();
        assert!(svc
            .add_entry(
                &id,
                "item:archive",
                "Test League",
                "unique_weapons",
                None,
                Some(2.0),
                None,
                None,
                None,
                "desktop"
            )
            .await
            .is_err());
        cleanup(db, path).await;
    }

    #[tokio::test]
    async fn threshold_alert_triggers_once_on_crossing_and_keeps_history() {
        let (db, svc, path) = fixture("crossing").await;
        let watch = svc
            .create("Crossing", None, None, None, None, "desktop")
            .await
            .unwrap();
        let entry = svc
            .add_entry(
                &watch,
                "item:crossing",
                "Test League",
                "unique_weapons",
                None,
                None,
                None,
                None,
                None,
                "desktop",
            )
            .await
            .unwrap();
        svc.create_rule(
            &entry,
            "priceAbove",
            10.0,
            Some("divine"),
            None,
            None,
            "desktop",
        )
        .await
        .unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        svc.evaluate_new_price(
            "item:crossing",
            "Test League",
            "unique_weapons",
            now - 3,
            8.0,
            Some("divine"),
        )
        .await
        .unwrap();
        svc.evaluate_new_price(
            "item:crossing",
            "Test League",
            "unique_weapons",
            now - 2,
            12.0,
            Some("divine"),
        )
        .await
        .unwrap();
        svc.evaluate_new_price(
            "item:crossing",
            "Test League",
            "unique_weapons",
            now - 2,
            12.0,
            Some("divine"),
        )
        .await
        .unwrap();
        svc.evaluate_new_price(
            "item:crossing",
            "Test League",
            "unique_weapons",
            now - 1,
            13.0,
            Some("divine"),
        )
        .await
        .unwrap();
        let events = svc.alert_events(Some(&watch), false, 100).await.unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].source_observed_at, now - 2);
        svc.acknowledge(&[events[0].event_id.clone()], None, "desktop")
            .await
            .unwrap();
        assert_eq!(
            svc.alert_events(Some(&watch), true, 100)
                .await
                .unwrap()
                .len(),
            0
        );
        cleanup(db, path).await;
    }

    #[tokio::test]
    async fn percentage_rule_requires_window_and_same_currency_baseline() {
        let (db, svc, path) = fixture("percent").await;
        let watch = svc
            .create("Percent", None, None, None, None, "desktop")
            .await
            .unwrap();
        let entry = svc
            .add_entry(
                &watch,
                "item:percent",
                "Test League",
                "unique_weapons",
                None,
                None,
                None,
                None,
                None,
                "desktop",
            )
            .await
            .unwrap();
        assert!(svc
            .create_rule(
                &entry,
                "percentageIncrease",
                5.0,
                None,
                None,
                None,
                "desktop"
            )
            .await
            .is_err());
        svc.create_rule(
            &entry,
            "percentageIncrease",
            5.0,
            None,
            Some(7),
            None,
            "desktop",
        )
        .await
        .unwrap();
        let job = db.start_job(Some("Test League")).await.unwrap().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        sqlx::query("INSERT INTO market_price_snapshots(item_id,league_id,source_id,category_id,primary_value,reference_currency,source_observed_at,collection_job_id) VALUES('item:percent','Test League','poe_ninja','unique_weapons',100,'divine',?,?)").bind(now-7*86400-3600).bind(job).execute(&db.pool).await.unwrap();
        svc.evaluate_new_price(
            "item:percent",
            "Test League",
            "unique_weapons",
            now,
            110.0,
            Some("divine"),
        )
        .await
        .unwrap();
        let events = svc.alert_events(Some(&watch), false, 100).await.unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].previous_value, Some(100.0));
        assert_eq!(events[0].percentage_change, Some(10.0));
        cleanup(db, path).await;
    }
}
