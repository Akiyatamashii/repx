use time::macros::format_description;
use time::OffsetDateTime;

pub(crate) fn format_message(template: &str, args: &[String]) -> String {
    let mut message = template.to_string();
    for arg in args {
        message = message.replacen("{}", arg, 1);
    }
    message
}

pub(crate) fn current_timestamp() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

#[allow(dead_code)]
pub(crate) fn format_timestamp(timestamp: OffsetDateTime) -> String {
    timestamp
        .format(
            &format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second][offset_hour sign:mandatory]:[offset_minute]"
            ),
        )
        .unwrap_or_else(|_| format!("{}", timestamp.unix_timestamp()))
}
