//! Transactions-related event data.

use chrono::NaiveDate;
use gateway::schema::enable_banking_api;
use serde::{
    Deserialize,
    Serialize,
};
use uuid::Uuid;

use crate::errors::DomainError;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportRequestData {
    pub request_id: Uuid,
    pub session_id: i64,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
}

impl ImportRequestData {
    /// Import transactions requested constructor.
    pub fn new(start_date: NaiveDate, end_date: NaiveDate, session_id: i64) -> Self {
        ImportRequestData {
            request_id: Uuid::new_v4(),
            session_id,
            start_date,
            end_date,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportStatusData {
    pub request_id: Uuid,
    pub session_id: i64,
    #[serde(default)]
    pub failure_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportContinueData {
    pub request_id: Uuid,
    pub session_id: i64,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub continuation_key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransactionData {
    pub transaction_id: Uuid,
    pub booking_date: Option<NaiveDate>,
    pub transaction_date: Option<NaiveDate>,
    pub amount: f64,
    pub currency: String,
    pub creditor_name: Option<String>,
    pub debtor_name: Option<String>,
    #[serde(default)]
    pub entry_reference: Option<String>,
    #[serde(default)]
    pub aspsp_name: String,
}

/// UUID namespace for Transactions Data.
const NAMESPACE_TRANSACTION_DATA: Uuid = Uuid::from_bytes([
    0x6b, 0xa6, 0xb7, 0x14, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30, 0xc8,
]);

impl TransactionData {
    /// Construct a [`TransactionData`] from a gateway transaction.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError`] if parsing any value from
    /// [`enable_banking_api::transaction::Transaction`] fails.
    pub fn new(
        transaction: enable_banking_api::transaction::Transaction,
        aspsp_name: &str,
    ) -> Result<Self, DomainError> {
        let booking_date = transaction
            .booking_date
            .map(|value| NaiveDate::parse_from_str(&value, "%Y-%m-%d"))
            .transpose()?;
        let transaction_date = transaction
            .transaction_date
            .map(|value| NaiveDate::parse_from_str(&value, "%Y-%m-%d"))
            .transpose()?;
        let amount = transaction.transaction_amount.amount.parse::<f64>()?;
        let currency = transaction.transaction_amount.currency;
        let creditor_name = transaction.creditor.and_then(|info| info.name);
        let debtor_name = transaction.debtor.and_then(|info| info.name);
        let entry_reference = transaction.entry_reference;

        let transaction_id = Uuid::new_v5(
            &NAMESPACE_TRANSACTION_DATA,
            format!(
                "transaction_data:{booking_date}:{transaction_date}:{amount}:{currency}:\
                 {creditor_name}:{debtor_name}:{entry_reference}:{aspsp_name}",
                booking_date = booking_date.map_or("None".to_string(), |v| v.to_string()),
                transaction_date = transaction_date.map_or("None".to_string(), |v| v.to_string()),
                creditor_name = creditor_name.clone().unwrap_or("None".to_string()),
                debtor_name = debtor_name.clone().unwrap_or("None".to_string()),
                entry_reference = entry_reference.clone().unwrap_or("None".to_string()),
            )
            .as_bytes(),
        );

        Ok(Self {
            transaction_id,
            booking_date,
            transaction_date,
            amount,
            currency,
            creditor_name,
            debtor_name,
            entry_reference,
            aspsp_name: aspsp_name.to_string(),
        })
    }

    /// Get transaction ID.
    pub fn get_transaction_id(&self) -> &Uuid {
        &self.transaction_id
    }
}

#[cfg(test)]
mod tests {
    use gateway::schema::enable_banking_api::{
        AmountType,
        transaction::{
            PartyIdentification,
            Transaction,
        },
    };
    use uuid::Uuid;

    use super::{
        ImportStatusData,
        NAMESPACE_TRANSACTION_DATA,
        TransactionData,
    };

    /// Fully-populated, valid gateway `Transaction`.
    fn sample_transaction() -> Transaction {
        Transaction {
            transaction_amount: AmountType {
                currency: "EUR".to_string(),
                amount: "42.50".to_string(),
            },
            creditor: Some(PartyIdentification {
                name: Some("Acme Corp".to_string()),
            }),
            debtor: Some(PartyIdentification {
                name: Some("Jane Doe".to_string()),
            }),
            booking_date: Some("2026-06-15".to_string()),
            transaction_date: Some("2026-06-14".to_string()),
            entry_reference: None,
        }
    }

    /// Test ASPSP name used across tests.
    const TEST_ASPSP_NAME: &str = "test-aspsp";

    /// Construct a [`TransactionData`] and return its derived transaction id.
    fn id_of(transaction: Transaction) -> Uuid {
        *TransactionData::new(transaction, TEST_ASPSP_NAME)
            .expect("sample transaction has valid fields")
            .get_transaction_id()
    }

    #[test]
    fn transaction_id_is_identical_for_identical_input() {
        assert_eq!(id_of(sample_transaction()), id_of(sample_transaction()));
    }

    #[test]
    fn transaction_id_matches_expected_uuid_v5() {
        let expected = Uuid::new_v5(
            &NAMESPACE_TRANSACTION_DATA,
            "transaction_data:2026-06-15:2026-06-14:42.5:EUR:Acme Corp:Jane Doe:None:test-aspsp"
                .as_bytes(),
        );
        assert_eq!(id_of(sample_transaction()), expected);
    }

    #[test]
    fn transaction_id_differs_when_amount_differs() {
        let base = id_of(sample_transaction());
        let mut changed = sample_transaction();
        changed.transaction_amount.amount = "99.99".to_string();
        assert_ne!(base, id_of(changed));
    }

    #[test]
    fn transaction_id_differs_when_currency_differs() {
        let base = id_of(sample_transaction());
        let mut changed = sample_transaction();
        changed.transaction_amount.currency = "USD".to_string();
        assert_ne!(base, id_of(changed));
    }

    #[test]
    fn transaction_id_differs_when_booking_date_differs() {
        let base = id_of(sample_transaction());
        let mut changed = sample_transaction();
        changed.booking_date = Some("2026-06-16".to_string());
        assert_ne!(base, id_of(changed));
    }

    #[test]
    fn transaction_id_differs_when_transaction_date_differs() {
        let base = id_of(sample_transaction());
        let mut changed = sample_transaction();
        changed.transaction_date = Some("2026-06-13".to_string());
        assert_ne!(base, id_of(changed));
    }

    #[test]
    fn transaction_id_differs_when_creditor_name_differs() {
        let base = id_of(sample_transaction());
        let mut changed = sample_transaction();
        changed.creditor = Some(PartyIdentification {
            name: Some("Other Corp".to_string()),
        });
        assert_ne!(base, id_of(changed));
    }

    #[test]
    fn transaction_id_differs_when_debtor_name_differs() {
        let base = id_of(sample_transaction());
        let mut changed = sample_transaction();
        changed.debtor = Some(PartyIdentification {
            name: Some("John Smith".to_string()),
        });
        assert_ne!(base, id_of(changed));
    }

    #[test]
    fn transaction_id_distinguishes_absent_from_present_optional_fields() {
        let base = id_of(sample_transaction());
        let mut without_creditor = sample_transaction();
        without_creditor.creditor = None;
        assert_ne!(base, id_of(without_creditor));
    }

    /// Gateway transaction fields are mapped into the domain transaction data.
    #[test]
    fn transaction_data_new_maps_gateway_fields() {
        use chrono::NaiveDate;
        use gateway::schema::enable_banking_api::{
            AmountType,
            transaction::{
                PartyIdentification,
                Transaction,
            },
        };
        let txn = Transaction {
            transaction_amount: AmountType {
                currency: "USD".to_string(),
                amount: "99.95".to_string(),
            },
            creditor: Some(PartyIdentification {
                name: Some("Coffee Shop".to_string()),
            }),
            debtor: Some(PartyIdentification {
                name: Some("Employer".to_string()),
            }),
            booking_date: Some("2026-06-01".to_string()),
            transaction_date: Some("2026-05-31".to_string()),
            entry_reference: None,
        };
        let data = TransactionData::new(txn, TEST_ASPSP_NAME).unwrap();
        assert_eq!(format!("{:.2}", data.amount), "99.95");
        assert_eq!(data.currency, "USD");
        assert_eq!(data.creditor_name.as_deref(), Some("Coffee Shop"));
        assert_eq!(data.debtor_name.as_deref(), Some("Employer"));
        assert_eq!(data.booking_date, NaiveDate::from_ymd_opt(2026, 6, 1));
        assert_eq!(data.transaction_date, NaiveDate::from_ymd_opt(2026, 5, 31));
        assert_eq!(data.entry_reference, None);
        assert_eq!(data.aspsp_name, TEST_ASPSP_NAME);
    }

    /// Optional party and date fields may be absent without failing construction.
    #[test]
    fn transaction_data_new_allows_absent_optional_fields() {
        use gateway::schema::enable_banking_api::{
            AmountType,
            transaction::Transaction,
        };
        let txn = Transaction {
            transaction_amount: AmountType {
                currency: "EUR".to_string(),
                amount: "5.00".to_string(),
            },
            creditor: None,
            debtor: None,
            booking_date: None,
            transaction_date: None,
            entry_reference: None,
        };
        let data = TransactionData::new(txn, TEST_ASPSP_NAME).unwrap();
        assert_eq!(data.creditor_name, None);
        assert_eq!(data.debtor_name, None);
        assert_eq!(data.booking_date, None);
        assert_eq!(data.transaction_date, None);
        assert_eq!(data.entry_reference, None);
    }

    /// An unparseable amount fails construction with an event-creation error.
    #[test]
    fn transaction_data_new_rejects_invalid_amount() {
        let mut txn = sample_transaction();
        txn.transaction_amount.amount = "not-a-number".to_string();
        let result = TransactionData::new(txn, TEST_ASPSP_NAME);
        assert!(matches!(
            result,
            Err(crate::errors::DomainError::EventCreation(_))
        ));
    }

    /// An unparseable booking date fails construction.
    #[test]
    fn transaction_data_new_rejects_invalid_booking_date() {
        let mut txn = sample_transaction();
        txn.booking_date = Some("2026-13-40".to_string());
        let result = TransactionData::new(txn, TEST_ASPSP_NAME);
        assert!(result.is_err());
    }

    /// An unparseable transaction date fails construction.
    #[test]
    fn transaction_data_new_rejects_invalid_transaction_date() {
        let mut txn = sample_transaction();
        txn.transaction_date = Some("2026-13-40".to_string());
        let result = TransactionData::new(txn, TEST_ASPSP_NAME);
        assert!(result.is_err());
    }

    /// Transaction id differs when entry_reference differs.
    #[test]
    fn transaction_id_differs_when_entry_reference_differs() {
        let base = id_of(sample_transaction());
        let mut changed = sample_transaction();
        changed.entry_reference = Some("REF-001".to_string());
        assert_ne!(base, id_of(changed));
    }

    /// Transaction id differs when aspsp_name differs.
    #[test]
    fn transaction_id_differs_when_aspsp_name_differs() {
        let base = id_of(sample_transaction());
        let changed = *TransactionData::new(sample_transaction(), "different-aspsp")
            .expect("sample transaction has valid fields")
            .get_transaction_id();
        assert_ne!(base, changed);
    }

    /// `failure_reason` survives a serde round-trip.
    #[test]
    fn import_status_data_serde_round_trip_preserves_failure_reason() {
        let data = ImportStatusData {
            request_id: Uuid::new_v4(),
            session_id: 1,
            failure_reason: Some("x".to_string()),
        };
        let json = serde_json::to_string(&data).expect("serialize ImportStatusData");
        let round_tripped: ImportStatusData =
            serde_json::from_str(&json).expect("deserialize ImportStatusData");
        assert_eq!(round_tripped, data);
    }

    /// A persisted event without `failure_reason` still deserializes to `None`.
    #[test]
    fn import_status_data_deserializes_without_failure_reason() {
        let json = r#"{"request_id":"00000000-0000-0000-0000-000000000000","session_id":1}"#;
        let data: ImportStatusData = serde_json::from_str(json)
            .expect("deserialize ImportStatusData without failure_reason");
        assert_eq!(data.failure_reason, None);
    }
}
