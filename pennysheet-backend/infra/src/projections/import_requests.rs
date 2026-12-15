//! Import requests status projections.

use sea_orm::{
    ActiveValue::Set,
    QueryOrder,
    entity::prelude::*,
};
use serde::Serialize;

use crate::sessions;

#[derive(Clone, Debug, Copy, Serialize, PartialEq, Eq, DeriveActiveEnum, EnumIter)]
#[serde(rename_all = "UPPERCASE")]
#[sea_orm(
    rs_type = "String",
    db_type = "String(StringLen::None)",
    rename_all = "UPPERCASE"
)]
pub enum ImportRequestStatus {
    Pending,
    Failed,
    Succeeded,
}

#[sea_orm::model]
#[derive(Clone, Debug, Serialize, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "import_requests")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub request_id: Uuid,
    pub session_id: i64,
    pub session_name: String,
    pub start_date: Date,
    pub end_date: Date,
    pub status: ImportRequestStatus,
    pub failure_reason: Option<String>,
    #[sea_orm(default_expr = "Expr::current_timestamp()")]
    pub created_at: DateTime,
}

impl ActiveModelBehavior for ActiveModel {}

/// Get import requests metadata.
///
/// # Errors
/// Returns [`DbErr`] if the query fails.
pub async fn get_import_requests<C>(db: &C) -> Result<Vec<Model>, DbErr>
where
    C: ConnectionTrait,
{
    Entity::find()
        .order_by_desc(Column::EndDate)
        .order_by_asc(Column::SessionId)
        .all(db)
        .await
}

/// Create a new import request into the projection.
///
/// # Errors
///
/// Returns [`DbErr`] if the insertion operation fails.
// NOTE: this creation function goes with a different flavor compared with
// [`crate::projections::transactions::ActiveModel::from_recorded_transaction`].
// TODO: figure out which method is better and go with one only!
pub async fn create_new_import_request<C>(
    db: &C,
    request_id: Uuid,
    session_id: i64,
    start_date: Date,
    end_date: Date,
) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    let session_data = sessions::get_session_metadata_by_id(db, session_id).await?;
    ActiveModel {
        request_id: Set(request_id),
        session_id: Set(session_id),
        session_name: Set(session_data.session_name),
        start_date: Set(start_date),
        end_date: Set(end_date),
        status: Set(ImportRequestStatus::Pending),
        ..ActiveModelTrait::default()
    }
    .insert(db)
    .await
    .map(|_| ())
}

/// Update the status of an import request.
///
/// # Errors
///
/// Returns [`DbErr`] if the update operation fails.
pub async fn update_import_request_status<C>(
    db: &C,
    request_id: Uuid,
    status: ImportRequestStatus,
    failure_reason: Option<String>,
) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    Entity::update_many()
        .col_expr(Column::Status, Expr::value(status))
        .col_expr(Column::FailureReason, Expr::value(failure_reason))
        .filter(Column::RequestId.eq(request_id))
        .exec(db)
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use sea_orm::{
        ActiveModelTrait,
        ActiveValue::Set,
        Database,
    };
    use uuid::Uuid;

    use super::{
        ActiveModel,
        ImportRequestStatus,
        get_import_requests,
        update_import_request_status,
    };

    /// A failure reason is persisted on failure and cleared on success.
    #[tokio::test]
    async fn failure_reason_is_stored_on_failure_and_cleared_on_success() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        crate::sync_database_schema(&db).await.unwrap();
        let request_id = Uuid::new_v4();

        ActiveModel {
            request_id: Set(request_id),
            session_id: Set(1),
            session_name: Set("test-session".to_owned()),
            start_date: Set(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()),
            end_date: Set(NaiveDate::from_ymd_opt(2026, 1, 2).unwrap()),
            status: Set(ImportRequestStatus::Pending),
            ..ActiveModelTrait::default()
        }
        .insert(&db)
        .await
        .unwrap();

        update_import_request_status(
            &db,
            request_id,
            ImportRequestStatus::Failed,
            Some("fetch transactions: timeout".to_owned()),
        )
        .await
        .unwrap();

        let rows = get_import_requests(&db).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, ImportRequestStatus::Failed);
        assert_eq!(
            rows[0].failure_reason.as_deref(),
            Some("fetch transactions: timeout")
        );

        update_import_request_status(&db, request_id, ImportRequestStatus::Succeeded, None)
            .await
            .unwrap();

        let rows = get_import_requests(&db).await.unwrap();
        assert_eq!(rows[0].status, ImportRequestStatus::Succeeded);
        assert_eq!(rows[0].failure_reason, None);
    }
}
