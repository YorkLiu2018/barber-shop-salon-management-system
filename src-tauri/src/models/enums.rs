use serde::{Deserialize, Serialize};

use crate::errors::AppError;

macro_rules! string_enum {
    ($name:ident { $($variant:ident => $value:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $value),+
                }
            }

            pub fn from_db(value: &str) -> Result<Self, AppError> {
                match value {
                    $($value => Ok(Self::$variant),)+
                    _ => Err(AppError::Validation(format!(
                        "未知{}值：{value}",
                        stringify!($name)
                    ))),
                }
            }
        }
    };
}

string_enum!(StaffRole {
    Admin => "admin",
    Staff => "staff",
});

string_enum!(StaffStatus {
    Active => "active",
    Disabled => "disabled",
});

string_enum!(CustomerStatus {
    Active => "active",
    Disabled => "disabled",
});

string_enum!(CardStatus {
    Active => "active",
    Frozen => "frozen",
    Closed => "closed",
});

string_enum!(Gender {
    Male => "male",
    Female => "female",
    Other => "other",
});

string_enum!(TransactionType {
    Recharge => "recharge",
    Consume => "consume",
    Refund => "refund",
    Adjust => "adjust",
});

string_enum!(PayMethod {
    Cash => "cash",
    Wechat => "wechat",
    Alipay => "alipay",
    BankCard => "bank_card",
    Other => "other",
});

string_enum!(ServiceItemStatus {
    Active => "active",
    Inactive => "inactive",
});

string_enum!(TransactionStatus {
    Completed => "completed",
    Voided => "voided",
});

string_enum!(ConsumptionGranularity {
    Year => "year",
    Month => "month",
    Quarter => "quarter",
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_round_trip_every_variant() {
        assert_eq!(StaffRole::Admin.as_str(), "admin");
        assert_eq!(StaffRole::Staff.as_str(), "staff");
        assert_eq!(StaffRole::from_db("admin").unwrap(), StaffRole::Admin);
        assert_eq!(StaffRole::from_db("staff").unwrap(), StaffRole::Staff);
        assert!(StaffRole::from_db("owner").is_err());

        assert_eq!(StaffStatus::Active.as_str(), "active");
        assert_eq!(StaffStatus::Disabled.as_str(), "disabled");
        assert_eq!(
            StaffStatus::from_db("disabled").unwrap(),
            StaffStatus::Disabled
        );

        assert_eq!(CustomerStatus::Active.as_str(), "active");
        assert_eq!(CustomerStatus::Disabled.as_str(), "disabled");
        assert_eq!(
            CustomerStatus::from_db("active").unwrap(),
            CustomerStatus::Active
        );

        assert_eq!(CardStatus::Active.as_str(), "active");
        assert_eq!(CardStatus::Frozen.as_str(), "frozen");
        assert_eq!(CardStatus::Closed.as_str(), "closed");
        assert_eq!(CardStatus::from_db("closed").unwrap(), CardStatus::Closed);

        assert_eq!(Gender::Male.as_str(), "male");
        assert_eq!(Gender::Female.as_str(), "female");
        assert_eq!(Gender::Other.as_str(), "other");
        assert_eq!(Gender::from_db("female").unwrap(), Gender::Female);

        assert_eq!(TransactionType::Recharge.as_str(), "recharge");
        assert_eq!(TransactionType::Consume.as_str(), "consume");
        assert_eq!(TransactionType::Refund.as_str(), "refund");
        assert_eq!(TransactionType::Adjust.as_str(), "adjust");
        assert_eq!(
            TransactionType::from_db("consume").unwrap(),
            TransactionType::Consume
        );

        assert_eq!(PayMethod::Cash.as_str(), "cash");
        assert_eq!(PayMethod::Wechat.as_str(), "wechat");
        assert_eq!(PayMethod::Alipay.as_str(), "alipay");
        assert_eq!(PayMethod::BankCard.as_str(), "bank_card");
        assert_eq!(PayMethod::Other.as_str(), "other");
        assert_eq!(
            PayMethod::from_db("bank_card").unwrap(),
            PayMethod::BankCard
        );

        assert_eq!(ServiceItemStatus::Active.as_str(), "active");
        assert_eq!(ServiceItemStatus::Inactive.as_str(), "inactive");
        assert_eq!(
            ServiceItemStatus::from_db("inactive").unwrap(),
            ServiceItemStatus::Inactive
        );

        assert_eq!(ConsumptionGranularity::Year.as_str(), "year");
        assert_eq!(ConsumptionGranularity::Month.as_str(), "month");
        assert_eq!(ConsumptionGranularity::Quarter.as_str(), "quarter");
        assert_eq!(
            ConsumptionGranularity::from_db("quarter").unwrap(),
            ConsumptionGranularity::Quarter
        );

        assert_eq!(TransactionStatus::Completed.as_str(), "completed");
        assert_eq!(TransactionStatus::Voided.as_str(), "voided");
        assert_eq!(
            TransactionStatus::from_db("completed").unwrap(),
            TransactionStatus::Completed
        );

        assert_eq!(
            TransactionType::from_db("unknown").unwrap_err().code(),
            "VALIDATION"
        );
    }
}
